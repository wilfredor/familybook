use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::runs::{get_stub_count, list_runs, list_stub_person_ids};

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn insert_person(conn: &rusqlite::Connection, person_id: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?1, NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id],
    )?;
    Ok(())
}

#[test]
fn list_runs_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let runs = list_runs(&conn, 12)?;
    assert!(runs.is_empty());
    Ok(())
}

#[test]
fn list_runs_returns_rows_desc() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    conn.execute_batch(
        "
        INSERT INTO sync_runs(started_at, finished_at, status, jobs_done, jobs_failed,
            persons_count, relationships_count, notes_count, sources_count,
            memories_count, media_count, last_error, root_person_id, generations, base_url)
        VALUES('2024-01-01T00:00:00', '2024-01-01T01:00:00', 'ok', 10, 0,
               5, 3, 2, 1, 0, 4, NULL, 'P-001', 3, 'https://api.fs.org');
        INSERT INTO sync_runs(started_at, finished_at, status, jobs_done, jobs_failed,
            persons_count, relationships_count, notes_count, sources_count,
            memories_count, media_count, last_error, root_person_id, generations, base_url)
        VALUES('2024-01-02T00:00:00', '2024-01-02T01:00:00', 'ok', 20, 1,
               10, 6, 4, 2, 1, 8, 'some error', 'P-001', 3, 'https://api.fs.org');
        ",
    )?;

    let runs = list_runs(&conn, 12)?;
    assert_eq!(runs.len(), 2);
    // DESC order: newest first
    assert_eq!(runs[0].jobs_done, Some(20));
    assert_eq!(runs[1].jobs_done, Some(10));
    assert_eq!(runs[0].last_error.as_deref(), Some("some error"));
    Ok(())
}

#[test]
fn list_runs_respects_limit() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    for i in 0..5u32 {
        conn.execute(
            "INSERT INTO sync_runs(started_at, status, jobs_done, jobs_failed,
                persons_count, relationships_count, notes_count, sources_count,
                memories_count, media_count, root_person_id, generations, base_url)
             VALUES(?1, 'ok', ?2, 0, 0, 0, 0, 0, 0, 0, 'P-001', 3, 'https://api.fs.org')",
            rusqlite::params![format!("2024-01-0{i}T00:00:00"), i as i64],
        )?;
    }

    let runs = list_runs(&conn, 3)?;
    assert_eq!(runs.len(), 3);
    Ok(())
}

#[test]
fn stub_count_all_stubs() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    insert_person(&conn, "P-002")?;
    insert_person(&conn, "P-003")?;

    let count = get_stub_count(&conn)?;
    assert_eq!(count, 3);
    Ok(())
}

#[test]
fn stub_count_excludes_synced() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    insert_person(&conn, "P-002")?;
    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at)
         VALUES ('P-001', '2024-06-01T12:00:00')",
        [],
    )?;

    let count = get_stub_count(&conn)?;
    assert_eq!(count, 1, "only P-002 is still a stub");
    Ok(())
}

#[test]
fn stub_count_empty_db() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let count = get_stub_count(&conn)?;
    assert_eq!(count, 0);
    Ok(())
}

#[test]
fn list_stub_person_ids_returns_unsynced_people() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-003")?;
    insert_person(&conn, "P-001")?;
    insert_person(&conn, "P-002")?;
    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at)
         VALUES ('P-002', '2024-06-01T12:00:00')",
        [],
    )?;

    let ids = list_stub_person_ids(&conn, 10)?;
    assert_eq!(ids, vec!["P-001".to_string(), "P-003".to_string()]);
    Ok(())
}
