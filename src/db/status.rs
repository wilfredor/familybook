use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

// ── Extended stats (Fase 15) ──────────────────────────────────────────────────

/// Aggregate stats computed from the DB for the Info panel advanced sections.
#[derive(Debug, Clone, Default)]
pub struct ExtendedDbStats {
    /// (place_label, person_count) — top 10, sorted by count desc.
    pub place_distribution: Vec<(String, usize)>,
    /// (decade_start, count) — e.g. (30, 5) = 5 people died in their 30s.
    pub lifespan_histogram: Vec<(i32, usize)>,
    /// Average age at death (None if insufficient data).
    pub lifespan_avg: Option<f64>,
    /// Median age at death (None if insufficient data).
    pub lifespan_median: Option<f64>,
    /// (surname, count) — top 15, sorted by count desc.
    pub surname_counts: Vec<(String, usize)>,
}

/// Top-10 places (birth_place + death_place combined) by frequency.
pub fn get_place_distribution(conn: &Connection) -> Result<Vec<(String, usize)>> {
    let mut stmt = conn
        .prepare(
            "SELECT place, COUNT(*) AS cnt
             FROM (
                 SELECT birth_place AS place FROM persons WHERE birth_place IS NOT NULL AND TRIM(birth_place) != ''
                 UNION ALL
                 SELECT death_place AS place FROM persons WHERE death_place IS NOT NULL AND TRIM(death_place) != ''
             )
             GROUP BY place
             ORDER BY cnt DESC
             LIMIT 10",
        )
        .context("prepare get_place_distribution")?;

    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
        })
        .context("query get_place_distribution")?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_place_distribution")
}

/// Lifespan histogram in 10-year buckets plus average and median.
/// Only includes persons with parseable birth AND death year.
pub fn get_lifespan_histogram(
    conn: &Connection,
) -> Result<(Vec<(i32, usize)>, Option<f64>, Option<f64>)> {
    let mut stmt = conn
        .prepare(
            "SELECT birth_date, death_date FROM persons
             WHERE birth_date IS NOT NULL AND death_date IS NOT NULL",
        )
        .context("prepare lifespan query")?;

    let pairs: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .context("query lifespan")?
        .filter_map(|r| r.ok())
        .collect();

    fn extract_year(s: &str) -> Option<i32> {
        let bytes = s.as_bytes();
        for i in 0..bytes.len().saturating_sub(3) {
            if bytes[i].is_ascii_digit() {
                if let Ok(y) = s[i..i + 4].parse::<i32>() {
                    if (1200..=2100).contains(&y) {
                        return Some(y);
                    }
                }
            }
        }
        None
    }

    let mut ages: Vec<i32> = pairs
        .iter()
        .filter_map(|(b, d)| {
            let by = extract_year(b)?;
            let dy = extract_year(d)?;
            let age = dy - by;
            if (0..=120).contains(&age) {
                Some(age)
            } else {
                None
            }
        })
        .collect();

    if ages.is_empty() {
        return Ok((Vec::new(), None, None));
    }

    ages.sort_unstable();

    let avg = ages.iter().map(|&a| a as f64).sum::<f64>() / ages.len() as f64;
    let median = {
        let mid = ages.len() / 2;
        if ages.len() % 2 == 0 {
            (ages[mid - 1] + ages[mid]) as f64 / 2.0
        } else {
            ages[mid] as f64
        }
    };

    let mut buckets: std::collections::BTreeMap<i32, usize> = Default::default();
    for &age in &ages {
        *buckets.entry(age / 10 * 10).or_insert(0) += 1;
    }

    Ok((buckets.into_iter().collect(), Some(avg), Some(median)))
}

/// Top-15 surnames by frequency.
pub fn get_surname_counts(conn: &Connection) -> Result<Vec<(String, usize)>> {
    let mut stmt = conn
        .prepare(
            "SELECT pn.surname, COUNT(DISTINCT pn.person_id) AS cnt
             FROM person_names pn
             WHERE pn.preferred = 1
               AND pn.surname IS NOT NULL
               AND TRIM(pn.surname) != ''
             GROUP BY pn.surname
             ORDER BY cnt DESC
             LIMIT 15",
        )
        .context("prepare get_surname_counts")?;

    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
        })
        .context("query get_surname_counts")?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_surname_counts")
}

/// Fetch all three extended stat datasets in a single call.
pub fn get_extended_stats(conn: &Connection) -> Result<ExtendedDbStats> {
    let place_distribution = get_place_distribution(conn)?;
    let (lifespan_histogram, lifespan_avg, lifespan_median) = get_lifespan_histogram(conn)?;
    let surname_counts = get_surname_counts(conn)?;
    Ok(ExtendedDbStats {
        place_distribution,
        lifespan_histogram,
        lifespan_avg,
        lifespan_median,
        surname_counts,
    })
}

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
    let active_run = load_active_run_with_queue(conn)?;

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

fn load_active_run_with_queue(conn: &Connection) -> Result<Option<Value>> {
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

    let Some((mut run_val, Some(run_id))) = result else {
        return Ok(None);
    };

    let mut run_queue: HashMap<String, i64> = [
        ("pending", 0i64),
        ("in_progress", 0),
        ("done", 0),
        ("failed", 0),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), *v))
    .collect();

    let mut queue_stmt = conn
        .prepare(
            "SELECT status, COUNT(*) AS qty
             FROM sync_queue WHERE run_id=?1
             GROUP BY status ORDER BY status",
        )
        .context("prepare run_queue")?;
    let rows = queue_stmt
        .query_map([run_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .context("query run_queue")?;
    for row in rows {
        let (status, qty) = row.context("run_queue row")?;
        run_queue.insert(status, qty);
    }

    let total_jobs: i64 = run_queue.values().sum();
    let completed_jobs =
        run_queue.get("done").copied().unwrap_or(0) + run_queue.get("failed").copied().unwrap_or(0);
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
    Ok(Some(run_val))
}
