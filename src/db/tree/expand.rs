use std::collections::{HashSet, VecDeque};

use anyhow::{Context, Result};
use rusqlite::{Connection, params, params_from_iter};

use super::helpers::{
    PERSON_SUMMARY_SELECT, load_person_summary, map_person_summary_row, unique_preserve,
};
use super::types::{DescendantNode, DescendantsTree, PersonSummary};

pub fn get_person_siblings(conn: &Connection, person_id: &str) -> Result<Vec<PersonSummary>> {
    // Step 1 — collect the sibling IDs from the relationships table.
    // Siblings may not have their own row in `persons` yet (they only appear as
    // related_person_id in someone else's relationship rows). We find them via two
    // paths: (a) this person's outgoing parent links → parent's children list, and
    // (b) the parent's outgoing children links → other children of that parent.
    let id_sql = "
        SELECT DISTINCT r2.related_person_id AS pid
        FROM relationships r1
        JOIN relationships r2 ON r2.person_id = r1.related_person_id
        WHERE r1.person_id = ?1
          AND r1.relation_type IN ('father', 'mother', 'parent')
          AND r2.relation_type IN ('child', 'children')
          AND r2.related_person_id != ?1
        UNION
        SELECT DISTINCT r2.related_person_id AS pid
        FROM relationships r_pa
        JOIN relationships r2 ON r2.person_id = r_pa.person_id
        WHERE r_pa.related_person_id = ?1
          AND r_pa.relation_type IN ('child', 'children')
          AND r2.relation_type IN ('child', 'children')
          AND r2.related_person_id != ?1
    ";
    let mut id_stmt = conn
        .prepare_cached(id_sql)
        .context("prepare_cached get_person_siblings ids")?;
    let all_ids: Vec<String> = id_stmt
        .query_map(params![person_id], |row| row.get(0))
        .context("query sibling ids")?
        .filter_map(|r| r.ok())
        .collect();

    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Step 2 — for each sibling not yet in `persons`, insert a minimal stub so it
    // is visible in the tree and will be picked up by the next sync run.
    // INSERT OR IGNORE is already idempotent; skip the redundant SELECT 1 check.
    let now = crate::db::events::utc_now();
    let mut new_stubs: Vec<String> = Vec::new();
    for sid in &all_ids {
        let inserted = conn
            .execute(
                "INSERT OR IGNORE INTO persons(person_id, raw_json, updated_at) VALUES(?1, '{}', ?2)",
                params![sid, now],
            )
            .with_context(|| format!("insert stub person {sid}"))?;
        if inserted > 0 {
            new_stubs.push(sid.clone());
        }
    }

    // Step 3 — enqueue new stubs for sync so the next sync run downloads their data.
    if !new_stubs.is_empty() {
        crate::db::sync::enqueue_persons_for_sync(conn, &new_stubs, 50)
            .context("enqueue sibling stubs for sync")?;
    }

    // Step 4 — load full PersonSummary for all siblings. Use LEFT JOIN so that
    // even stubs that were just inserted (with only person_id in `persons` and no
    // row in `person_sync_state`) appear correctly with is_stub=1.
    let placeholders = vec!["?"; all_ids.len()].join(", ");
    let summary_sql = format!(
        "{}
        WHERE p.person_id IN ({placeholders})
        ORDER BY p.birth_date, p.person_id",
        PERSON_SUMMARY_SELECT
    );
    let mut stmt = conn
        .prepare_cached(&summary_sql)
        .context("prepare_cached get_person_siblings summary")?;
    let rows = stmt
        .query_map(
            rusqlite::params_from_iter(all_ids.iter()),
            map_person_summary_row,
        )
        .context("query get_person_siblings summary")?;
    let mut siblings = Vec::new();
    for row in rows {
        siblings.push(row.context("decode get_person_siblings summary row")?);
    }

    // Return any IDs that still didn't make it into `persons` as minimal stubs.
    // (This covers a race where the INSERT OR IGNORE above was a no-op for some reason.)
    let loaded_ids: HashSet<String> = siblings.iter().map(|s| s.person_id.clone()).collect();
    let missing: Vec<PersonSummary> = all_ids
        .iter()
        .filter(|sid| !loaded_ids.contains(*sid))
        .map(|sid| PersonSummary {
            person_id: sid.clone(),
            name: None,
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 1,
            portrait_url: None,
            has_parents: false,
            has_children: false,
            has_spouse: false,
        })
        .collect();
    siblings.extend(missing);

    Ok(siblings)
}

/// Returns the direct parents of `person_id` as PersonSummary rows.
pub fn get_person_direct_parents(conn: &Connection, person_id: &str) -> Result<Vec<PersonSummary>> {
    let id_sql = "
        SELECT DISTINCT related_person_id
        FROM relationships
        WHERE person_id = ?1
          AND relation_type IN ('father', 'mother', 'parent')
        UNION
        SELECT DISTINCT person_id
        FROM relationships
        WHERE related_person_id = ?1
          AND relation_type IN ('child', 'children')
    ";
    let mut id_stmt = conn
        .prepare_cached(id_sql)
        .context("prepare_cached get_person_direct_parents ids")?;
    let all_ids: Vec<String> = id_stmt
        .query_map(params![person_id], |row| row.get(0))
        .context("query parent ids")?
        .filter_map(|r| r.ok())
        .collect();

    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Insert stubs for any parents not yet in `persons` so they appear in the tree.
    // INSERT OR IGNORE is already idempotent; skip the redundant SELECT 1 check.
    let now = crate::db::events::utc_now();
    let mut new_stubs: Vec<String> = Vec::new();
    for sid in &all_ids {
        let inserted = conn
            .execute(
                "INSERT OR IGNORE INTO persons(person_id, raw_json, updated_at) VALUES(?1, '{}', ?2)",
                params![sid, now],
            )
            .with_context(|| format!("insert stub parent {sid}"))?;
        if inserted > 0 {
            new_stubs.push(sid.clone());
        }
    }
    if !new_stubs.is_empty() {
        crate::db::sync::enqueue_persons_for_sync(conn, &new_stubs, 50)
            .context("enqueue stub parents")?;
    }

    let placeholders = vec!["?"; all_ids.len()].join(", ");
    let sql = format!(
        "{} WHERE p.person_id IN ({placeholders}) ORDER BY p.birth_date, p.person_id",
        PERSON_SUMMARY_SELECT
    );
    let mut stmt = conn
        .prepare_cached(&sql)
        .context("prepare_cached get_person_direct_parents summary")?;
    let rows = stmt
        .query_map(
            rusqlite::params_from_iter(all_ids.iter()),
            map_person_summary_row,
        )
        .context("query get_person_direct_parents summary")?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.context("decode get_person_direct_parents row")?);
    }

    // Fallback: return minimal stubs for IDs that still didn't make it into `persons`.
    let loaded_ids: HashSet<String> = out.iter().map(|s| s.person_id.clone()).collect();
    let missing: Vec<PersonSummary> = all_ids
        .iter()
        .filter(|sid| !loaded_ids.contains(*sid))
        .map(|sid| PersonSummary {
            person_id: sid.clone(),
            name: None,
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 1,
            portrait_url: None,
            has_parents: false,
            has_children: false,
            has_spouse: false,
        })
        .collect();
    out.extend(missing);

    Ok(out)
}

/// Returns the direct children of `person_id` as PersonSummary rows.
pub fn get_person_direct_children(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<PersonSummary>> {
    let id_sql = "
        SELECT DISTINCT related_person_id
        FROM relationships
        WHERE person_id = ?1
          AND relation_type IN ('child', 'children')
        UNION
        SELECT DISTINCT person_id
        FROM relationships
        WHERE related_person_id = ?1
          AND relation_type IN ('father', 'mother', 'parent')
    ";
    let mut id_stmt = conn
        .prepare_cached(id_sql)
        .context("prepare_cached get_person_direct_children ids")?;
    let all_ids: Vec<String> = id_stmt
        .query_map(params![person_id], |row| row.get(0))
        .context("query children ids")?
        .filter_map(|r| r.ok())
        .collect();

    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Insert stubs for any children not yet in `persons` so they appear in the tree.
    // INSERT OR IGNORE is already idempotent; skip the redundant SELECT 1 check.
    let now = crate::db::events::utc_now();
    let mut new_stubs: Vec<String> = Vec::new();
    for sid in &all_ids {
        let inserted = conn
            .execute(
                "INSERT OR IGNORE INTO persons(person_id, raw_json, updated_at) VALUES(?1, '{}', ?2)",
                params![sid, now],
            )
            .with_context(|| format!("insert stub child {sid}"))?;
        if inserted > 0 {
            new_stubs.push(sid.clone());
        }
    }
    if !new_stubs.is_empty() {
        crate::db::sync::enqueue_persons_for_sync(conn, &new_stubs, 50)
            .context("enqueue stub children")?;
    }

    let placeholders = vec!["?"; all_ids.len()].join(", ");
    let sql = format!(
        "{} WHERE p.person_id IN ({placeholders}) ORDER BY p.birth_date, p.person_id",
        PERSON_SUMMARY_SELECT
    );
    let mut stmt = conn
        .prepare_cached(&sql)
        .context("prepare_cached get_person_direct_children summary")?;
    let rows = stmt
        .query_map(
            rusqlite::params_from_iter(all_ids.iter()),
            map_person_summary_row,
        )
        .context("query get_person_direct_children summary")?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.context("decode get_person_direct_children row")?);
    }

    // Fallback: return minimal stubs for IDs that still didn't make it into `persons`.
    let loaded_ids: HashSet<String> = out.iter().map(|s| s.person_id.clone()).collect();
    let missing: Vec<PersonSummary> = all_ids
        .iter()
        .filter(|sid| !loaded_ids.contains(*sid))
        .map(|sid| PersonSummary {
            person_id: sid.clone(),
            name: None,
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 1,
            portrait_url: None,
            has_parents: false,
            has_children: false,
            has_spouse: false,
        })
        .collect();
    out.extend(missing);

    Ok(out)
}

/// Returns the direct spouses of `person_id` as PersonSummary rows.
pub fn get_person_direct_spouses(conn: &Connection, person_id: &str) -> Result<Vec<PersonSummary>> {
    let id_sql = "
        SELECT DISTINCT related_person_id
        FROM relationships
        WHERE person_id = ?1
          AND relation_type IN ('spouse', 'spouses')
        UNION
        SELECT DISTINCT person_id
        FROM relationships
        WHERE related_person_id = ?1
          AND relation_type IN ('spouse', 'spouses')
    ";
    let mut id_stmt = conn
        .prepare_cached(id_sql)
        .context("prepare_cached get_person_direct_spouses ids")?;
    let pid_str = person_id.to_string();
    let all_ids: Vec<String> = id_stmt
        .query_map(params![person_id], |row| row.get(0))
        .context("query spouse ids")?
        .filter_map(|r| r.ok())
        .filter(|id: &String| !id.is_empty() && *id != pid_str)
        .collect();

    let all_ids = unique_preserve(all_ids.into_iter());
    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    let placeholders = vec!["?"; all_ids.len()].join(", ");
    let sql = format!("{PERSON_SUMMARY_SELECT} WHERE p.person_id IN ({placeholders})");
    let mut stmt = conn
        .prepare_cached(&sql)
        .context("prepare_cached get_person_direct_spouses summaries")?;
    let out = stmt
        .query_map(params_from_iter(all_ids.iter()), map_person_summary_row)
        .context("query get_person_direct_spouses")?
        .filter_map(|r| r.ok())
        .collect();
    Ok(out)
}

/// Returns children that both `person_a` and `person_b` are parents of.
pub fn get_shared_children(
    conn: &Connection,
    person_a: &str,
    person_b: &str,
) -> Result<Vec<PersonSummary>> {
    // Children of A that are also children of B.
    // Uses a subquery intersection: children_of_A ∩ children_of_B.
    let sql = format!(
        "{PERSON_SUMMARY_SELECT} WHERE p.person_id IN (
            SELECT child_id FROM (
                SELECT related_person_id AS child_id
                FROM relationships
                WHERE person_id = ?1
                  AND relation_type IN ('child', 'children')
                UNION
                SELECT person_id AS child_id
                FROM relationships
                WHERE related_person_id = ?1
                  AND relation_type IN ('father', 'mother', 'parent')
            )
            WHERE child_id IN (
                SELECT related_person_id
                FROM relationships
                WHERE person_id = ?2
                  AND relation_type IN ('child', 'children')
                UNION
                SELECT person_id
                FROM relationships
                WHERE related_person_id = ?2
                  AND relation_type IN ('father', 'mother', 'parent')
            )
        )"
    );
    let mut stmt = conn
        .prepare_cached(&sql)
        .context("prepare_cached get_shared_children")?;
    let out = stmt
        .query_map(params![person_a, person_b], map_person_summary_row)
        .context("query get_shared_children")?
        .filter_map(|r| r.ok())
        .collect();
    Ok(out)
}

/// Build a descendants tree for `root_id` up to `max_depth` generations deep.
/// Returns nodes in BFS order (root first, then children, then grandchildren…).
pub fn load_descendants_tree(
    conn: &Connection,
    root_id: &str,
    max_depth: usize,
) -> Result<DescendantsTree> {
    let mut nodes: Vec<DescendantNode> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();

    let Some(root_summary) = load_person_summary(conn, root_id)? else {
        return Ok(DescendantsTree::default());
    };

    nodes.push(DescendantNode {
        person: root_summary,
        generation: 0,
        child_indices: Vec::new(),
        parent_idx: None,
    });
    visited.insert(root_id.to_string());

    // BFS: (index in nodes, depth)
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    queue.push_back((0, 0));

    while let Some((parent_idx, depth)) = queue.pop_front() {
        if depth >= max_depth {
            continue;
        }
        let parent_id = nodes[parent_idx].person.person_id.clone();
        let children = get_person_direct_children(conn, &parent_id).unwrap_or_default();
        for child in children {
            if visited.contains(&child.person_id) {
                continue;
            }
            visited.insert(child.person_id.clone());
            let child_idx = nodes.len();
            nodes[parent_idx].child_indices.push(child_idx);
            nodes.push(DescendantNode {
                person: child,
                generation: depth + 1,
                child_indices: Vec::new(),
                parent_idx: Some(parent_idx),
            });
            queue.push_back((child_idx, depth + 1));
        }
    }

    Ok(DescendantsTree { nodes })
}
