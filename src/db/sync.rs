use std::collections::HashSet;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SyncRun {
    pub id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: String,
    pub count: i64,
}

pub fn list_sync_queue(conn: &Connection, limit: usize) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT DISTINCT person_id
            FROM sync_queue
            WHERE status = 'pending'
              AND person_id IS NOT NULL
              AND person_id != ''
            ORDER BY priority ASC, id ASC
            LIMIT ?1
            ",
        )
        .context("prepare list_sync_queue")?;

    #[allow(clippy::cast_possible_wrap)]
    let rows = stmt
        .query_map(params![limit as i64], |row| row.get::<_, String>(0))
        .context("query list_sync_queue")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_sync_queue")
}

pub fn count_sync_queue(conn: &Connection) -> Result<usize> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT person_id)
             FROM sync_queue
             WHERE status = 'pending'
               AND person_id IS NOT NULL
               AND person_id != ''",
            [],
            |row| row.get(0),
        )
        .context("count_sync_queue")?;
    #[allow(clippy::cast_sign_loss)]
    Ok(count as usize)
}

pub fn mark_sync_done(conn: &Connection, person_id: &str) -> Result<()> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "
        UPDATE sync_queue
        SET status = 'done',
            completed_at = ?1,
            last_error = NULL
        WHERE person_id = ?2
          AND status IN ('pending', 'in_progress')
        ",
        params![now, person_id],
    )
    .with_context(|| format!("mark sync_queue done for person_id={person_id}"))?;

    Ok(())
}

/// Reset failed and stale in-progress queue entries back to 'pending' so they are retried.
/// Called at the start of each sync run so that transient failures (network errors,
/// malformed API responses, etc.) are automatically retried on the next sync.
///
/// Entries left as 'in_progress' from a previous interrupted run are also reset,
/// since the atomic transaction guarantee means a partial in_progress entry indicates
/// an unexpected process termination rather than an ongoing sync.
pub fn reset_failed_queue_entries(conn: &Connection) -> Result<usize> {
    let now = crate::db::events::utc_now();
    let changed = conn
        .execute(
            "
            UPDATE sync_queue
            SET status = 'pending',
                claimed_at = NULL,
                completed_at = NULL,
                last_error = NULL,
                available_at = ?1
            WHERE status IN ('failed', 'in_progress')
            ",
            params![now],
        )
        .context("reset failed/stale sync_queue entries")?;
    Ok(changed)
}

pub fn insert_sync_run(conn: &Connection, started_at: &str, status: &str) -> Result<i64> {
    conn.execute(
        "
        INSERT INTO sync_runs(started_at, status, root_person_id, generations, base_url)
        VALUES(?1, ?2, '', 0, 'https://api.familysearch.org')
        ",
        params![started_at, status],
    )
    .context("insert sync_run")?;

    Ok(conn.last_insert_rowid())
}

pub fn update_sync_run(
    conn: &Connection,
    id: i64,
    finished_at: &str,
    status: &str,
    count: i64,
) -> Result<()> {
    conn.execute(
        "
        UPDATE sync_runs
        SET finished_at = ?1,
            status = ?2,
            jobs_done = ?3
        WHERE id = ?4
        ",
        params![finished_at, status, count, id],
    )
    .with_context(|| format!("update sync_run id={id}"))?;

    Ok(())
}

pub fn list_sync_runs(conn: &Connection, limit: usize) -> Result<Vec<SyncRun>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT id, started_at, finished_at, status, jobs_done
            FROM sync_runs
            ORDER BY id DESC
            LIMIT ?1
            ",
        )
        .context("prepare list_sync_runs")?;

    #[allow(clippy::cast_possible_wrap)]
    let rows = stmt
        .query_map(params![limit as i64], |row| {
            Ok(SyncRun {
                id: row.get(0)?,
                started_at: row.get(1)?,
                finished_at: row.get(2)?,
                status: row.get(3)?,
                count: row.get(4)?,
            })
        })
        .context("query list_sync_runs")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_sync_runs")
}

pub fn enqueue_persons_for_sync(
    conn: &Connection,
    person_ids: &[String],
    priority: i64,
) -> Result<usize> {
    let now = crate::db::events::utc_now();
    let mut seed_run_id: Option<i64> = None;
    let mut inserted = 0usize;
    let mut seen = HashSet::<String>::new();

    let mut pending_stmt = conn
        .prepare(
            "
            SELECT 1
            FROM sync_queue
            WHERE person_id = ?1
              AND status IN ('pending', 'in_progress')
            LIMIT 1
            ",
        )
        .context("prepare check pending sync_queue")?;

    for person_id in person_ids {
        let normalized_id = person_id.trim().to_uppercase();
        if normalized_id.is_empty() || !seen.insert(normalized_id.clone()) {
            continue;
        }

        let already_pending = pending_stmt
            .exists(params![normalized_id.as_str()])
            .with_context(|| format!("check pending queue person_id={normalized_id}"))?;
        if already_pending {
            // Bump priority if the new request is more urgent (lower number = higher priority).
            conn.execute(
                "
                UPDATE sync_queue
                SET priority = ?1
                WHERE person_id = ?2
                  AND status IN ('pending', 'in_progress')
                  AND priority > ?1
                ",
                params![priority, normalized_id.as_str()],
            )
            .with_context(|| format!("bump priority for person_id={normalized_id}"))?;
            continue;
        }

        let run_id = if let Some(run_id) = seed_run_id {
            run_id
        } else {
            let run_id =
                insert_sync_run(conn, &now, "queued").context("insert queued sync seed run")?;
            seed_run_id = Some(run_id);
            run_id
        };

        conn.execute(
            "
            INSERT INTO sync_queue(
                run_id, job_type, person_id, remote_url, person_key, remote_key,
                payload_json, status, priority, attempts, available_at,
                claimed_at, completed_at, last_error
            )
            VALUES(
                ?1, 'fetch_person', ?2, NULL, ?2, '',
                NULL, 'pending', ?3, 0, ?4,
                NULL, NULL, NULL
            )
            ",
            params![run_id, normalized_id.as_str(), priority, now.as_str()],
        )
        .with_context(|| format!("insert pending sync row person_id={normalized_id}"))?;

        inserted = inserted.saturating_add(1);
    }

    Ok(inserted)
}
