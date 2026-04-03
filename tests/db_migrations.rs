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
