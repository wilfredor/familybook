//! CRUD for the `case_events` table (Fase 14).
//!
//! Every significant action on a research case — status change, match linked,
//! hypothesis added/accepted/rejected, note added — appends a row here so the
//! user can see a chronological audit trail in the case detail panel.

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

/// One entry in the case timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseEvent {
    pub id: i64,
    pub case_id: i64,
    /// `"status_changed"` | `"match_linked"` | `"match_removed"` |
    /// `"hypothesis_added"` | `"hypothesis_accepted"` | `"hypothesis_rejected"` |
    /// `"conflict_resolved"` | `"note_added"`
    pub event_type: String,
    /// JSON blob with event-specific data (e.g. `{"to":"paused"}` or `{"text":"…"}`).
    pub payload: String,
    pub created_at: String,
}

/// Append a new event to the timeline of `case_id`.
pub fn append_case_event(
    conn: &Connection,
    case_id: i64,
    event_type: &str,
    payload: &str,
) -> Result<()> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "INSERT INTO case_events (case_id, event_type, payload, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![case_id, event_type, payload, now],
    )
    .context("append_case_event insert")?;
    Ok(())
}

/// Return all events for `case_id` in ascending chronological order.
pub fn get_case_events(conn: &Connection, case_id: i64) -> Result<Vec<CaseEvent>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, case_id, event_type, payload, created_at
             FROM case_events
             WHERE case_id = ?1
             ORDER BY created_at ASC, id ASC",
        )
        .context("prepare get_case_events")?;

    let rows = stmt
        .query_map(params![case_id], |row| {
            Ok(CaseEvent {
                id: row.get(0)?,
                case_id: row.get(1)?,
                event_type: row.get(2)?,
                payload: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .context("query get_case_events")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_case_events")
}
