use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchCase {
    pub id: i64,
    pub person_id: String,
    pub title: String,
    pub objective: String,
    /// "active" | "paused" | "closed"
    pub status: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

pub fn create_case(
    conn: &Connection,
    person_id: &str,
    title: &str,
    objective: &str,
) -> Result<i64> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "INSERT INTO research_cases(person_id, title, objective, status, notes, created_at, updated_at)
         VALUES(?1, ?2, ?3, 'active', '', ?4, ?4)",
        params![person_id, title, objective, now],
    )
    .context("create_case insert")?;
    Ok(conn.last_insert_rowid())
}

pub fn list_cases_for_person(conn: &Connection, person_id: &str) -> Result<Vec<ResearchCase>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, person_id, title, objective, status, notes, created_at, updated_at
             FROM research_cases
             WHERE person_id = ?1
             ORDER BY
               CASE status WHEN 'active' THEN 0 WHEN 'paused' THEN 1 ELSE 2 END,
               created_at DESC",
        )
        .context("prepare list_cases_for_person")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(ResearchCase {
                id: row.get(0)?,
                person_id: row.get(1)?,
                title: row.get(2)?,
                objective: row.get(3)?,
                status: row.get(4)?,
                notes: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })
        .context("query list_cases_for_person")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_cases_for_person")
}

pub fn get_active_case_for_person(
    conn: &Connection,
    person_id: &str,
) -> Result<Option<ResearchCase>> {
    conn.query_row(
        "SELECT id, person_id, title, objective, status, notes, created_at, updated_at
         FROM research_cases
         WHERE person_id = ?1 AND status = 'active'
         ORDER BY created_at DESC
         LIMIT 1",
        params![person_id],
        |row| {
            Ok(ResearchCase {
                id: row.get(0)?,
                person_id: row.get(1)?,
                title: row.get(2)?,
                objective: row.get(3)?,
                status: row.get(4)?,
                notes: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        },
    )
    .optional()
    .context("get_active_case_for_person")
}

pub fn set_case_status(conn: &Connection, case_id: i64, status: &str) -> Result<()> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "UPDATE research_cases SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status, now, case_id],
    )
    .context("set_case_status")?;
    Ok(())
}

pub fn update_case_notes(conn: &Connection, case_id: i64, notes: &str) -> Result<()> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "UPDATE research_cases SET notes = ?1, updated_at = ?2 WHERE id = ?3",
        params![notes, now, case_id],
    )
    .context("update_case_notes")?;
    Ok(())
}

pub fn add_match_to_case(
    conn: &Connection,
    case_id: i64,
    match_name: &str,
    relevance_note: &str,
) -> Result<()> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "INSERT INTO case_matches(case_id, match_name, relevance_note, added_at)
         VALUES(?1, ?2, ?3, ?4)
         ON CONFLICT(case_id, match_name) DO UPDATE SET relevance_note = excluded.relevance_note",
        params![case_id, match_name, relevance_note, now],
    )
    .context("add_match_to_case")?;
    Ok(())
}

pub fn remove_match_from_case(conn: &Connection, case_id: i64, match_name: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM case_matches WHERE case_id = ?1 AND match_name = ?2",
        params![case_id, match_name],
    )
    .context("remove_match_from_case")?;
    Ok(())
}

pub fn list_case_matches(
    conn: &Connection,
    case_id: i64,
) -> Result<Vec<(String, String)>> {
    let mut stmt = conn
        .prepare(
            "SELECT match_name, relevance_note
             FROM case_matches
             WHERE case_id = ?1
             ORDER BY added_at",
        )
        .context("prepare list_case_matches")?;

    let rows = stmt
        .query_map(params![case_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query list_case_matches")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_case_matches")
}

trait OptionalExt {
    type Output;
    fn optional(self) -> Result<Option<Self::Output>, rusqlite::Error>;
}

impl<T> OptionalExt for rusqlite::Result<T> {
    type Output = T;
    fn optional(self) -> Result<Option<T>, rusqlite::Error> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }
}
