use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use super::types::PersonSummary;

pub(super) const PERSON_SUMMARY_SELECT: &str = "
    SELECT p.person_id,
           COALESCE(
               NULLIF(trim(p.name), ''),
               (
                   SELECT COALESCE(
                       NULLIF(trim(pn.full_text), ''),
                       NULLIF(
                           trim(
                               COALESCE(pn.prefix || ' ', '') ||
                               COALESCE(pn.given_name || ' ', '') ||
                               COALESCE(pn.surname || ' ', '') ||
                               COALESCE(pn.suffix, '')
                           ),
                           ''
                       )
                   )
                   FROM person_names pn
                   WHERE pn.person_id = p.person_id
                     AND pn.preferred = 1
                   ORDER BY pn.id ASC
                   LIMIT 1
               )
           ) AS name,
           p.gender, p.lifespan, p.birth_date, p.death_date,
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
           ) AS has_children,
           EXISTS(
               SELECT 1 FROM relationships r
               WHERE r.person_id = p.person_id
                 AND r.relation_type IN ('spouse', 'spouses')
            ) OR EXISTS(
               SELECT 1 FROM relationships r
               WHERE r.related_person_id = p.person_id
                 AND r.relation_type IN ('spouse', 'spouses')
           ) AS has_spouse
    FROM persons p
    LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
";

pub(super) fn load_person_summary(
    conn: &Connection,
    person_id: &str,
) -> Result<Option<PersonSummary>> {
    let sql = format!("{PERSON_SUMMARY_SELECT} WHERE p.person_id = ?1");
    conn.prepare_cached(&sql)
        .context("prepare_cached load_person_summary")?
        .query_row(params![person_id], map_person_summary_row)
        .optional()
        .with_context(|| format!("query person summary for {person_id}"))
}

pub(super) fn load_person_summaries(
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
        .prepare_cached(&sql)
        .context("prepare_cached load_person_summaries")?;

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

pub(super) fn load_person_summary_cached(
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

pub(super) fn map_person_summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonSummary> {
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
        has_spouse: row.get::<_, i64>(10).unwrap_or(0) != 0,
    })
}

pub(super) fn people_for_ids(
    ids: &[String],
    people_map: &HashMap<String, PersonSummary>,
) -> Vec<PersonSummary> {
    ids.iter()
        .filter_map(|person_id| people_map.get(person_id).cloned())
        .collect()
}

pub(super) fn unique_preserve(ids: impl IntoIterator<Item = String>) -> Vec<String> {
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

#[derive(Default)]
pub(super) struct ParentIds {
    pub father: Option<String>,
    pub mother: Option<String>,
}

pub(super) fn load_parent_ids(conn: &Connection, person_id: &str) -> Result<ParentIds> {
    // Fetch father/mother/parent links with the parent's gender for generic 'parent' rows
    let mut stmt = conn
        .prepare_cached(
            "
            SELECT r.relation_type, r.related_person_id, p.gender
            FROM relationships r
            LEFT JOIN persons p ON p.person_id = r.related_person_id
            WHERE r.person_id = ?1
              AND r.relation_type IN ('father', 'mother', 'parent')
            ORDER BY r.relation_type, r.related_person_id
            ",
        )
        .context("prepare_cached load_parent_ids")?;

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
