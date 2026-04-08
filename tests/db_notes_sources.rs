/// Integration tests for person notes and sources DB operations.
mod fixtures;
use fixtures::{insert_person, setup_db};

use familybook::db::notes::{delete_note, list_notes, upsert_note};
use familybook::db::sources::{
    SourceFormData, delete_source, insert_source_link, is_source_attached, list_sources,
    upsert_source,
};

fn blank_source(title: &str) -> SourceFormData {
    SourceFormData {
        title: title.to_string(),
        source_type: "document".to_string(),
        author: "".to_string(),
        publisher: "".to_string(),
        year_published: None,
        url: "".to_string(),
        page_reference: "".to_string(),
        repository: "".to_string(),
        date_accessed: "".to_string(),
        confidence: "".to_string(),
        notes: "".to_string(),
        citation: "".to_string(),
    }
}

// ── Notes ─────────────────────────────────────────────────────────────────────

#[test]
fn upsert_note_inserts_new_note() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    upsert_note(&conn, "P1", "note-1", "Birth record", "Found in archives.", "general").unwrap();

    let notes = list_notes(&conn, "P1").unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].note_key, "note-1");
    assert_eq!(notes[0].subject.as_deref(), Some("Birth record"));
    assert_eq!(notes[0].text_value.as_deref(), Some("Found in archives."));
    assert_eq!(notes[0].note_type, "general");
}

#[test]
fn upsert_note_updates_existing_note() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    upsert_note(&conn, "P1", "note-1", "Old subject", "Old text.", "general").unwrap();
    upsert_note(&conn, "P1", "note-1", "New subject", "New text.", "research").unwrap();

    let notes = list_notes(&conn, "P1").unwrap();
    assert_eq!(notes.len(), 1, "should not duplicate on conflict");
    assert_eq!(notes[0].subject.as_deref(), Some("New subject"));
    assert_eq!(notes[0].text_value.as_deref(), Some("New text."));
    assert_eq!(notes[0].note_type, "research");
}

#[test]
fn list_notes_returns_empty_for_unknown_person() {
    let (_dir, conn) = setup_db().unwrap();

    let notes = list_notes(&conn, "NOBODY").unwrap();
    assert!(notes.is_empty());
}

#[test]
fn list_notes_scoped_to_person() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();
    insert_person(&conn, "P2").unwrap();

    upsert_note(&conn, "P1", "n1", "P1 note", "text", "general").unwrap();
    upsert_note(&conn, "P2", "n2", "P2 note", "text", "general").unwrap();

    let p1_notes = list_notes(&conn, "P1").unwrap();
    let p2_notes = list_notes(&conn, "P2").unwrap();

    assert_eq!(p1_notes.len(), 1);
    assert_eq!(p2_notes.len(), 1);
    assert_eq!(p1_notes[0].note_key, "n1");
    assert_eq!(p2_notes[0].note_key, "n2");
}

#[test]
fn delete_note_removes_specific_note() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    upsert_note(&conn, "P1", "n1", "Subject A", "Text A", "general").unwrap();
    upsert_note(&conn, "P1", "n2", "Subject B", "Text B", "general").unwrap();

    delete_note(&conn, "P1", "n1").unwrap();

    let notes = list_notes(&conn, "P1").unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].note_key, "n2");
}

#[test]
fn delete_note_noop_for_nonexistent_key() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    // Should not error
    delete_note(&conn, "P1", "does-not-exist").unwrap();
}

// ── Sources ───────────────────────────────────────────────────────────────────

#[test]
fn insert_source_link_attaches_source_to_person() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    insert_source_link(&conn, "P1", "src-1").unwrap();

    assert!(is_source_attached(&conn, "P1", "src-1").unwrap());
}

#[test]
fn is_source_attached_returns_false_when_not_linked() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    assert!(!is_source_attached(&conn, "P1", "src-99").unwrap());
}

#[test]
fn upsert_source_creates_and_updates_source() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    let mut form = blank_source("Baptism record");
    form.citation = "Parish register, 1820".to_string();
    upsert_source(&conn, "P1", "src-1", &form).unwrap();

    let sources = list_sources(&conn, "P1").unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].title, "Baptism record");
    assert_eq!(sources[0].citation.as_deref(), Some("Parish register, 1820"));

    // Update
    let mut updated = blank_source("Baptism record (revised)");
    updated.citation = "Revised citation".to_string();
    upsert_source(&conn, "P1", "src-1", &updated).unwrap();

    let sources = list_sources(&conn, "P1").unwrap();
    assert_eq!(sources.len(), 1, "should not duplicate on update");
    assert_eq!(sources[0].title, "Baptism record (revised)");
}

#[test]
fn delete_source_removes_source() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();

    upsert_source(&conn, "P1", "src-del", &blank_source("Test source")).unwrap();
    assert!(is_source_attached(&conn, "P1", "src-del").unwrap());

    delete_source(&conn, "P1", "src-del").unwrap();

    assert!(!is_source_attached(&conn, "P1", "src-del").unwrap());
    let sources = list_sources(&conn, "P1").unwrap();
    assert!(sources.is_empty());
}

#[test]
fn list_sources_scoped_to_person() {
    let (_dir, conn) = setup_db().unwrap();
    insert_person(&conn, "P1").unwrap();
    insert_person(&conn, "P2").unwrap();

    upsert_source(&conn, "P1", "s1", &blank_source("P1 source")).unwrap();
    upsert_source(&conn, "P2", "s2", &blank_source("P2 source")).unwrap();

    assert_eq!(list_sources(&conn, "P1").unwrap().len(), 1);
    assert_eq!(list_sources(&conn, "P2").unwrap().len(), 1);
}
