pub mod anniversaries;
pub mod mappers;
pub mod book;
pub mod case_events;
pub mod cases;
pub mod connection;
pub mod dedupe;
pub mod dna;
pub mod dna_export;
pub mod dna_segments;
pub mod dna_snp_annotations;
pub mod dna_traits_crud;
pub mod events;
pub mod export;
mod export_builder;
pub mod external_ids;
pub mod external_payloads;
pub mod haplogroup_db;
pub mod import;
pub mod media;
pub mod media_blobs;
pub mod metadata;
pub mod notes;
pub mod people;
pub mod person_detail;
pub mod person_facts;
pub mod person_facts_v2;
pub mod person_names;
pub mod places;
pub mod place_geocache;
pub mod places_seed;
pub mod pool;
pub mod relationship_facts;
pub mod relationships;
pub mod repository;
pub mod runs;
pub mod snp_library;
pub mod sources;
pub mod status;
pub mod sync;
pub mod timeline;
pub mod tree;

mod migrations;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde_json::Value;

pub fn open_connection(db_path: &Path) -> Result<Connection> {
    let db_dir = db_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(db_dir)
        .with_context(|| format!("failed to create db directory {}", db_dir.display()))?;

    let conn = Connection::open(db_path)
        .with_context(|| format!("failed to open sqlite database {}", db_path.display()))?;
    migrations::configure_connection(&conn).context("configure sqlite connection")?;
    Ok(conn)
}

pub fn ensure_schema(conn: &mut Connection) -> Result<()> {
    migrations::configure_connection(conn)?;
    migrations::run_migrations(conn)?;
    // Repairs run asynchronously in the background after the GUI starts
    // (see GpuiRoot::schedule_startup_repairs).  Running them here on the
    // main thread added ~200-500 ms to startup on large databases.
    Ok(())
}

/// Run after the GUI is open.  Opens its own connection so the main thread
/// is never blocked.  Both functions fast-path to Ok(0) when there is
/// nothing to repair.
pub fn run_startup_repairs(db_path: &std::path::Path) -> Result<()> {
    let mut conn = open_connection(db_path)?;
    repair_person_display_names(&mut conn)?;
    repair_gedcom_person_sync_state(&mut conn)?;
    // Seed places DB on first use (no-op if already populated).
    let _ = places::seed_if_empty(&conn);
    Ok(())
}

pub fn repair_person_display_names(conn: &mut Connection) -> Result<usize> {
    #[derive(Debug)]
    struct MissingNameRow {
        person_id: String,
        raw_json: String,
    }

    let mut stmt = conn
        .prepare(
            "
            SELECT person_id, raw_json
            FROM persons
            WHERE trim(COALESCE(name, '')) = ''
            ORDER BY person_id
            ",
        )
        .context("prepare repair_person_display_names scan")?;

    let candidates = stmt
        .query_map([], |row| {
            Ok(MissingNameRow {
                person_id: row.get(0)?,
                raw_json: row.get(1)?,
            })
        })
        .context("query repair_person_display_names scan")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect repair_person_display_names scan")?;
    drop(stmt);

    if candidates.is_empty() {
        return Ok(0);
    }

    let tx = conn
        .transaction()
        .context("open repair_person_display_names tx")?;
    let mut repaired = 0usize;

    for candidate in candidates {
        let existing_name_rows = person_names::list_person_names(&tx, &candidate.person_id)
            .with_context(|| format!("list person_names for {}", candidate.person_id))?;

        let mut normalized_names = Vec::with_capacity(existing_name_rows.len());
        for row in existing_name_rows {
            let row_id = row.id;
            let original_full_text = row.full_text.clone();
            let mut normalized: crate::domain::person::PersonName = row.into();
            normalized.compute_full_text();
            if normalized.full_text != original_full_text && !normalized.full_text.trim().is_empty()
            {
                tx.execute(
                    "UPDATE person_names SET full_text = ?1 WHERE id = ?2",
                    params![normalized.full_text.clone(), row_id],
                )
                .with_context(|| {
                    format!("update person_names.full_text for {}", candidate.person_id)
                })?;
            }
            normalized_names.push(normalized);
        }

        let mut derived_name = normalized_names
            .iter()
            .find(|name| name.preferred && name.has_content())
            .or_else(|| normalized_names.iter().find(|name| name.has_content()))
            .map(|name| name.full_text.trim().to_string())
            .filter(|name| !name.is_empty());

        if derived_name.is_none() {
            let raw: Value = serde_json::from_str(&candidate.raw_json).unwrap_or(Value::Null);

            if normalized_names.is_empty() {
                let draft = crate::sync::fs_mapper::draft_from_fs_json(&candidate.person_id, &raw);
                for name in &draft.names {
                    person_names::insert_person_name(&tx, &candidate.person_id, name)
                        .with_context(|| {
                            format!("insert repaired person_name for {}", candidate.person_id)
                        })?;
                }
            }

            derived_name = crate::sync::fs_mapper::preferred_display_name_from_fs_json(&raw);
        }

        if let Some(display_name) = derived_name {
            tx.execute(
                "UPDATE persons SET name = ?1 WHERE person_id = ?2",
                params![display_name, candidate.person_id],
            )
            .with_context(|| format!("repair persons.name for {}", candidate.person_id))?;
            repaired += 1;
        }
    }

    tx.commit()
        .context("commit repair_person_display_names tx")?;
    Ok(repaired)
}

pub fn repair_gedcom_person_sync_state(conn: &mut Connection) -> Result<usize> {
    #[derive(Debug)]
    struct MissingSyncRow {
        person_id: String,
        updated_at: Option<String>,
        raw_json: String,
    }

    let mut stmt = conn
        .prepare(
            "
            SELECT p.person_id, p.updated_at, p.raw_json
            FROM persons p
            LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
            WHERE pss.person_id IS NULL
            ORDER BY p.person_id
            ",
        )
        .context("prepare repair_gedcom_person_sync_state scan")?;

    let candidates = stmt
        .query_map([], |row| {
            Ok(MissingSyncRow {
                person_id: row.get(0)?,
                updated_at: row.get(1)?,
                raw_json: row.get(2)?,
            })
        })
        .context("query repair_gedcom_person_sync_state scan")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect repair_gedcom_person_sync_state scan")?;
    drop(stmt);

    if candidates.is_empty() {
        return Ok(0);
    }

    let tx = conn
        .transaction()
        .context("open repair_gedcom_person_sync_state tx")?;
    let now = events::utc_now();
    let mut repaired = 0usize;

    for candidate in candidates {
        let raw: Value = serde_json::from_str(&candidate.raw_json).unwrap_or(Value::Null);
        let is_gedcom_import = raw
            .get("source")
            .and_then(Value::as_str)
            .is_some_and(|source| source == "gedcom_import");
        if !is_gedcom_import {
            continue;
        }

        let fetched_at = candidate
            .updated_at
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(now.as_str());

        tx.execute(
            "
            INSERT INTO person_sync_state(person_id, last_fetched_at)
            VALUES(?1, ?2)
            ",
            params![candidate.person_id, fetched_at],
        )
        .with_context(|| format!("repair person_sync_state for {}", candidate.person_id))?;
        repaired += 1;
    }

    tx.commit()
        .context("commit repair_gedcom_person_sync_state tx")?;
    Ok(repaired)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::OptionalExtension;

    #[test]
    fn repair_person_display_names_backfills_from_structured_and_raw_names() -> Result<()> {
        let mut conn = Connection::open_in_memory().context("open memory db")?;
        ensure_schema(&mut conn)?;

        conn.execute(
            "INSERT INTO persons(
                person_id, name, gender, lifespan, birth_date, birth_place,
                death_date, death_place, raw_json, updated_at
            ) VALUES (?1, '', NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
            params!["P-1"],
        )?;
        conn.execute(
            "INSERT INTO person_names(
                person_id, name_type, preferred, full_text, given_name, surname,
                prefix, suffix, language
            ) VALUES (?1, 'birth', 1, '', ?2, ?3, NULL, NULL, NULL)",
            params!["P-1", "Ana", "Pérez"],
        )?;

        conn.execute(
            "INSERT INTO persons(
                person_id, name, gender, lifespan, birth_date, birth_place,
                death_date, death_place, raw_json, updated_at
            ) VALUES (?1, '', NULL, NULL, NULL, NULL, NULL, NULL, ?2, '2024-01-01T00:00:00')",
            params![
                "P-2",
                r#"{
                    "id":"P-2",
                    "names":[{"preferred":true,"nameForms":[{"parts":[
                        {"type":"http://gedcomx.org/Given","value":"Luis"},
                        {"type":"http://gedcomx.org/Surname","value":"García"}
                    ]}]}]
                }"#
            ],
        )?;

        let repaired = repair_person_display_names(&mut conn)?;
        assert_eq!(repaired, 2);

        let p1_name: Option<String> = conn.query_row(
            "SELECT name FROM persons WHERE person_id = 'P-1'",
            [],
            |row| row.get(0),
        )?;
        let p2_name: Option<String> = conn.query_row(
            "SELECT name FROM persons WHERE person_id = 'P-2'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(p1_name.as_deref(), Some("Ana Pérez"));
        assert_eq!(p2_name.as_deref(), Some("Luis García"));

        let p2_structured_name: Option<String> = conn.query_row(
            "SELECT full_text FROM person_names WHERE person_id = 'P-2' LIMIT 1",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(p2_structured_name.as_deref(), Some("Luis García"));

        Ok(())
    }

    #[test]
    fn repair_gedcom_person_sync_state_marks_imported_people_as_materialized() -> Result<()> {
        let mut conn = Connection::open_in_memory().context("open memory db")?;
        ensure_schema(&mut conn)?;

        conn.execute(
            "INSERT INTO persons(
                person_id, name, gender, lifespan, birth_date, birth_place,
                death_date, death_place, raw_json, updated_at
            ) VALUES (?1, ?2, NULL, NULL, NULL, NULL, NULL, NULL, ?3, ?4)",
            params![
                "GED-0000001",
                "Ana Pérez",
                r#"{"source":"gedcom_import","xref":"@I1@","name":"Ana /Pérez/"}"#,
                "2024-02-03T04:05:06"
            ],
        )?;
        conn.execute(
            "INSERT INTO persons(
                person_id, name, gender, lifespan, birth_date, birth_place,
                death_date, death_place, raw_json, updated_at
            ) VALUES (?1, '', NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
            params!["P-STUB"],
        )?;

        let repaired = repair_gedcom_person_sync_state(&mut conn)?;
        assert_eq!(repaired, 1);

        let gedcom_last_fetched: Option<String> = conn.query_row(
            "SELECT last_fetched_at FROM person_sync_state WHERE person_id = 'GED-0000001'",
            [],
            |row| row.get(0),
        )?;
        let stub_last_fetched: Option<String> = conn
            .query_row(
                "SELECT last_fetched_at FROM person_sync_state WHERE person_id = 'P-STUB'",
                [],
                |row| row.get(0),
            )
            .optional()?
            .flatten();

        assert_eq!(gedcom_last_fetched.as_deref(), Some("2024-02-03T04:05:06"));
        assert_eq!(stub_last_fetched, None);

        Ok(())
    }
}
