use anyhow::{Context, Result};
use rusqlite::params;
use tempfile::tempdir;

use familybook::db;
use familybook::db::sync::{
    enqueue_persons_for_sync, insert_sync_run, list_sync_queue, list_sync_runs, mark_sync_done,
    update_sync_run,
};

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

#[test]
fn list_sync_queue_returns_pending_person_ids_ordered_by_priority() -> Result<()> {
    let (_temp, conn) = setup_db()?;
    let run_id = insert_sync_run(&conn, "2026-01-01T00:00:00Z", "running")?;

    conn.execute(
        "INSERT INTO sync_queue(
            run_id, job_type, person_id, person_key, remote_key, status, priority, available_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run_id,
            "person",
            "P-LOW",
            "P-LOW",
            "",
            "pending",
            50,
            "2026-01-01T00:00:00Z"
        ],
    )
    .context("insert queue row P-LOW")?;
    conn.execute(
        "INSERT INTO sync_queue(
            run_id, job_type, person_id, person_key, remote_key, status, priority, available_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run_id,
            "person",
            "P-HIGH",
            "P-HIGH",
            "",
            "pending",
            1,
            "2026-01-01T00:00:00Z"
        ],
    )
    .context("insert queue row P-HIGH")?;
    conn.execute(
        "INSERT INTO sync_queue(
            run_id, job_type, person_id, person_key, remote_key, status, priority, available_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run_id,
            "note",
            "P-DONE",
            "P-DONE",
            "",
            "done",
            0,
            "2026-01-01T00:00:00Z"
        ],
    )
    .context("insert queue row P-DONE")?;

    let ids = list_sync_queue(&conn, 2)?;
    assert_eq!(ids, vec!["P-HIGH".to_string(), "P-LOW".to_string()]);
    Ok(())
}

#[test]
fn mark_sync_done_updates_pending_and_in_progress_rows() -> Result<()> {
    let (_temp, conn) = setup_db()?;
    let run_id = insert_sync_run(&conn, "2026-01-01T00:00:00Z", "running")?;

    conn.execute(
        "INSERT INTO sync_queue(
            run_id, job_type, person_id, person_key, remote_key, status, priority, available_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run_id,
            "person",
            "P-001",
            "P-001",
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
            "P-001",
            "P-001",
            "note-1",
            "in_progress",
            20,
            "2026-01-01T00:00:00Z"
        ],
    )
    .context("insert in_progress queue row")?;

    mark_sync_done(&conn, "P-001")?;

    let done_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_queue WHERE person_id = ?1 AND status = 'done'",
        ["P-001"],
        |row| row.get(0),
    )?;
    assert_eq!(done_count, 2);
    Ok(())
}

#[test]
fn insert_update_and_list_sync_runs_roundtrip() -> Result<()> {
    let (_temp, conn) = setup_db()?;
    let run_id = insert_sync_run(&conn, "2026-01-01T00:00:00Z", "running")?;

    update_sync_run(&conn, run_id, "2026-01-01T00:10:00Z", "done", 42)?;

    let runs = list_sync_runs(&conn, 5)?;
    assert!(!runs.is_empty());
    assert_eq!(runs[0].id, run_id);
    assert_eq!(runs[0].status, "done");
    assert_eq!(runs[0].count, 42);
    Ok(())
}

#[test]
fn enqueue_persons_for_sync_creates_pending_rows_once() -> Result<()> {
    let (_temp, conn) = setup_db()?;

    let inserted = enqueue_persons_for_sync(
        &conn,
        &[
            "P-001".to_string(),
            "p-001".to_string(),
            "P-002".to_string(),
        ],
        40,
    )?;
    assert_eq!(inserted, 2, "expected unique pending rows for two people");

    let inserted_again =
        enqueue_persons_for_sync(&conn, &["P-001".to_string(), "P-002".to_string()], 40)?;
    assert_eq!(
        inserted_again, 0,
        "already pending rows should not duplicate"
    );

    let pending_ids = list_sync_queue(&conn, 10)?;
    assert_eq!(pending_ids, vec!["P-001".to_string(), "P-002".to_string()]);

    let run_count: i64 = conn.query_row("SELECT COUNT(*) FROM sync_runs", [], |row| row.get(0))?;
    assert_eq!(run_count, 1, "seed run should be created once");

    Ok(())
}
