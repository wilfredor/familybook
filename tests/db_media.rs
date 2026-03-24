use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::media::{
    list_person_media, list_person_memories, list_person_notes, list_person_sources,
};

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

// ---------------------------------------------------------------------------
// Media
// ---------------------------------------------------------------------------

#[test]
fn list_person_media_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    let items = list_person_media(&conn, "P-001")?;
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_person_media_returns_items() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, title, remote_url,
                                 local_path, mime_type, bytes_size, status, updated_at)
         VALUES ('mk-001', 'P-001', 'document', 'My Document', 'https://example.com/doc.pdf',
                 '/output/assets/docs/P-001.pdf', 'application/pdf', 12345, 'downloaded',
                 '2024-06-01T00:00:00')",
        [],
    )?;

    let items = list_person_media(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].media_key, "mk-001");
    assert_eq!(items[0].media_role.as_deref(), Some("document"));
    assert_eq!(items[0].mime_type.as_deref(), Some("application/pdf"));
    assert_eq!(items[0].bytes_size, Some(12345));
    Ok(())
}

#[test]
fn list_person_media_excludes_portraits() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, title, remote_url,
                                 local_path, mime_type, bytes_size, status, updated_at)
         VALUES ('mk-portrait', 'P-001', 'portrait', 'My Photo', 'https://example.com/photo.jpg',
                 '/output/assets/portraits/P-001.jpg', 'image/jpeg', 12345, 'downloaded',
                 '2024-06-01T00:00:00')",
        [],
    )?;

    // Portraits are shown in the dedicated portrait section, not in the media gallery.
    let items = list_person_media(&conn, "P-001")?;
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_person_media_does_not_return_other_persons_items() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    insert_person(&conn, "P-002")?;
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, status, updated_at)
         VALUES ('mk-002', 'P-002', 'portrait', 'downloaded', '2024-06-01T00:00:00')",
        [],
    )?;

    let items = list_person_media(&conn, "P-001")?;
    assert!(items.is_empty());
    Ok(())
}

// ---------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------

#[test]
fn list_person_sources_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    let items = list_person_sources(&conn, "P-001")?;
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_person_sources_derives_source_url_from_raw_json() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        r#"INSERT INTO person_sources(source_key, person_id, title, citation, raw_json, updated_at)
           VALUES ('sk-001', 'P-001', 'Some Source', 'Citation text',
                   '{"links":{"description":{"href":"https://example.com/source/123"}}}',
                   '2024-06-01T00:00:00')"#,
        [],
    )?;

    let items = list_person_sources(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].source_url.as_deref(),
        Some("https://example.com/source/123")
    );
    Ok(())
}

#[test]
fn list_person_sources_falls_back_to_about() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        r#"INSERT INTO person_sources(source_key, person_id, title, citation, raw_json, updated_at)
           VALUES ('sk-002', 'P-001', 'Source Without Links', NULL,
                   '{"about":"https://example.com/about"}',
                   '2024-06-01T00:00:00')"#,
        [],
    )?;

    let items = list_person_sources(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].source_url.as_deref(),
        Some("https://example.com/about")
    );
    Ok(())
}

#[test]
fn list_person_sources_null_when_no_url_in_raw_json() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        r#"INSERT INTO person_sources(source_key, person_id, title, citation, raw_json, updated_at)
           VALUES ('sk-003', 'P-001', 'Source No URL', NULL, '{}', '2024-06-01T00:00:00')"#,
        [],
    )?;

    let items = list_person_sources(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert!(items[0].source_url.is_none());
    Ok(())
}

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

#[test]
fn list_person_notes_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    let items = list_person_notes(&conn, "P-001")?;
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_person_notes_returns_items() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        "INSERT INTO person_notes(note_key, person_id, subject, text_value, raw_json, updated_at)
         VALUES ('nk-001', 'P-001', 'Life Sketch', 'Some biography text.', '{}', '2024-06-01T00:00:00')",
        [],
    )?;

    let items = list_person_notes(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].note_key, "nk-001");
    assert_eq!(items[0].subject.as_deref(), Some("Life Sketch"));
    assert_eq!(items[0].text_value.as_deref(), Some("Some biography text."));
    Ok(())
}

// ---------------------------------------------------------------------------
// Memories
// ---------------------------------------------------------------------------

#[test]
fn list_person_memories_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    let items = list_person_memories(&conn, "P-001")?;
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_person_memories_returns_items() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        "INSERT INTO person_memories(memory_key, person_id, memory_type, title,
                                     description, text_value, raw_json, updated_at)
         VALUES ('memk-001', 'P-001', 'story', 'A great memory', 'desc text',
                 'Once upon a time...', '{}', '2024-06-01T00:00:00')",
        [],
    )?;

    let items = list_person_memories(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].memory_key, "memk-001");
    assert_eq!(items[0].memory_type.as_deref(), Some("story"));
    assert_eq!(items[0].title.as_deref(), Some("A great memory"));
    assert!(items[0].local_path.is_none());
    Ok(())
}

#[test]
fn list_person_memories_uses_local_media_path_and_source_url() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    conn.execute(
        r#"INSERT INTO person_memories(memory_key, person_id, memory_type, title,
                                      description, text_value, raw_json, updated_at)
           VALUES ('memk-002', 'P-001', 'artifact', 'Documento', NULL,
                   NULL,
                   '{"about":"https://example.com/memory/about/42"}',
                   '2024-06-01T00:00:00')"#,
        [],
    )?;
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, title, remote_url, local_path, status, memory_key, updated_at)
         VALUES ('mk-mem-002', 'P-001', 'memory_document', 'Documento',
                 'https://example.com/memory/file.pdf',
                 '/tmp/familybook/memories/P-001/mk-mem-002.pdf',
                 'downloaded', 'memk-002', '2024-06-01T01:00:00')",
        [],
    )?;

    let items = list_person_memories(&conn, "P-001")?;
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].local_path.as_deref(),
        Some("/tmp/familybook/memories/P-001/mk-mem-002.pdf")
    );
    assert_eq!(
        items[0].source_url.as_deref(),
        Some("https://example.com/memory/about/42")
    );
    Ok(())
}
