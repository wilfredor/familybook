use std::collections::{BTreeMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use crate::db::people::decorate_portrait_url;
use crate::db::person_facts;

use super::normalizers;
use super::{PersonDetailPerson, PersonFact, RelatedPersonSummary, RelationshipRow};

pub(super) fn load_person_detail_person(
    conn: &Connection,
    person_id: &str,
) -> Result<Option<PersonDetailPerson>> {
    let mut stmt = conn
        .prepare_cached(
            "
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
                   p.gender, p.lifespan,
                   p.birth_date, p.birth_place, p.death_date, p.death_place,
                   p.updated_at, pss.last_fetched_at,
                   (
                       SELECT mi.local_path
                       FROM media_items mi
                       WHERE mi.person_id = p.person_id
                         AND mi.media_role = 'portrait'
                         AND mi.local_path IS NOT NULL
                       ORDER BY mi.updated_at DESC
                       LIMIT 1
                   ) AS portrait_local_path,
                   CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub
            FROM persons p
            LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
            WHERE p.person_id = ?1
            ",
        )
        .context("prepare_cached get_person_detail person")?;

    stmt.query_row(params![person_id], |row| {
        let portrait_local_path: Option<String> = row.get(10)?;
        let portrait_url = decorate_portrait_url(portrait_local_path.as_deref());
        Ok(PersonDetailPerson {
            person_id: row.get(0)?,
            name: row.get(1)?,
            gender: row.get(2)?,
            lifespan: row.get(3)?,
            birth_date: row.get(4)?,
            birth_place: row.get(5)?,
            death_date: row.get(6)?,
            death_place: row.get(7)?,
            updated_at: row.get(8)?,
            last_fetched_at: row.get(9)?,
            is_stub: row.get(11)?,
            portrait_local_path,
            portrait_url,
        })
    })
    .optional()
    .context("query get_person_detail person")
}

pub(super) fn list_person_detail_facts(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<PersonFact>> {
    let mut out = Vec::new();
    let rows = person_facts::list_person_facts(conn, person_id)
        .with_context(|| format!("list compatible facts for {person_id}"))?;

    for row in rows {
        if let Some(normalized) = normalizers::normalize_fact(
            row.seq,
            row.fact_id,
            &row.fact_type,
            row.date_original.as_deref(),
            row.place_original.as_deref(),
            row.fact_value,
            row.fact_url,
        ) {
            out.push(normalized);
        }
    }
    Ok(out)
}

pub(super) fn list_person_detail_notes(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<(Option<String>, Option<String>)>> {
    let mut stmt = conn
        .prepare_cached(
            "
            SELECT subject, text_value
            FROM person_notes
            WHERE person_id = ?1
            ORDER BY updated_at DESC, note_key
            ",
        )
        .context("prepare_cached get_person_detail notes")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })
        .context("query get_person_detail notes")?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.context("decode get_person_detail notes row")?);
    }
    Ok(out)
}

pub(super) fn list_person_detail_relationships(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<RelationshipRow>> {
    // Query direct relationships PLUS inferred reverse relationships so that
    // stub / partially-synced people still show their family graph.
    let mut stmt = conn
        .prepare_cached(
            "
            SELECT relation_type, related_person_id, fs_relationship_id
            FROM relationships
            WHERE person_id = ?1

            UNION

            -- Inferred parents: someone lists ?1 as their child;
            -- use their gender to pick father/mother/parent.
            SELECT
                CASE COALESCE(p.gender, '')
                    WHEN 'Male'   THEN 'father'
                    WHEN 'Female' THEN 'mother'
                    ELSE               'parent'
                END AS relation_type,
                r.person_id        AS related_person_id,
                r.fs_relationship_id
            FROM relationships r
            JOIN persons p ON p.person_id = r.person_id
            WHERE r.related_person_id = ?1
              AND r.relation_type IN ('child', 'children')

            UNION

            -- Inferred children: someone lists ?1 as their father/mother/parent
            SELECT
                'children'         AS relation_type,
                r.person_id        AS related_person_id,
                r.fs_relationship_id
            FROM relationships r
            WHERE r.related_person_id = ?1
              AND r.relation_type IN ('father', 'mother', 'parent')

            UNION

            -- Inferred spouses: someone lists ?1 as their spouse
            SELECT
                'spouses'          AS relation_type,
                r.person_id        AS related_person_id,
                r.fs_relationship_id
            FROM relationships r
            WHERE r.related_person_id = ?1
              AND r.relation_type IN ('spouse', 'spouses')

            ORDER BY relation_type, related_person_id
            ",
        )
        .context("prepare get_person_detail relationships")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(RelationshipRow {
                relation_type: row.get(0)?,
                related_person_id: row.get(1)?,
                fs_relationship_id: row.get(2)?,
            })
        })
        .context("query get_person_detail relationships")?;

    let raw = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_person_detail relationships")?;

    // Deduplicate by (relation_type, related_person_id): UNION deduplicates only when all
    // columns match, so rows with the same pair but different fs_relationship_id (one NULL,
    // one non-NULL) would appear twice. Keep the first occurrence for each pair.
    let mut seen = HashSet::new();
    let deduped = raw
        .into_iter()
        .filter(|r| seen.insert((r.relation_type.clone(), r.related_person_id.clone())))
        .collect();
    Ok(deduped)
}

pub(super) fn collect_related_ids(relationships: &[RelationshipRow]) -> Vec<String> {
    let mut related_ids = Vec::new();
    for rel in relationships {
        if !related_ids.iter().any(|id| id == &rel.related_person_id) {
            related_ids.push(rel.related_person_id.clone());
        }
    }
    related_ids
}

pub(super) fn list_related_people(
    conn: &Connection,
    related_ids: &[String],
) -> Result<BTreeMap<String, RelatedPersonSummary>> {
    if related_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let placeholders = vec!["?"; related_ids.len()].join(", ");
    let sql = format!(
        "
        SELECT p.person_id, p.name, p.lifespan, p.birth_date, p.death_date,
               CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub,
               (
                   SELECT mi.local_path
                   FROM media_items mi
                   WHERE mi.person_id = p.person_id
                     AND mi.media_role = 'portrait'
                     AND mi.local_path IS NOT NULL
                   ORDER BY mi.updated_at DESC
                   LIMIT 1
               ) AS portrait_local_path
        FROM persons p
        LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
        WHERE p.person_id IN ({placeholders})
        "
    );

    let mut stmt = conn
        .prepare_cached(&sql)
        .context("prepare_cached get_person_detail related_people")?;
    let rows = stmt
        .query_map(params_from_iter(related_ids.iter()), |row| {
            let portrait_local_path: Option<String> = row.get(6)?;
            let portrait_url = decorate_portrait_url(portrait_local_path.as_deref());
            Ok(RelatedPersonSummary {
                person_id: row.get(0)?,
                name: row.get(1)?,
                lifespan: row.get(2)?,
                birth_date: row.get(3)?,
                death_date: row.get(4)?,
                is_stub: row.get(5)?,
                portrait_local_path,
                portrait_url,
            })
        })
        .context("query get_person_detail related_people")?;

    let mut map = BTreeMap::new();
    for row in rows {
        let person = row.context("decode get_person_detail related_people row")?;
        map.insert(person.person_id.clone(), person);
    }
    Ok(map)
}
