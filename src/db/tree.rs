use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize, Clone)]
pub struct PersonSummary {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub is_stub: i64,
    pub portrait_url: Option<String>,
    pub has_parents: bool,
    pub has_children: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct TreeLevel {
    pub label: String,
    pub nodes: Vec<PersonSummary>,
}

#[derive(Debug, Serialize, Clone)]
pub struct FamilyTree {
    pub root_person_id: String,
    pub root: PersonSummary,
    pub levels: Vec<TreeLevel>,
    /// child_id -> co-parent spouse_id for the current root (if inferable)
    pub child_coparent_by_child_id: HashMap<String, String>,
    /// Preferred spouse for this root (if inferable); fallback to first spouse.
    pub preferred_spouse_id: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeNode {
    pub slot: u32,
    pub index: usize,
    pub person_id: String,
    pub person: PersonSummary,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeLevel {
    pub generation: u32,
    pub nodes: Vec<PedigreeNode>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeEdge {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeTree {
    pub root_person_id: String,
    pub root: PersonSummary,
    pub generations: u32,
    pub levels: Vec<PedigreeLevel>,
    pub edges: Vec<PedigreeEdge>,
}

const PERSON_SUMMARY_SELECT: &str = "
    SELECT p.person_id, p.name, p.gender, p.lifespan, p.birth_date, p.death_date,
           CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub,
           (
               SELECT mi.local_path
               FROM media_items mi
               WHERE mi.person_id = p.person_id
                 AND mi.media_role = 'portrait'
                 AND mi.local_path IS NOT NULL
               ORDER BY mi.updated_at DESC
               LIMIT 1
           ) AS portrait_local_path,
           EXISTS(
               SELECT 1 FROM relationships r
               WHERE r.person_id = p.person_id
                 AND r.relation_type IN ('father', 'mother', 'parent')
            ) OR EXISTS(
               SELECT 1 FROM relationships r
               WHERE r.related_person_id = p.person_id
                 AND r.relation_type IN ('child', 'children')
           ) AS has_parents,
           EXISTS(
               SELECT 1 FROM relationships r
               WHERE r.person_id = p.person_id
                 AND r.relation_type IN ('child', 'children')
            ) OR EXISTS(
               SELECT 1 FROM relationships r
               WHERE r.related_person_id = p.person_id
                 AND r.relation_type IN ('father', 'mother', 'parent')
           ) AS has_children
    FROM persons p
    LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
";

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
        .prepare(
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
        .context("prepare get_tree_family relationships")?;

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
        .prepare(
            "
            SELECT relation_type, person_id
            FROM relationships
            WHERE related_person_id = ?1
              AND relation_type IN ('father', 'mother', 'parent', 'child', 'children', 'spouse', 'spouses')
            ORDER BY relation_type, person_id
            ",
        )
        .context("prepare get_tree_family inverse relationships")?;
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
    let preferred_spouse_id = infer_preferred_spouse_for_root(conn, root_id, &spouses)?
        .or_else(|| spouses.first().cloned());

    Ok(Some(FamilyTree {
        root_person_id: root.person_id.clone(),
        root,
        levels,
        child_coparent_by_child_id,
        preferred_spouse_id,
    }))
}

pub fn get_pedigree(
    conn: &Connection,
    root_id: &str,
    generations: u32,
) -> Result<Option<PedigreeTree>> {
    let generations = generations.clamp(1, 8);
    let Some(root) = load_person_summary(conn, root_id)
        .with_context(|| format!("load root summary for get_pedigree {root_id}"))?
    else {
        return Ok(None);
    };

    let mut summary_cache = HashMap::new();
    summary_cache.insert(root.person_id.clone(), Some(root.clone()));

    let mut levels_by_generation = vec![Vec::<(u32, String)>::new(); generations as usize];
    levels_by_generation[0].push((1, root.person_id.clone()));

    let mut queue = VecDeque::from([(0_u32, 1_u32, root.person_id.clone())]);
    let mut edges = Vec::new();

    while let Some((generation, slot, person_id)) = queue.pop_front() {
        if generation + 1 >= generations {
            continue;
        }

        let parents = load_parent_ids(conn, &person_id)
            .with_context(|| format!("load parent ids for pedigree person {person_id}"))?;

        if let Some(father_id) = parents.father {
            let father_slot = slot * 2;
            if let Some(father) = load_person_summary_cached(conn, &mut summary_cache, &father_id)
                .with_context(|| format!("load father summary for {father_id}"))?
            {
                levels_by_generation[(generation + 1) as usize]
                    .push((father_slot, father.person_id.clone()));
                edges.push(PedigreeEdge {
                    from: father_slot,
                    to: slot,
                });
                queue.push_back((generation + 1, father_slot, father.person_id));
            }
        }

        if let Some(mother_id) = parents.mother {
            let mother_slot = slot * 2 + 1;
            if let Some(mother) = load_person_summary_cached(conn, &mut summary_cache, &mother_id)
                .with_context(|| format!("load mother summary for {mother_id}"))?
            {
                levels_by_generation[(generation + 1) as usize]
                    .push((mother_slot, mother.person_id.clone()));
                edges.push(PedigreeEdge {
                    from: mother_slot,
                    to: slot,
                });
                queue.push_back((generation + 1, mother_slot, mother.person_id));
            }
        }
    }

    let mut levels = Vec::with_capacity(generations as usize);
    for generation in 0..generations {
        let mut slots = levels_by_generation[generation as usize].clone();
        slots.sort_by_key(|(slot, _)| *slot);

        let nodes = slots
            .into_iter()
            .enumerate()
            .filter_map(|(index, (slot, person_id))| {
                summary_cache
                    .get(&person_id)
                    .and_then(Clone::clone)
                    .map(|person| PedigreeNode {
                        slot,
                        index,
                        person_id,
                        person,
                    })
            })
            .collect();

        levels.push(PedigreeLevel { generation, nodes });
    }

    edges.sort_by(|left, right| {
        left.to
            .cmp(&right.to)
            .then_with(|| left.from.cmp(&right.from))
    });

    Ok(Some(PedigreeTree {
        root_person_id: root.person_id.clone(),
        root,
        generations,
        levels,
        edges,
    }))
}

fn people_for_ids(
    ids: &[String],
    people_map: &HashMap<String, PersonSummary>,
) -> Vec<PersonSummary> {
    ids.iter()
        .filter_map(|person_id| people_map.get(person_id).cloned())
        .collect()
}

fn load_person_summary(conn: &Connection, person_id: &str) -> Result<Option<PersonSummary>> {
    let sql = format!("{PERSON_SUMMARY_SELECT} WHERE p.person_id = ?1");
    conn.query_row(&sql, params![person_id], map_person_summary_row)
        .optional()
        .with_context(|| format!("query person summary for {person_id}"))
}

fn load_person_summaries(
    conn: &Connection,
    person_ids: &[String],
) -> Result<HashMap<String, PersonSummary>> {
    if person_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let unique_ids = unique_preserve(person_ids.iter().cloned());
    let placeholders = vec!["?"; unique_ids.len()].join(", ");
    let sql = format!("{PERSON_SUMMARY_SELECT} WHERE p.person_id IN ({placeholders})");
    let mut stmt = conn
        .prepare(&sql)
        .context("prepare load_person_summaries")?;

    let rows = stmt
        .query_map(params_from_iter(unique_ids.iter()), map_person_summary_row)
        .context("query load_person_summaries")?;

    let mut out = HashMap::new();
    for row in rows {
        let person = row.context("decode load_person_summaries row")?;
        out.insert(person.person_id.clone(), person);
    }

    Ok(out)
}

fn load_person_summary_cached(
    conn: &Connection,
    cache: &mut HashMap<String, Option<PersonSummary>>,
    person_id: &str,
) -> Result<Option<PersonSummary>> {
    if let Some(person) = cache.get(person_id) {
        return Ok(person.clone());
    }

    let person = load_person_summary(conn, person_id)
        .with_context(|| format!("load person summary for cache {person_id}"))?;
    cache.insert(person_id.to_string(), person.clone());
    Ok(person)
}

fn map_person_summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonSummary> {
    let portrait_local_path: Option<String> = row.get(7)?;
    // Keep the absolute local path so callers can load the file directly (Arc<Path>).
    // decorate_portrait_url (virtual "/assets/..." path) is only needed for HTTP-style
    // asset loading which doesn't work reliably in all GPUI render contexts.
    let portrait_url = portrait_local_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .map(str::to_string);
    Ok(PersonSummary {
        person_id: row.get(0)?,
        name: row.get(1)?,
        gender: row.get(2)?,
        lifespan: row.get(3)?,
        birth_date: row.get(4)?,
        death_date: row.get(5)?,
        is_stub: row.get(6)?,
        portrait_url,
        has_parents: row.get::<_, i64>(8).unwrap_or(0) != 0,
        has_children: row.get::<_, i64>(9).unwrap_or(0) != 0,
    })
}

#[derive(Default)]
struct ParentIds {
    father: Option<String>,
    mother: Option<String>,
}

fn load_parent_ids(conn: &Connection, person_id: &str) -> Result<ParentIds> {
    // Fetch father/mother/parent links with the parent's gender for generic 'parent' rows
    let mut stmt = conn
        .prepare(
            "
            SELECT r.relation_type, r.related_person_id, p.gender
            FROM relationships r
            LEFT JOIN persons p ON p.person_id = r.related_person_id
            WHERE r.person_id = ?1
              AND r.relation_type IN ('father', 'mother', 'parent')
            ORDER BY r.relation_type, r.related_person_id
            ",
        )
        .context("prepare load_parent_ids")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .with_context(|| format!("query load_parent_ids for {person_id}"))?;

    let mut parents = ParentIds::default();
    for row in rows {
        let (relation_type, related_person_id, gender) =
            row.context("decode load_parent_ids row")?;
        match relation_type.as_str() {
            "father" if parents.father.is_none() => parents.father = Some(related_person_id),
            "mother" if parents.mother.is_none() => parents.mother = Some(related_person_id),
            "parent" => {
                // Assign to father or mother slot based on gender, or first available slot
                let is_male = gender
                    .as_deref()
                    .is_some_and(|g| g.eq_ignore_ascii_case("m"));
                let is_female = gender
                    .as_deref()
                    .is_some_and(|g| g.eq_ignore_ascii_case("f"));
                if is_male && parents.father.is_none() {
                    parents.father = Some(related_person_id);
                } else if is_female && parents.mother.is_none() {
                    parents.mother = Some(related_person_id);
                } else if parents.father.is_none() {
                    parents.father = Some(related_person_id);
                } else if parents.mother.is_none() {
                    parents.mother = Some(related_person_id);
                }
            }
            _ => {}
        }
    }

    Ok(parents)
}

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
        .prepare(id_sql)
        .context("prepare get_person_siblings ids")?;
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
    let now = crate::db::events::utc_now();
    let mut new_stubs: Vec<String> = Vec::new();
    for sid in &all_ids {
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM persons WHERE person_id = ?1",
                params![sid],
                |_| Ok(true),
            )
            .unwrap_or(false);

        if !exists {
            conn.execute(
                "INSERT OR IGNORE INTO persons(person_id, raw_json, updated_at) VALUES(?1, '{}', ?2)",
                params![sid, now],
            )
            .with_context(|| format!("insert stub person {sid}"))?;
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
        .prepare(&summary_sql)
        .context("prepare get_person_siblings summary")?;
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
        .prepare(id_sql)
        .context("prepare get_person_direct_parents ids")?;
    let all_ids: Vec<String> = id_stmt
        .query_map(params![person_id], |row| row.get(0))
        .context("query parent ids")?
        .filter_map(|r| r.ok())
        .collect();

    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Insert stubs for any parents not yet in `persons` so they appear in the tree.
    let now = crate::db::events::utc_now();
    let mut new_stubs: Vec<String> = Vec::new();
    for sid in &all_ids {
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM persons WHERE person_id = ?1",
                params![sid],
                |_| Ok(true),
            )
            .unwrap_or(false);
        if !exists {
            conn.execute(
                "INSERT OR IGNORE INTO persons(person_id, raw_json, updated_at) VALUES(?1, '{}', ?2)",
                params![sid, now],
            )
            .with_context(|| format!("insert stub parent {sid}"))?;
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
        .prepare(&sql)
        .context("prepare get_person_direct_parents summary")?;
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
        .prepare(id_sql)
        .context("prepare get_person_direct_children ids")?;
    let all_ids: Vec<String> = id_stmt
        .query_map(params![person_id], |row| row.get(0))
        .context("query children ids")?
        .filter_map(|r| r.ok())
        .collect();

    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Insert stubs for any children not yet in `persons` so they appear in the tree.
    let now = crate::db::events::utc_now();
    let mut new_stubs: Vec<String> = Vec::new();
    for sid in &all_ids {
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM persons WHERE person_id = ?1",
                params![sid],
                |_| Ok(true),
            )
            .unwrap_or(false);
        if !exists {
            conn.execute(
                "INSERT OR IGNORE INTO persons(person_id, raw_json, updated_at) VALUES(?1, '{}', ?2)",
                params![sid, now],
            )
            .with_context(|| format!("insert stub child {sid}"))?;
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
        .prepare(&sql)
        .context("prepare get_person_direct_children summary")?;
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
        })
        .collect();
    out.extend(missing);

    Ok(out)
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

fn unique_preserve(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for person_id in ids {
        if person_id.is_empty() || !seen.insert(person_id.clone()) {
            continue;
        }
        out.push(person_id);
    }
    out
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
        .prepare(
            "
            SELECT DISTINCT related_person_id
            FROM relationships
            WHERE person_id = ?1
              AND relation_type IN ('father', 'mother', 'parent')
            ",
        )
        .context("prepare infer_child_coparent direct parents")?;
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
        .prepare(
            "
            SELECT DISTINCT person_id
            FROM relationships
            WHERE related_person_id = ?1
              AND relation_type IN ('child', 'children')
            ",
        )
        .context("prepare infer_child_coparent inverse parents")?;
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
        .prepare(
            "
            SELECT value_json
            FROM relationships
            WHERE person_id = ?1
              AND relation_type IN ('spouse', 'spouses')
            ORDER BY updated_at DESC
            ",
        )
        .context("prepare infer_preferred_spouse_for_root payload")?;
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
