use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::book::generate_book_markdown;

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn insert_person(conn: &rusqlite::Connection, person_id: &str, name: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?2, NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, name],
    )?;
    Ok(())
}

#[test]
fn generate_book_markdown_spanish_contains_expected_sections() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(&conn, "ROOT", "Juan Root")?;
    insert_person(&conn, "PARENT", "Carlos Parent")?;
    insert_person(&conn, "CHILD", "Nina Child")?;

    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('ROOT', 'father', 'PARENT', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('ROOT', 'children', 'CHILD', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;

    conn.execute(
        "INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            "ROOT",
            1_i64,
            "Birth",
            "1900-01-01",
            "Sao Paulo",
            "\"Evento familiar\"",
            "2024-01-01T00:00:00"
        ],
    )?;

    conn.execute(
        "INSERT INTO person_notes(person_id, note_key, subject, text_value, raw_json, updated_at)
         VALUES ('ROOT', 'note-1', 'Nota', 'Texto de prueba para el libro.', '{}', '2024-01-01T00:00:00')",
        [],
    )?;

    conn.execute(
        r#"INSERT INTO person_sources(person_id, source_key, title, citation, raw_json, updated_at)
            VALUES ('ROOT', 'src-1', 'Acta de Nacimiento', NULL,
                    '{"links":{"description":{"href":"https://example.com/source/root"}}}',
                    '2024-01-01T00:00:00')"#,
        [],
    )?;

    let md = generate_book_markdown(&conn, Some("ROOT"), "es", None)?;

    assert!(md.contains("# Libro Genealógico"));
    assert!(md.contains("## Tabla de Contenidos"));
    assert!(md.contains("[Carlos Parent](#parent)"));
    assert!(md.contains("[Juan Root](#root)"));
    assert!(md.contains("[Nina Child](#child)"));
    assert!(md.contains("- **Padre:** [Carlos Parent](#parent)"));
    assert!(md.contains("### Fuentes"));
    assert!(md.contains("- [Acta de Nacimiento](https://example.com/source/root)"));

    Ok(())
}

#[test]
fn generate_book_markdown_english_uses_english_title() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "ROOT", "Root Person")?;

    let md = generate_book_markdown(&conn, Some("ROOT"), "en", None)?;

    assert!(md.contains("# Genealogical Book of Root Person"));
    assert!(md.contains("## Table of Contents"));
    Ok(())
}

#[test]
fn generate_book_markdown_empty_db_still_returns_title() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    let md = generate_book_markdown(&conn, None, "es", None)?;

    assert!(!md.trim().is_empty());
    assert!(md.contains("# Libro Genealógico de Desconocido"));
    assert!(md.contains("## Tabla de Contenidos"));
    Ok(())
}

#[test]
fn generate_book_markdown_missing_root_falls_back_to_alphabetical_first_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(&conn, "P-002", "Zulu Person")?;
    insert_person(&conn, "P-001", "Alpha Person")?;

    let md = generate_book_markdown(&conn, Some("MISSING"), "es", None)?;

    assert!(md.contains("# Libro Genealógico de Alpha Person"));
    Ok(())
}

#[test]
fn generate_book_markdown_reads_structured_facts_when_available() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(&conn, "ROOT", "Juan Root")?;

    conn.execute(
        "INSERT INTO person_facts_v2(person_id, fact_type, date_original, place_original, value, is_primary, sort_order, updated_at)
         VALUES ('ROOT', 'occupation', '1930', 'Caracas', 'Carpintero', 1, 0, '2024-01-01T00:00:00')",
        [],
    )?;

    let md = generate_book_markdown(&conn, Some("ROOT"), "es", None)?;

    assert!(md.contains("- **Ocupación:** 1930 · Caracas · Carpintero"));
    Ok(())
}
