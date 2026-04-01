pub mod adapters;
pub mod book;
pub mod connection;
pub mod dedupe;
pub mod dna;
pub mod dna_analysis;
pub mod dna_segments;
pub mod events;
pub mod export;
pub mod external_ids;
pub mod external_payloads;
pub mod import;
pub mod mappers;
pub mod media;
pub mod people;
pub mod person_detail;
pub mod person_facts;
pub mod person_facts_v2;
pub mod person_names;
pub mod relationships;
pub mod repository;
pub mod runs;
pub mod sources;
pub mod status;
pub mod sync;
pub mod timeline;
pub mod tree;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use refinery::embed_migrations;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

const SCHEMA_VERSION: i64 = 10;
const DEFAULT_SYNC_CONFIG: [(&str, &str); 7] = [
    ("sync_stale_person_hours", "24"),
    ("sync_stale_notes_hours", "72"),
    ("sync_stale_sources_hours", "72"),
    ("sync_stale_memories_hours", "168"),
    ("sync_stale_portraits_hours", "720"),
    ("sync_max_retries", "3"),
    ("sync_retry_delay_minutes", "10"),
];

mod embedded {
    use super::embed_migrations;
    // Refinery keeps the bootstrap SQL history aligned with the legacy Python DB.
    // Later schema evolution happens through the idempotent Rust migrations below.
    embed_migrations!("migrations");
}

pub fn open_connection(db_path: &Path) -> Result<Connection> {
    let db_dir = db_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(db_dir)
        .with_context(|| format!("failed to create db directory {}", db_dir.display()))?;

    let conn = Connection::open(db_path)
        .with_context(|| format!("failed to open sqlite database {}", db_path.display()))?;
    configure_connection(&conn).context("configure sqlite connection")?;
    Ok(conn)
}

pub fn read_schema_version(conn: &Connection) -> Result<i64> {
    let version_text: Option<String> = conn
        .query_row(
            "SELECT value FROM metadata WHERE key='schema_version'",
            [],
            |row| row.get(0),
        )
        .optional()
        .context("failed to read metadata.schema_version")?;

    Ok(version_text
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0))
}

pub fn ensure_schema(conn: &mut Connection) -> Result<()> {
    configure_connection(conn).context("configure sqlite connection for schema ensure")?;
    // Step 1: run embedded SQL migrations. In practice only V1 carries schema,
    // while V2..V9 are reserved placeholders kept to preserve refinery history.
    embedded::migrations::runner()
        .run(conn)
        .context("failed to run embedded refinery migrations")?;

    let tx = conn
        .transaction()
        .context("failed to open transaction for schema ensure")?;

    // Step 2: apply idempotent Rust migrations for versions introduced after the
    // original embedded SQL baseline. This keeps upgrades deterministic without
    // rewriting existing refinery history for deployed databases.
    let current_version =
        read_schema_version_tx(&tx).context("failed to read current schema version")?;
    if current_version < 4 {
        apply_migration_v4(&tx).context("failed to apply migration v4")?;
    }
    if current_version < 5 {
        apply_migration_v5(&tx).context("failed to apply migration v5")?;
    }
    if current_version < 6 {
        apply_migration_v6(&tx).context("failed to apply migration v6")?;
    }
    if current_version < 7 {
        apply_migration_v7(&tx).context("failed to apply migration v7")?;
    }
    if current_version < 8 {
        apply_migration_v8(&tx).context("failed to apply migration v8")?;
    }
    if current_version < 9 {
        apply_migration_v9(&tx).context("failed to apply migration v9")?;
    }
    if current_version < 10 {
        apply_migration_v10(&tx).context("failed to apply migration v10")?;
    }

    tx.execute(
        "
        INSERT INTO metadata(key, value) VALUES('schema_version', ?1)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value
        ",
        [SCHEMA_VERSION.to_string()],
    )
    .context("failed to upsert metadata.schema_version")?;

    for (key, value) in DEFAULT_SYNC_CONFIG {
        tx.execute(
            "
            INSERT INTO metadata(key, value) VALUES(?1, ?2)
            ON CONFLICT(key) DO NOTHING
            ",
            params![key, value],
        )
        .with_context(|| format!("failed to upsert metadata key {key}"))?;
    }

    if table_has_column(&tx, "dna_segments", "match_name")
        .context("failed to inspect dna_segments.match_name column")?
    {
        tx.execute(
            "CREATE INDEX IF NOT EXISTS idx_dna_segments_match_name ON dna_segments(person_id, match_name)",
            [],
        )
        .context("failed to ensure idx_dna_segments_match_name")?;
    }

    tx.commit().context("failed to commit schema transaction")?;
    Ok(())
}

fn configure_connection(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")
        .context("failed to set PRAGMA foreign_keys=ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .context("failed to set PRAGMA journal_mode=WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .context("failed to set PRAGMA synchronous=NORMAL")?;
    Ok(())
}

fn read_schema_version_tx(tx: &Transaction<'_>) -> Result<i64> {
    let version_text: Option<String> = tx
        .query_row(
            "SELECT value FROM metadata WHERE key='schema_version'",
            [],
            |row| row.get(0),
        )
        .optional()
        .context("failed to read metadata.schema_version in transaction")?;

    Ok(version_text
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0))
}

fn table_has_column(tx: &Transaction<'_>, table: &str, column: &str) -> Result<bool> {
    anyhow::ensure!(
        is_safe_identifier(table),
        "invalid table identifier for PRAGMA table_info: {table}"
    );
    anyhow::ensure!(
        is_safe_identifier(column),
        "invalid column identifier for PRAGMA table_info: {column}"
    );
    let sql = format!("PRAGMA table_info({table})");
    let mut stmt = tx
        .prepare(&sql)
        .with_context(|| format!("failed to inspect table columns: {table}"))?;

    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .with_context(|| format!("failed to query table_info for {table}"))?;

    for existing in columns {
        if existing.context("failed to decode pragma table_info row")? == column {
            return Ok(true);
        }
    }

    Ok(false)
}

fn is_safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn apply_migration_v4(tx: &Transaction<'_>) -> Result<()> {
    if !table_has_column(tx, "media_items", "memory_key")? {
        tx.execute("ALTER TABLE media_items ADD COLUMN memory_key TEXT", [])
            .context("failed migration v4: add media_items.memory_key")?;
    }
    if !table_has_column(tx, "media_items", "source_key")? {
        tx.execute("ALTER TABLE media_items ADD COLUMN source_key TEXT", [])
            .context("failed migration v4: add media_items.source_key")?;
    }
    if !table_has_column(tx, "person_sync_state", "last_relationships_at")? {
        tx.execute(
            "ALTER TABLE person_sync_state ADD COLUMN last_relationships_at TEXT",
            [],
        )
        .context("failed migration v4: add person_sync_state.last_relationships_at")?;
    }
    if !table_has_column(tx, "relationships", "fs_relationship_id")? {
        tx.execute(
            "ALTER TABLE relationships ADD COLUMN fs_relationship_id TEXT",
            [],
        )
        .context("failed migration v4: add relationships.fs_relationship_id")?;
    }

    tx.execute(
        "CREATE INDEX IF NOT EXISTS idx_person_facts_person_id ON person_facts(person_id)",
        [],
    )
    .context("failed migration v4: create idx_person_facts_person_id")?;

    Ok(())
}

fn apply_migration_v5(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS dna_segments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id TEXT NOT NULL,
            source TEXT NOT NULL,
            chromosome TEXT NOT NULL,
            start_pos INTEGER NOT NULL,
            end_pos INTEGER NOT NULL,
            centimorgans REAL,
            ancestry TEXT,
            uploaded_at TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id)
        );
        CREATE INDEX IF NOT EXISTS idx_dna_segments_person_id ON dna_segments(person_id);
        ",
    )
    .context("failed migration v5")?;

    Ok(())
}

fn apply_migration_v6(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS duplicate_pair_ignored (
            person_id_a TEXT NOT NULL,
            person_id_b TEXT NOT NULL,
            reason TEXT,
            created_at TEXT NOT NULL,
            PRIMARY KEY (person_id_a, person_id_b),
            FOREIGN KEY (person_id_a) REFERENCES persons(person_id) ON DELETE CASCADE,
            FOREIGN KEY (person_id_b) REFERENCES persons(person_id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_duplicate_pair_ignored_a ON duplicate_pair_ignored(person_id_a);
        CREATE INDEX IF NOT EXISTS idx_duplicate_pair_ignored_b ON duplicate_pair_ignored(person_id_b);
        ",
    )
    .context("failed migration v6")?;

    Ok(())
}

fn apply_migration_v7(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS historical_events (
            event_key TEXT PRIMARY KEY,
            scope TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT,
            start_year INTEGER NOT NULL,
            end_year INTEGER NOT NULL,
            source_url TEXT,
            match_terms_json TEXT NOT NULL DEFAULT '[]',
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_historical_events_scope ON historical_events(scope);
        CREATE INDEX IF NOT EXISTS idx_historical_events_years ON historical_events(start_year, end_year);
        ",
    )
    .context("failed migration v7")?;

    Ok(())
}

fn apply_migration_v8(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS dna_raw_snps (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id TEXT NOT NULL,
            rsid TEXT NOT NULL,
            chromosome TEXT NOT NULL,
            position INTEGER NOT NULL,
            genotype TEXT NOT NULL,
            uploaded_at TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS dna_traits (
            rsid TEXT NOT NULL,
            category TEXT NOT NULL,
            trait_name TEXT NOT NULL,
            allele TEXT NOT NULL,
            effect TEXT NOT NULL,
            confidence TEXT,
            source_url TEXT,
            PRIMARY KEY (rsid, category, trait_name, allele)
        );

        CREATE TABLE IF NOT EXISTS dna_ethnicity (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id TEXT NOT NULL,
            region TEXT NOT NULL,
            percentage REAL NOT NULL,
            reference_panel TEXT,
            generation_estimate TEXT,
            side TEXT,
            color_hint TEXT,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS dna_haplogroups (
            person_id TEXT PRIMARY KEY,
            y_haplogroup TEXT,
            mt_haplogroup TEXT,
            y_timeline_json TEXT NOT NULL DEFAULT '[]',
            mt_timeline_json TEXT NOT NULL DEFAULT '[]',
            notes_json TEXT NOT NULL DEFAULT '{}',
            updated_at TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS dna_matches (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id TEXT NOT NULL,
            match_name TEXT NOT NULL,
            total_cm REAL,
            segments_count INTEGER,
            predicted_relationship TEXT,
            side TEXT,
            notes_json TEXT NOT NULL DEFAULT '{}',
            updated_at TEXT NOT NULL,
            UNIQUE(person_id, match_name),
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_dna_raw_snps_person_id ON dna_raw_snps(person_id);
        CREATE INDEX IF NOT EXISTS idx_dna_raw_snps_rsid ON dna_raw_snps(rsid);
        CREATE INDEX IF NOT EXISTS idx_dna_ethnicity_person_id ON dna_ethnicity(person_id);
        CREATE INDEX IF NOT EXISTS idx_dna_matches_person_id ON dna_matches(person_id);
        ",
    )
    .context("failed migration v8: create dna tables/indexes")?;

    if !table_has_column(tx, "dna_segments", "match_name")? {
        tx.execute("ALTER TABLE dna_segments ADD COLUMN match_name TEXT", [])
            .context("failed migration v8: add dna_segments.match_name")?;
    }
    if !table_has_column(tx, "dna_segments", "branch_side")? {
        tx.execute("ALTER TABLE dna_segments ADD COLUMN branch_side TEXT", [])
            .context("failed migration v8: add dna_segments.branch_side")?;
    }
    if !table_has_column(tx, "dna_segments", "branch_label")? {
        tx.execute("ALTER TABLE dna_segments ADD COLUMN branch_label TEXT", [])
            .context("failed migration v8: add dna_segments.branch_label")?;
    }
    if !table_has_column(tx, "dna_segments", "ancestor_person_id")? {
        tx.execute(
            "ALTER TABLE dna_segments ADD COLUMN ancestor_person_id TEXT",
            [],
        )
        .context("failed migration v8: add dna_segments.ancestor_person_id")?;
    }
    if !table_has_column(tx, "dna_segments", "segment_kind")? {
        tx.execute(
            "ALTER TABLE dna_segments ADD COLUMN segment_kind TEXT NOT NULL DEFAULT 'painter'",
            [],
        )
        .context("failed migration v8: add dna_segments.segment_kind")?;
    }

    tx.execute(
        "CREATE INDEX IF NOT EXISTS idx_dna_segments_match_name ON dna_segments(person_id, match_name)",
        [],
    )
    .context("failed migration v8: create idx_dna_segments_match_name")?;

    Ok(())
}

fn apply_migration_v10(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        -- Structured names by person (supports multiple names per person)
        CREATE TABLE IF NOT EXISTS person_names (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id   TEXT NOT NULL REFERENCES persons(person_id) ON DELETE CASCADE,
            name_type   TEXT NOT NULL DEFAULT 'birth',
            preferred   INTEGER NOT NULL DEFAULT 0,
            full_text   TEXT NOT NULL DEFAULT '',
            given_name  TEXT,
            surname     TEXT,
            prefix      TEXT,
            suffix      TEXT,
            language    TEXT,
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_person_names_person_id
            ON person_names(person_id);
        CREATE INDEX IF NOT EXISTS idx_person_names_preferred
            ON person_names(person_id, preferred);

        -- Structured vital facts (does not replace person_facts; coexists with it)
        CREATE TABLE IF NOT EXISTS person_facts_v2 (
            id               INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id        TEXT NOT NULL REFERENCES persons(person_id) ON DELETE CASCADE,
            fact_type        TEXT NOT NULL,
            date_original    TEXT,
            date_normalized  TEXT,
            date_qualifier   TEXT,
            place_original   TEXT,
            place_normalized TEXT,
            value            TEXT,
            is_primary       INTEGER NOT NULL DEFAULT 0,
            sort_order       INTEGER NOT NULL DEFAULT 0,
            created_at       TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at       TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_person_facts_v2_person
            ON person_facts_v2(person_id);
        CREATE INDEX IF NOT EXISTS idx_person_facts_v2_type
            ON person_facts_v2(person_id, fact_type);

        -- Relationship facts (marriage, divorce, ...)
        CREATE TABLE IF NOT EXISTS relationship_facts (
            id               INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id        TEXT NOT NULL,
            relation_type    TEXT NOT NULL,
            related_person_id TEXT NOT NULL,
            fact_type        TEXT NOT NULL,
            date_original    TEXT,
            date_normalized  TEXT,
            date_qualifier   TEXT,
            place_original   TEXT,
            place_normalized TEXT,
            FOREIGN KEY (person_id, relation_type, related_person_id)
                REFERENCES relationships(person_id, relation_type, related_person_id)
                ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_relationship_facts_rel
            ON relationship_facts(person_id, relation_type, related_person_id);

        -- Internal person mapping -> ID in external system (FamilySearch, GEDCOM...)
        CREATE TABLE IF NOT EXISTS person_external_ids (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id     TEXT NOT NULL REFERENCES persons(person_id) ON DELETE CASCADE,
            source_system TEXT NOT NULL,
            external_id   TEXT NOT NULL,
            synced_at     TEXT,
            UNIQUE(person_id, source_system)
        );
        CREATE INDEX IF NOT EXISTS idx_person_external_ids_person
            ON person_external_ids(person_id);
        ",
    )
    .context("failed migration v10: create person_names, person_facts_v2, relationship_facts, person_external_ids")?;

    Ok(())
}

fn apply_migration_v9(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS person_aliases (
            alias_person_id TEXT PRIMARY KEY,
            canonical_person_id TEXT NOT NULL,
            reason TEXT,
            created_at TEXT NOT NULL,
            FOREIGN KEY (canonical_person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_person_aliases_canonical ON person_aliases(canonical_person_id);
        ",
    )
    .context("failed migration v9")?;

    Ok(())
}
