use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct SyncRunRow {
    pub id: i64,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub status: Option<String>,
    pub jobs_done: Option<i64>,
    pub jobs_failed: Option<i64>,
    pub persons_count: Option<i64>,
    pub relationships_count: Option<i64>,
    pub notes_count: Option<i64>,
    pub sources_count: Option<i64>,
    pub memories_count: Option<i64>,
    pub media_count: Option<i64>,
    pub last_error: Option<String>,
    pub root_person_id: Option<String>,
    pub generations: Option<i64>,
}

pub fn list_runs(conn: &Connection, limit: u32) -> Result<Vec<SyncRunRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT id, started_at, finished_at, status, jobs_done, jobs_failed,
                   persons_count, relationships_count, notes_count, sources_count,
                   memories_count, media_count, last_error, root_person_id, generations
            FROM sync_runs ORDER BY id DESC LIMIT ?1
            ",
        )
        .context("prepare list_runs")?;

    let rows = stmt
        .query_map(params![limit], |row| {
            Ok(SyncRunRow {
                id: row.get(0)?,
                started_at: row.get(1)?,
                finished_at: row.get(2)?,
                status: row.get(3)?,
                jobs_done: row.get(4)?,
                jobs_failed: row.get(5)?,
                persons_count: row.get(6)?,
                relationships_count: row.get(7)?,
                notes_count: row.get(8)?,
                sources_count: row.get(9)?,
                memories_count: row.get(10)?,
                media_count: row.get(11)?,
                last_error: row.get(12)?,
                root_person_id: row.get(13)?,
                generations: row.get(14)?,
            })
        })
        .context("query list_runs")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_runs")
}

pub fn get_stub_count(conn: &Connection) -> Result<i64> {
    conn.query_row(
        "
        SELECT COUNT(*) FROM persons p
        LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
        WHERE pss.last_fetched_at IS NULL
        ",
        [],
        |row| row.get(0),
    )
    .context("query get_stub_count")
}

pub fn list_stub_person_ids(conn: &Connection, limit: usize) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT p.person_id
            FROM persons p
            LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
            WHERE pss.last_fetched_at IS NULL
            ORDER BY p.name COLLATE NOCASE, p.person_id
            LIMIT ?1
            ",
        )
        .context("prepare list_stub_person_ids")?;

    #[allow(clippy::cast_possible_wrap)]
    let rows = stmt
        .query_map(params![limit as i64], |row| row.get::<_, String>(0))
        .context("query list_stub_person_ids")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_stub_person_ids")
}
