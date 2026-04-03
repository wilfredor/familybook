use anyhow::Result;
use rusqlite::Connection;
use tempfile::tempdir;

use familybook::db;

/// Fresh database gets all expected tables.
#[test]
fn fresh_database_has_all_tables() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("fresh.sqlite");

    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    for table in [
        "metadata",
        "persons",
        "person_facts",
        "relationships",
        "media_items",
        "sync_runs",
        "person_sync_state",
        "dna_segments",
        "dna_raw_snps",
        "dna_traits",
        "dna_ethnicity",
        "dna_haplogroups",
        "dna_matches",
        "dna_snp_annotations",
        "haplogroup_db",
        "haplogroup_scores",
        "duplicate_pair_ignored",
        "person_aliases",
        "historical_events",
        "person_names",
        "person_facts_v2",
        "relationship_facts",
        "person_external_ids",
    ] {
        assert!(table_exists(&conn, table)?, "missing table {table}");
    }

    Ok(())
}

/// Default sync-config keys are seeded on creation.
#[test]
fn fresh_database_seeds_sync_config() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("seeded.sqlite");

    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    use rusqlite::OptionalExtension;
    for key in [
        "sync_stale_person_hours",
        "sync_stale_notes_hours",
        "sync_stale_sources_hours",
        "sync_stale_memories_hours",
        "sync_stale_portraits_hours",
        "sync_max_retries",
        "sync_retry_delay_minutes",
    ] {
        let value: Option<String> = conn
            .query_row("SELECT value FROM metadata WHERE key=?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        assert!(value.is_some(), "missing metadata key {key}");
    }

    Ok(())
}

/// Calling ensure_schema twice on the same file is a no-op (idempotent).
#[test]
fn ensure_schema_is_idempotent() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("idempotent.sqlite");

    {
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;
    }
    {
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;
    }

    Ok(())
}

/// Data inserted before a second ensure_schema call is preserved.
#[test]
fn ensure_schema_preserves_existing_data() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("preserve.sqlite");

    // First open — create schema and insert a person row.
    {
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;
        conn.execute(
            "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place, \
             death_date, death_place, raw_json, updated_at) \
             VALUES('TEST-001', 'Prueba Uno', 'M', NULL, NULL, NULL, NULL, NULL, '{}', \
             datetime('now'))",
            [],
        )?;
    }

    // Second open — run schema again (idempotent).
    {
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;

        use rusqlite::OptionalExtension;
        let name: Option<String> = conn
            .query_row(
                "SELECT name FROM persons WHERE person_id='TEST-001'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        assert_eq!(
            name.as_deref(),
            Some("Prueba Uno"),
            "ensure_schema must not drop existing rows"
        );
    }

    Ok(())
}

/// All performance-critical indices exist after schema initialisation.
#[test]
fn fresh_database_has_all_indices() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("indices.sqlite");

    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    for idx in [
        "idx_person_facts_person_id",
        "idx_person_notes_person_id",
        "idx_person_sources_person_id",
        "idx_person_memories_person_id",
        "idx_sync_queue_status",
        "idx_sync_queue_person_id",
        "idx_dna_segments_person_id",
        "idx_dna_segments_match_name",
        "idx_dna_raw_snps_person_id",
        "idx_dna_raw_snps_rsid",
        "idx_dna_ethnicity_person_id",
        "idx_dna_matches_person_id",
        "idx_dna_snp_annotations_gene",
        "idx_haplogroup_db_type",
        "idx_haplogroup_scores_person",
        "idx_person_names_person_id",
        "idx_person_names_preferred",
        "idx_person_facts_v2_person",
        "idx_person_facts_v2_type",
        "idx_person_external_ids_person",
    ] {
        assert!(index_exists(&conn, idx)?, "missing index {idx}");
    }

    Ok(())
}

/// ensure_schema applied to a DB that only has the metadata table (simulated
/// old/partial schema) adds all missing tables without error.
#[test]
fn ensure_schema_recovers_partial_database() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("partial.sqlite");

    // Bootstrap a "legacy" DB with only the metadata table.
    {
        let conn = db::open_connection(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO metadata(key, value) VALUES('legacy_key', 'legacy_value');",
        )?;
    }

    // ensure_schema must add every missing table.
    {
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;

        for table in ["persons", "relationships", "dna_segments", "person_names"] {
            assert!(
                table_exists(&conn, table)?,
                "missing table {table} after recovery"
            );
        }

        // Legacy data must survive.
        use rusqlite::OptionalExtension;
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM metadata WHERE key='legacy_key'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        assert_eq!(
            val.as_deref(),
            Some("legacy_value"),
            "legacy metadata must be preserved"
        );
    }

    Ok(())
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
    use rusqlite::OptionalExtension;
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |row| row.get(0),
        )
        .optional()?;
    Ok(exists.is_some())
}

fn index_exists(conn: &Connection, index: &str) -> Result<bool> {
    use rusqlite::OptionalExtension;
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='index' AND name=?1",
            [index],
            |row| row.get(0),
        )
        .optional()?;
    Ok(exists.is_some())
}
