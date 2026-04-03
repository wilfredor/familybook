use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use tempfile::tempdir;

use familybook::db;

#[test]
fn fresh_database_reaches_schema_v11() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("fresh.sqlite");

    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    let schema_version = db::read_schema_version(&conn)?;
    assert_eq!(schema_version, 11);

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

    for table in [
        "metadata",
        "persons",
        "relationships",
        "media_items",
        "dna_segments",
        "dna_raw_snps",
        "dna_traits",
        "dna_ethnicity",
        "dna_haplogroups",
        "dna_matches",
        "duplicate_pair_ignored",
        "person_aliases",
        "historical_events",
        "refinery_schema_history",
        "person_names",
        "person_facts_v2",
        "relationship_facts",
        "person_external_ids",
        "dna_snp_annotations",
    ] {
        assert!(table_exists(&conn, table)?, "missing table {table}");
    }

    Ok(())
}

#[test]
fn migrates_legacy_schema_v3_to_v11() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("legacy_v3.sqlite");
    seed_legacy_v3_schema(&db_path)?;

    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    assert_eq!(db::read_schema_version(&conn)?, 11);
    assert!(table_has_column(&conn, "media_items", "memory_key")?);
    assert!(table_has_column(&conn, "media_items", "source_key")?);
    assert!(table_has_column(
        &conn,
        "person_sync_state",
        "last_relationships_at"
    )?);
    assert!(table_has_column(
        &conn,
        "relationships",
        "fs_relationship_id"
    )?);
    assert!(table_has_column(&conn, "dna_segments", "match_name")?);
    assert!(table_has_column(&conn, "dna_segments", "segment_kind")?);
    assert!(table_exists(&conn, "person_aliases")?);
    assert!(table_exists(&conn, "person_names")?);
    assert!(table_exists(&conn, "person_facts_v2")?);
    assert!(table_exists(&conn, "relationship_facts")?);
    assert!(table_exists(&conn, "person_external_ids")?);
    assert!(table_exists(&conn, "dna_snp_annotations")?);

    Ok(())
}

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
        assert_eq!(db::read_schema_version(&conn)?, 11);
    }

    Ok(())
}

fn seed_legacy_v3_schema(db_path: &std::path::Path) -> Result<()> {
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        r#"
        CREATE TABLE metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        INSERT INTO metadata(key, value) VALUES('schema_version', '3');

        CREATE TABLE sync_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            started_at TEXT NOT NULL,
            finished_at TEXT,
            status TEXT NOT NULL DEFAULT 'running',
            root_person_id TEXT NOT NULL,
            generations INTEGER NOT NULL,
            base_url TEXT NOT NULL,
            last_error TEXT,
            persons_count INTEGER NOT NULL DEFAULT 0,
            relationships_count INTEGER NOT NULL DEFAULT 0,
            notes_count INTEGER NOT NULL DEFAULT 0,
            sources_count INTEGER NOT NULL DEFAULT 0,
            memories_count INTEGER NOT NULL DEFAULT 0,
            media_count INTEGER NOT NULL DEFAULT 0,
            jobs_done INTEGER NOT NULL DEFAULT 0,
            jobs_failed INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE person_sync_state (
            person_id TEXT PRIMARY KEY,
            last_fetched_at TEXT,
            last_notes_at TEXT,
            last_sources_at TEXT,
            last_memories_at TEXT,
            last_portrait_at TEXT,
            last_run_id INTEGER,
            FOREIGN KEY (last_run_id) REFERENCES sync_runs(id) ON DELETE SET NULL
        );

        CREATE TABLE persons (
            person_id TEXT PRIMARY KEY,
            name TEXT,
            gender TEXT,
            lifespan TEXT,
            birth_date TEXT,
            birth_place TEXT,
            death_date TEXT,
            death_place TEXT,
            raw_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE person_facts (
            person_id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            fact_type TEXT,
            date_original TEXT,
            place_original TEXT,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (person_id, seq),
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );

        CREATE TABLE relationships (
            person_id TEXT NOT NULL,
            relation_type TEXT NOT NULL,
            related_person_id TEXT NOT NULL,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (person_id, relation_type, related_person_id),
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );

        CREATE TABLE media_items (
            media_key TEXT PRIMARY KEY,
            person_id TEXT NOT NULL,
            media_role TEXT NOT NULL,
            title TEXT,
            remote_url TEXT,
            local_path TEXT,
            mime_type TEXT,
            bytes_size INTEGER,
            sha256 TEXT,
            status TEXT NOT NULL,
            raw_json TEXT,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );
        "#,
    )?;

    Ok(())
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |row| row.get(0),
        )
        .optional()?;
    Ok(exists.is_some())
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for row in rows {
        if row? == column {
            return Ok(true);
        }
    }
    Ok(false)
}
