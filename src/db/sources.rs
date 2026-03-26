//! Database operations for person-source links.
//!
//! Extracted from `use_cases::attach_source` to honour the **Single
//! Responsibility Principle**: SQL stays in the `db` layer, business rules
//! stay in `use_cases`.

use anyhow::{Context, Result};
use rusqlite::{Connection, params};

use super::events::utc_now;

/// Return `true` if the person already has the given source linked.
pub fn is_source_attached(conn: &Connection, person_id: &str, source_key: &str) -> Result<bool> {
    conn.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM person_sources
            WHERE person_id = ?1 AND source_key = ?2
         )",
        [person_id, source_key],
        |row| row.get(0),
    )
    .context("check existing person_source link")
}

/// Insert a bare person-source link (title/citation left NULL).
pub fn insert_source_link(conn: &Connection, person_id: &str, source_key: &str) -> Result<()> {
    let now = utc_now();
    conn.execute(
        "
        INSERT INTO person_sources (person_id, source_key, title, citation, raw_json, updated_at)
        VALUES (?1, ?2, NULL, NULL, '{}', ?3)
        ",
        params![person_id, source_key, now],
    )
    .context("insert person_source link")?;
    Ok(())
}
