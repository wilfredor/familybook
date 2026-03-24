use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

/// Mirrors the payload returned by Python's `familybook_mirror.get_status`.
/// Note: `sync_process` and `oauth` fields (Python-only runtime state) are omitted.
#[derive(Debug, Serialize)]
pub struct StatusPayload {
    pub db_path: String,
    pub counts: HashMap<String, i64>,
    pub latest_run: Option<Value>,
    pub active_run: Option<Value>,
    pub queue_by_status: Vec<Value>,
    pub metadata: HashMap<String, String>,
}

const SYNC_RUN_COLUMNS: &str = "id, started_at, finished_at, status, jobs_done, jobs_failed,
     persons_count, relationships_count, notes_count, sources_count,
     memories_count, media_count, last_error, root_person_id, generations";

fn run_row_to_value(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(serde_json::json!({
        "id":                    row.get::<_, Option<i64>>(0)?,
        "started_at":            row.get::<_, Option<String>>(1)?,
        "finished_at":           row.get::<_, Option<String>>(2)?,
        "status":                row.get::<_, Option<String>>(3)?,
        "jobs_done":             row.get::<_, Option<i64>>(4)?,
        "jobs_failed":           row.get::<_, Option<i64>>(5)?,
        "persons_count":         row.get::<_, Option<i64>>(6)?,
        "relationships_count":   row.get::<_, Option<i64>>(7)?,
        "notes_count":           row.get::<_, Option<i64>>(8)?,
        "sources_count":         row.get::<_, Option<i64>>(9)?,
        "memories_count":        row.get::<_, Option<i64>>(10)?,
        "media_count":           row.get::<_, Option<i64>>(11)?,
        "last_error":            row.get::<_, Option<String>>(12)?,
        "root_person_id":        row.get::<_, Option<String>>(13)?,
        "generations":           row.get::<_, Option<i64>>(14)?,
    }))
}

/// Build the status payload from an open connection.
/// Mirrors `familybook_mirror.get_status`.
#[allow(clippy::too_many_lines)]
pub fn get_status(conn: &Connection, db_path: &str) -> Result<StatusPayload> {
    // --- row counts per table ---
    let mut counts = HashMap::new();
    for table in [
        "persons",
        "relationships",
        "person_notes",
        "person_sources",
        "person_memories",
        "media_items",
        "sync_runs",
        "sync_queue",
    ] {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .with_context(|| format!("count table {table}"))?;
        counts.insert(table.to_string(), n);
    }

    // --- latest sync run ---
    let latest_run = conn
        .query_row(
            &format!("SELECT {SYNC_RUN_COLUMNS} FROM sync_runs ORDER BY id DESC LIMIT 1"),
            [],
            run_row_to_value,
        )
        .optional()
        .context("query latest_run")?;

    // --- active sync run (with queue breakdown) ---
    let active_run = {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {SYNC_RUN_COLUMNS}
                 FROM sync_runs WHERE status='running'
                 ORDER BY id DESC LIMIT 1"
            ))
            .context("prepare active_run")?;

        let result = stmt
            .query_row([], |row| {
                let run_id: Option<i64> = row.get(0)?;
                let val = run_row_to_value(row)?;
                Ok((val, run_id))
            })
            .optional()
            .context("query active_run")?;

        if let Some((mut run_val, Some(run_id))) = result {
            let mut run_queue: HashMap<String, i64> = [
                ("pending", 0i64),
                ("in_progress", 0),
                ("done", 0),
                ("failed", 0),
            ]
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect();

            {
                let mut stmt = conn
                    .prepare(
                        "SELECT status, COUNT(*) AS qty
                         FROM sync_queue WHERE run_id=?1
                         GROUP BY status ORDER BY status",
                    )
                    .context("prepare run_queue")?;
                let rows = stmt
                    .query_map([run_id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                    })
                    .context("query run_queue")?;
                for row in rows {
                    let (status, qty) = row.context("run_queue row")?;
                    run_queue.insert(status, qty);
                }
            }

            let total_jobs: i64 = run_queue.values().sum();
            let completed_jobs = run_queue.get("done").copied().unwrap_or(0)
                + run_queue.get("failed").copied().unwrap_or(0);
            #[allow(clippy::cast_precision_loss)]
            let progress_percent = if total_jobs > 0 {
                (completed_jobs as f64 * 100.0 / total_jobs as f64 * 10.0).round() / 10.0
            } else {
                0.0
            };

            if let Value::Object(ref mut map) = run_val {
                map.insert(
                    "queue".into(),
                    serde_json::to_value(&run_queue).context("serialize run_queue")?,
                );
                map.insert("total_jobs".into(), total_jobs.into());
                map.insert("completed_jobs".into(), completed_jobs.into());
                map.insert("progress_percent".into(), progress_percent.into());
            }
            Some(run_val)
        } else {
            None
        }
    };

    // --- queue counts by status (all runs) ---
    let queue_by_status = {
        let mut stmt = conn
            .prepare(
                "SELECT status, COUNT(*) AS qty
                 FROM sync_queue GROUP BY status ORDER BY status",
            )
            .context("prepare queue_by_status")?;

        stmt.query_map([], |row| {
            let status: String = row.get(0)?;
            let qty: i64 = row.get(1)?;
            Ok(serde_json::json!({"status": status, "qty": qty}))
        })
        .context("query queue_by_status")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect queue_by_status")?
    };

    // --- relevant metadata keys ---
    let mut metadata = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT key, value FROM metadata
                 WHERE key IN (
                     'last_sync_at',
                     'sync_stale_person_hours',
                     'sync_stale_notes_hours',
                     'sync_stale_sources_hours',
                     'sync_stale_memories_hours',
                     'sync_stale_portraits_hours',
                     'sync_max_retries',
                     'sync_retry_delay_minutes'
                 )
                 ORDER BY key",
            )
            .context("prepare metadata")?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .context("query metadata")?;
        for row in rows {
            let (k, v) = row.context("metadata row")?;
            metadata.insert(k, v);
        }
    }

    Ok(StatusPayload {
        db_path: db_path.to_string(),
        counts,
        latest_run,
        active_run,
        queue_by_status,
        metadata,
    })
}
