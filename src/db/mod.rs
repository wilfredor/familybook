pub mod book;
pub mod connection;
pub mod dedupe;
pub mod metadata;
pub mod dna;
pub mod dna_segments;
pub mod dna_snp_annotations;
pub mod dna_traits_crud;
pub mod events;
pub mod export;
mod export_builder;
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

mod migrations;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};

pub fn open_connection(db_path: &Path) -> Result<Connection> {
    let db_dir = db_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(db_dir)
        .with_context(|| format!("failed to create db directory {}", db_dir.display()))?;

    let conn = Connection::open(db_path)
        .with_context(|| format!("failed to open sqlite database {}", db_path.display()))?;
    migrations::configure_connection(&conn).context("configure sqlite connection")?;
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
    migrations::configure_connection(conn)?;
    migrations::run_migrations(conn)
}
