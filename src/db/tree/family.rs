use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde_json::Value;

use super::helpers::{load_person_summaries, load_person_summary, people_for_ids, unique_preserve};
use super::types::{FamilyTree, TreeLevel};

pub fn get_tree_family(conn: &Connection, root_id: &str) -> Result<Option<FamilyTree>> {
    let Some(root) = load_person_summary(conn, root_id)
        .with_context(|| format!("load root summary for get_tree_family {root_id}"))?
    else {
        return Ok(None);
    };

    let mut parents = Vec::new();
    let mut spouses = Vec::new();
    let mut children = Vec::new();

    let mut stmt = conn
        .prepare_cached(
            "
            SELECT relation_type, related_person_id
            FROM relationships
            WHERE person_id = ?1
            ORDER BY
                CASE relation_type
                    WHEN 'father' THEN 0
                    WHEN 'mother' THEN 1
                    WHEN 'spouse' THEN 2
                    WHEN 'spouses' THEN 2
                    WHEN 'child' THEN 3
                    WHEN 'children' THEN 3
                    ELSE 4
                END,
                related_person_id
            ",
        )
        .context("prepare_cached get_tree_family relationships")?;

    let rows = stmt
        .query_map(params![root_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query get_tree_family relationships")?;

    for row in rows {
        let (relation_type, related_person_id) =
            row.context("decode get_tree_family relationships row")?;
        match normalize_family_relation(&relation_type) {
            Some("father" | "mother") => parents.push(related_person_id),
            Some("spouse" | "spouses") => spouses.push(related_person_id),
            Some("child" | "children") => children.push(related_person_id),
            _ => {}
        }
    }

    // Also read inverse links so one-sided relationship rows still appear in the tree.
    let mut rev_stmt = conn
        .prepare_cached(
            "
            SELECT relation_type, person_id
            FROM relationships
            WHERE related_person_id = ?1
              AND relation_type IN ('father', 'mother', 'parent', 'child', 'children', 'spouse', 'spouses')
            ORDER BY relation_type, person_id
            ",
        )
        .context("prepare_cached get_tree_family inverse relationships")?;
    let rev_rows = rev_stmt
        .query_map(params![root_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query get_tree_family inverse relationships")?;

    for row in rev_rows {
        let (relation_type, person_id) =
            row.context("decode get_tree_family inverse relationships row")?;
        match relation_type.as_str() {
            // child -> parent rows (child.person_id -> root) mean `person_id` is a child of root
            "father" | "mother" | "parent" => children.push(person_id),
            // parent -> child rows (parent.person_id -> root) mean `person_id` is a parent of root
            "child" | "children" => parents.push(person_id),
            "spouse" | "spouses" => spouses.push(person_id),
            _ => {}
        }
    }

    parents = unique_preserve(parents);
    spouses = unique_preserve(spouses);
    children = unique_preserve(children);

    let related_ids = unique_preserve(
        parents
            .iter()
            .cloned()
            .chain(spouses.iter().cloned())
            .chain(children.iter().cloned()),
    );
    let people_map = load_person_summaries(conn, &related_ids)
        .context("load related person summaries for get_tree_family")?;

    let spouse_order: HashMap<String, usize> = spouses
        .iter()
        .enumerate()
        .map(|(idx, spouse_id)| (spouse_id.clone(), idx))
        .collect();
    let mut child_coparent_by_child_id = HashMap::new();
    for child_id in &children {
        if let Some(coparent_id) =
            infer_child_coparent_for_root(conn, root_id, child_id, &spouse_order)?
        {
            child_coparent_by_child_id.insert(child_id.clone(), coparent_id);
        }
    }
    let explicit_preferred_spouse_id = infer_preferred_spouse_for_root(conn, root_id, &spouses)?;
    let mut shared_child_count_by_spouse: HashMap<String, usize> = HashMap::new();
    for spouse_id in child_coparent_by_child_id.values() {
        *shared_child_count_by_spouse
            .entry(spouse_id.clone())
            .or_insert(0) += 1;
    }
    spouses.sort_by(|left_id, right_id| {
        let left_children = shared_child_count_by_spouse
            .get(left_id)
            .copied()
            .unwrap_or(0);
        let right_children = shared_child_count_by_spouse
            .get(right_id)
            .copied()
            .unwrap_or(0);
        let left_preferred = explicit_preferred_spouse_id.as_deref() == Some(left_id.as_str());
        let right_preferred = explicit_preferred_spouse_id.as_deref() == Some(right_id.as_str());
        right_children
            .cmp(&left_children)
            .then_with(|| right_preferred.cmp(&left_preferred))
            .then_with(|| {
                let left_label = people_map
                    .get(left_id)
                    .and_then(|person| person.name.as_deref())
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or(left_id.as_str())
                    .to_lowercase();
                let right_label = people_map
                    .get(right_id)
                    .and_then(|person| person.name.as_deref())
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or(right_id.as_str())
                    .to_lowercase();
                left_label.cmp(&right_label)
            })
            .then_with(|| left_id.cmp(right_id))
    });
    let preferred_spouse_id = explicit_preferred_spouse_id.or_else(|| spouses.first().cloned());
    let levels = vec![
        TreeLevel {
            label: "Parents".to_string(),
            nodes: people_for_ids(&parents, &people_map),
        },
        TreeLevel {
            label: "Selected".to_string(),
            nodes: vec![root.clone()],
        },
        TreeLevel {
            label: "Spouses".to_string(),
            nodes: people_for_ids(&spouses, &people_map),
        },
        TreeLevel {
            label: "Children".to_string(),
            nodes: people_for_ids(&children, &people_map),
        },
    ];

    Ok(Some(FamilyTree {
        root_person_id: root.person_id.clone(),
        root,
        levels,
        child_coparent_by_child_id,
        preferred_spouse_id,
    }))
}

fn normalize_family_relation(relation_type: &str) -> Option<&'static str> {
    match relation_type {
        "father" => Some("father"),
        "mother" => Some("mother"),
        "parent" => Some("father"), // treat generic parent as a parent for display purposes
        "spouse" | "spouses" => Some("spouse"),
        "child" | "children" => Some("child"),
        _ => None,
    }
}

fn infer_child_coparent_for_root(
    conn: &Connection,
    root_id: &str,
    child_id: &str,
    spouse_order: &HashMap<String, usize>,
) -> Result<Option<String>> {
    let mut parent_ids = HashSet::new();

    // Direct parent rows from child -> parent
    let mut direct_stmt = conn
        .prepare_cached(
            "
            SELECT DISTINCT related_person_id
            FROM relationships
            WHERE person_id = ?1
              AND relation_type IN ('father', 'mother', 'parent')
            ",
        )
        .context("prepare_cached infer_child_coparent direct parents")?;
    let direct_rows = direct_stmt
        .query_map(params![child_id], |row| row.get::<_, String>(0))
        .context("query infer_child_coparent direct parents")?;
    for row in direct_rows {
        let parent_id = row.context("decode infer_child_coparent direct parent row")?;
        if !parent_id.trim().is_empty() {
            parent_ids.insert(parent_id);
        }
    }

    // Inverse parent rows from parent -> child
    let mut inverse_stmt = conn
        .prepare_cached(
            "
            SELECT DISTINCT person_id
            FROM relationships
            WHERE related_person_id = ?1
              AND relation_type IN ('child', 'children')
            ",
        )
        .context("prepare_cached infer_child_coparent inverse parents")?;
    let inverse_rows = inverse_stmt
        .query_map(params![child_id], |row| row.get::<_, String>(0))
        .context("query infer_child_coparent inverse parents")?;
    for row in inverse_rows {
        let parent_id = row.context("decode infer_child_coparent inverse parent row")?;
        if !parent_id.trim().is_empty() {
            parent_ids.insert(parent_id);
        }
    }

    let mut candidates: Vec<(usize, String)> = parent_ids
        .into_iter()
        .filter(|pid| pid != root_id)
        .filter_map(|pid| spouse_order.get(&pid).copied().map(|order| (order, pid)))
        .collect();
    candidates.sort_by_key(|(order, _)| *order);
    Ok(candidates.into_iter().next().map(|(_, pid)| pid))
}

fn infer_preferred_spouse_for_root(
    conn: &Connection,
    root_id: &str,
    spouses: &[String],
) -> Result<Option<String>> {
    if spouses.is_empty() {
        return Ok(None);
    }

    let mut stmt = conn
        .prepare_cached(
            "
            SELECT value_json
            FROM relationships
            WHERE person_id = ?1
              AND relation_type IN ('spouse', 'spouses')
            ORDER BY updated_at DESC
            ",
        )
        .context("prepare_cached infer_preferred_spouse_for_root payload")?;
    let rows = stmt
        .query_map(params![root_id], |row| row.get::<_, String>(0))
        .context("query infer_preferred_spouse_for_root payload")?;

    let spouse_set: HashSet<String> = spouses.iter().cloned().collect();
    for row in rows {
        let payload = row.context("decode infer_preferred_spouse_for_root payload row")?;
        let trimmed = payload.trim();
        if trimmed.is_empty() || trimmed == "{}" {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let mut candidates = Vec::new();
        for key in ["coupleRelationships", "relationships"] {
            let Some(items) = value.get(key).and_then(Value::as_array) else {
                continue;
            };
            for item in items {
                if !relationship_is_preferred(item) {
                    continue;
                }
                let p1 = rel_resource_id(item, "person1");
                let p2 = rel_resource_id(item, "person2");
                let spouse = match (p1.as_deref(), p2.as_deref()) {
                    (Some(pid), Some(other)) if pid == root_id => Some(other.to_string()),
                    (Some(other), Some(pid)) if pid == root_id => Some(other.to_string()),
                    _ => None,
                };
                if let Some(spouse_id) = spouse
                    && spouse_set.contains(&spouse_id)
                {
                    candidates.push(spouse_id);
                }
            }
        }
        if let Some(found) = candidates.into_iter().next() {
            return Ok(Some(found));
        }
    }

    Ok(None)
}

fn relationship_is_preferred(item: &Value) -> bool {
    if item.get("preferred").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    if item.get("isPreferred").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    item.get("facts")
        .and_then(Value::as_array)
        .is_some_and(|facts| {
            facts.iter().any(|fact| {
                fact.get("preferred").and_then(Value::as_bool) == Some(true)
                    || fact.get("isPreferred").and_then(Value::as_bool) == Some(true)
            })
        })
}

fn rel_resource_id(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(|value| value.get("resourceId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|s| s.to_uppercase())
}
