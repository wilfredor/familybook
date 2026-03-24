use anyhow::{Context, Result};
use rusqlite::params;
use tempfile::tempdir;

use familybook::db;
use familybook::db::status::get_status;
use familybook::db::sync::insert_sync_run;

fn setup_db() -> Result<(tempfile::TempDir, std::path::PathBuf, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, db_path, conn))
}

#[test]
fn get_status_returns_expected_top_level_sections() -> Result<()> {
    let (_temp, db_path, conn) = setup_db()?;
    let payload = get_status(&conn, db_path.to_string_lossy().as_ref())?;

    assert_eq!(payload.db_path, db_path.to_string_lossy());
    assert!(payload.counts.contains_key("persons"));
    assert!(payload.counts.contains_key("sync_runs"));
    assert!(payload.metadata.contains_key("sync_max_retries"));
    Ok(())
}

#[test]
fn get_status_builds_active_run_queue_summary() -> Result<()> {
    let (_temp, db_path, conn) = setup_db()?;
    let run_id = insert_sync_run(&conn, "2026-01-01T00:00:00Z", "running")?;

    conn.execute(
        "INSERT INTO sync_queue(
            run_id, job_type, person_id, person_key, remote_key, status, priority, available_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run_id,
            "person",
            "P-PENDING",
            "P-PENDING",
            "",
            "pending",
            10,
            "2026-01-01T00:00:00Z"
        ],
    )
    .context("insert pending queue row")?;
    conn.execute(
        "INSERT INTO sync_queue(
            run_id, job_type, person_id, person_key, remote_key, status, priority, available_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run_id,
            "note",
            "P-DONE",
            "P-DONE",
            "note-1",
            "done",
            20,
            "2026-01-01T00:00:00Z"
        ],
    )
    .context("insert done queue row")?;

    let payload = get_status(&conn, db_path.to_string_lossy().as_ref())?;
    let active_run = payload.active_run.context("active_run should exist")?;
    let active_obj = active_run
        .as_object()
        .context("active_run should be a JSON object")?;
    let queue = active_obj
        .get("queue")
        .and_then(serde_json::Value::as_object)
        .context("active_run.queue should be an object")?;

    assert_eq!(
        active_obj.get("id").and_then(serde_json::Value::as_i64),
        Some(run_id)
    );
    assert_eq!(
        queue.get("pending").and_then(serde_json::Value::as_i64),
        Some(1)
    );
    assert_eq!(
        queue.get("done").and_then(serde_json::Value::as_i64),
        Some(1)
    );
    Ok(())
}
