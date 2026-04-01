use anyhow::{Context, Result};
use rusqlite::Connection;

/// Read a single string value from the metadata table.
/// Returns `Ok(None)` if the key does not exist.
pub fn get(conn: &Connection, key: &str) -> Result<Option<String>> {
    let mut stmt = conn
        .prepare("SELECT value FROM metadata WHERE key = ?1 LIMIT 1")
        .context("prepare metadata SELECT")?;
    let mut rows = stmt
        .query([key])
        .context("query metadata SELECT")?;
    if let Some(row) = rows.next().context("advance metadata SELECT rows")? {
        let value: String = row.get(0).context("read metadata value column")?;
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

/// Write a string value to the metadata table (upsert).
pub fn set(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO metadata(key, value) VALUES(?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )
    .with_context(|| format!("upsert metadata key '{key}'"))?;
    Ok(())
}
