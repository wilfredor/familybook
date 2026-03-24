use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::person_detail::get_person_detail;

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn insert_person(
    conn: &rusqlite::Connection,
    person_id: &str,
    name: &str,
    lifespan: Option<&str>,
    birth_date: Option<&str>,
    death_date: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?2, 'Male', ?3, ?4, 'Birth Place', ?5, 'Death Place', '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, name, lifespan, birth_date, death_date],
    )?;
    Ok(())
}

#[test]
fn get_person_detail_returns_none_for_missing_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let detail = get_person_detail(&conn, "UNKNOWN-ID")?;
    assert!(detail.is_none());
    Ok(())
}

#[test]
fn get_person_detail_returns_expected_shape() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(
        &conn,
        "P-001",
        "Alice Example",
        Some("1900-1980"),
        Some("1900-01-01"),
        Some("1980-01-01"),
    )?;
    insert_person(
        &conn,
        "P-FATHER",
        "Father Example",
        Some("1870-1940"),
        Some("1870-03-10"),
        Some("1940-07-20"),
    )?;
    insert_person(
        &conn,
        "P-SPOUSE",
        "Spouse Example",
        Some("1905-1990"),
        Some("1905-02-15"),
        Some("1990-09-10"),
    )?;
    insert_person(
        &conn,
        "P-CHILD",
        "Child Example",
        Some("1930-2010"),
        Some("1930-05-04"),
        Some("2010-11-22"),
    )?;

    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at)
         VALUES ('P-001', '2024-06-01T10:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at)
         VALUES ('P-FATHER', '2024-06-01T10:00:00')",
        [],
    )?;

    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, local_path, status, updated_at)
         VALUES ('mk-main', 'P-001', 'portrait', '/tmp/P-001.jpg', 'downloaded', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, local_path, status, updated_at)
         VALUES ('mk-father', 'P-FATHER', 'portrait', '/tmp/P-FATHER.jpg', 'downloaded', '2024-01-01T00:00:00')",
        [],
    )?;

    conn.execute(
        "INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
         VALUES ('P-001', 0, 'http://gedcomx.org/Birth', '1900-01-01', 'Birth Place', '{}', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
         VALUES ('P-001', 1, 'https://familysearch.org/types/facts/LifeSketch', NULL, NULL,
                 '{\"value\":\"Alice life sketch text\"}', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
         VALUES ('P-001', 2, 'http://gedcomx.org/Residence', NULL, NULL, '{}', '2024-01-01T00:00:00')",
        [],
    )?;

    conn.execute(
        "INSERT INTO person_notes(person_id, note_key, subject, text_value, raw_json, updated_at)
         VALUES ('P-001', 'note-1', 'Biography', 'Fallback note biography', '{}', '2024-06-01T12:00:00')",
        [],
    )?;

    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'father', 'P-FATHER', '{}', 'FS-REL-FATHER', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'spouses', 'P-SPOUSE', '{}', 'FS-REL-SPOUSE', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'children', 'P-CHILD', '{}', 'FS-REL-CHILD', '2024-01-01T00:00:00')",
        [],
    )?;

    let detail = get_person_detail(&conn, "P-001")?.expect("person should exist");

    assert_eq!(detail.person.person_id, "P-001");
    assert_eq!(detail.person.name.as_deref(), Some("Alice Example"));
    assert_eq!(detail.person.is_stub, 0);
    assert_eq!(
        detail.person.last_fetched_at.as_deref(),
        Some("2024-06-01T10:00:00")
    );
    assert_eq!(
        detail.person.portrait_url.as_deref(),
        Some("/assets/portraits/P-001.jpg")
    );

    assert_eq!(
        detail.facts.len(),
        2,
        "facts without visible values should be filtered"
    );
    assert_eq!(detail.facts[0].fact_label, "Birth");
    assert_eq!(detail.facts[0].fact_group, "standard");
    assert_eq!(detail.facts[1].fact_label, "LifeSketch");
    assert_eq!(detail.facts[1].fact_group, "custom");

    assert_eq!(detail.relationships.len(), 3);
    assert_eq!(detail.grouped_relationships["father"].len(), 1);
    assert_eq!(detail.grouped_relationships["spouses"].len(), 1);
    assert_eq!(detail.grouped_relationships["children"].len(), 1);
    assert!(detail.grouped_relationships["mother"].is_empty());

    let father = &detail.grouped_relationships["father"][0];
    assert_eq!(father.related_person_id, "P-FATHER");
    assert!(father.related_person.is_some());

    assert_eq!(detail.related_people.len(), 3);
    assert_eq!(detail.related_people["P-FATHER"].is_stub, 0);
    assert_eq!(detail.related_people["P-SPOUSE"].is_stub, 1);

    assert_eq!(detail.stats.facts, 2);
    assert_eq!(detail.stats.relationships, 3);
    assert_eq!(detail.stats.parents, 1);
    assert_eq!(detail.stats.spouses, 1);
    assert_eq!(detail.stats.children, 1);

    let biography = detail.biography.expect("biography should exist");
    assert_eq!(biography.source, "life_sketch");
    assert_eq!(biography.label, "LifeSketch");
    assert_eq!(biography.text, "Alice life sketch text");

    Ok(())
}

#[test]
fn get_person_detail_biography_falls_back_to_notes() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(&conn, "P-001", "Alice", None, None, None)?;

    conn.execute(
        "INSERT INTO person_notes(person_id, note_key, subject, text_value, raw_json, updated_at)
         VALUES ('P-001', 'note-1', 'General Note', 'General text', '{}', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO person_notes(person_id, note_key, subject, text_value, raw_json, updated_at)
         VALUES ('P-001', 'note-2', 'Family Biography', 'Preferred biography text', '{}', '2024-02-01T00:00:00')",
        [],
    )?;

    let detail = get_person_detail(&conn, "P-001")?.expect("person should exist");
    let biography = detail.biography.expect("biography should exist");

    assert_eq!(biography.source, "note");
    assert_eq!(biography.label, "Family Biography");
    assert_eq!(biography.text, "Preferred biography text");

    Ok(())
}

#[test]
fn get_person_detail_normalizes_spouse_and_child_relation_types() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(&conn, "P-001", "Alice", None, None, None)?;
    insert_person(&conn, "P-REL-1", "Partner", None, None, None)?;
    insert_person(&conn, "P-REL-2", "Kid", None, None, None)?;

    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'spouse', 'P-REL-1', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'child', 'P-REL-2', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;

    let detail = get_person_detail(&conn, "P-001")?.expect("person should exist");

    assert_eq!(detail.grouped_relationships["spouses"].len(), 1);
    assert_eq!(detail.grouped_relationships["children"].len(), 1);
    assert_eq!(detail.stats.spouses, 1);
    assert_eq!(detail.stats.children, 1);

    Ok(())
}

#[test]
fn get_person_detail_prefers_structured_facts_over_legacy_rows() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(
        &conn,
        "P-001",
        "Alice Example",
        None,
        Some("1900-01-01"),
        None,
    )?;

    conn.execute(
        "INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
         VALUES ('P-001', 0, 'http://gedcomx.org/Birth', '1900-01-01', 'Legacy Place', '{}', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO person_facts_v2(person_id, fact_type, date_original, place_original, value, is_primary, sort_order, updated_at)
         VALUES ('P-001', 'birth', '1900-01-01', 'Structured Place', NULL, 1, 0, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO person_facts_v2(person_id, fact_type, date_original, place_original, value, is_primary, sort_order, updated_at)
         VALUES ('P-001', 'LifeSketch', NULL, NULL, 'Structured biography', 0, 1, '2024-01-01T00:00:00')",
        [],
    )?;

    let detail = get_person_detail(&conn, "P-001")?.expect("person should exist");

    assert_eq!(detail.facts.len(), 2);
    assert_eq!(detail.facts[0].fact_label, "Birth");
    assert_eq!(
        detail.facts[0].place_original.as_deref(),
        Some("Structured Place")
    );
    let biography = detail.biography.expect("biography should exist");
    assert_eq!(biography.text, "Structured biography");

    Ok(())
}
