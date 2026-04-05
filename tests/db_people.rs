use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::people::{
    PersonProfileUpdate, count_people, create_person, list_people, list_people_lookup,
    update_person_profile,
};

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
    birth_date: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?2, NULL, NULL, ?3, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, name, birth_date],
    )?;
    Ok(())
}

fn insert_person_with_empty_legacy_name_and_structured_name(
    conn: &rusqlite::Connection,
    person_id: &str,
    given_name: &str,
    surname: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, '', NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id],
    )?;
    conn.execute(
        "INSERT INTO person_names(
             person_id, name_type, preferred, full_text, given_name, surname,
             prefix, suffix, language
         )
         VALUES (?1, 'birth', 1, '', ?2, ?3, NULL, NULL, NULL)",
        rusqlite::params![person_id, given_name, surname],
    )?;
    Ok(())
}

fn insert_person_with_empty_name_and_raw_json(
    conn: &rusqlite::Connection,
    person_id: &str,
    raw_json: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, '', NULL, NULL, NULL, NULL, NULL, NULL, ?2, '2024-01-01T00:00:00')",
        rusqlite::params![person_id, raw_json],
    )?;
    Ok(())
}

#[test]
fn list_people_empty_db() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let rows = list_people(&conn, "", 200, 0)?;
    assert!(rows.is_empty());
    Ok(())
}

#[test]
fn list_people_returns_all() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice Smith", Some("1950-01-01"))?;
    insert_person(&conn, "P-002", "Bob Jones", Some("1960-05-15"))?;
    insert_person(&conn, "P-003", "Carol White", None)?;

    let rows = list_people(&conn, "", 200, 0)?;
    assert_eq!(rows.len(), 3);
    // Ordered by name COLLATE NOCASE
    assert_eq!(rows[0].name.as_deref(), Some("Alice Smith"));
    assert_eq!(rows[1].name.as_deref(), Some("Bob Jones"));
    assert_eq!(rows[2].name.as_deref(), Some("Carol White"));
    Ok(())
}

#[test]
fn list_people_pagination() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    for i in 0..10u32 {
        insert_person(&conn, &format!("P-{i:03}"), &format!("Person {i:02}"), None)?;
    }

    let page1 = list_people(&conn, "", 3, 0)?;
    let page2 = list_people(&conn, "", 3, 3)?;
    assert_eq!(page1.len(), 3);
    assert_eq!(page2.len(), 3);
    // Pages must not overlap
    let ids1: Vec<_> = page1.iter().map(|r| r.person_id.clone()).collect();
    let ids2: Vec<_> = page2.iter().map(|r| r.person_id.clone()).collect();
    assert!(ids1.iter().all(|id| !ids2.contains(id)));
    Ok(())
}

#[test]
fn list_people_search_by_name() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice Smith", None)?;
    insert_person(&conn, "P-002", "Bob Jones", None)?;
    insert_person(&conn, "P-003", "alice brown", None)?; // lowercase match

    let results = list_people(&conn, "alice", 200, 0)?;
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|r| {
        r.name
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains("alice")
    }));
    Ok(())
}

#[test]
fn list_people_search_by_person_id() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "MMCK-XYZ", "Unique Name", None)?;
    insert_person(&conn, "AAAA-BBB", "Other Person", None)?;

    let results = list_people(&conn, "mmck", 200, 0)?;
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].person_id, "MMCK-XYZ");
    Ok(())
}

#[test]
fn list_people_uses_structured_name_when_legacy_name_is_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person_with_empty_legacy_name_and_structured_name(&conn, "P-900", "Ana", "Pérez")?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name.as_deref(), Some("Ana Pérez"));

    let lookup = list_people_lookup(&conn)?;
    assert_eq!(lookup.len(), 1);
    assert_eq!(lookup[0].name.as_deref(), Some("Ana Pérez"));
    Ok(())
}

#[test]
fn repair_person_display_names_backfills_missing_legacy_names() -> Result<()> {
    let (_tmp, mut conn) = setup_db()?;
    insert_person_with_empty_legacy_name_and_structured_name(&conn, "P-901", "Ana", "Pérez")?;
    insert_person_with_empty_name_and_raw_json(
        &conn,
        "P-902",
        r#"{
            "id":"P-902",
            "names":[{"preferred":true,"nameForms":[{"parts":[
                {"type":"http://gedcomx.org/Given","value":"Luis"},
                {"type":"http://gedcomx.org/Surname","value":"García"}
            ]}]}]
        }"#,
    )?;

    let repaired = db::repair_person_display_names(&mut conn)?;
    assert_eq!(repaired, 2);

    let rows = list_people(&conn, "", 10, 0)?;
    let names: Vec<_> = rows
        .iter()
        .map(|row| (row.person_id.as_str(), row.name.as_deref()))
        .collect();
    assert!(names.contains(&("P-901", Some("Ana Pérez"))));
    assert!(names.contains(&("P-902", Some("Luis García"))));

    let repaired_names = familybook::db::person_names::list_person_names(&conn, "P-902")?;
    assert_eq!(repaired_names.len(), 1);
    assert_eq!(repaired_names[0].full_text, "Luis García");
    Ok(())
}

#[test]
fn count_people_total() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice", None)?;
    insert_person(&conn, "P-002", "Bob", None)?;

    assert_eq!(count_people(&conn, "")?, 2);
    Ok(())
}

#[test]
fn count_people_with_query() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice Smith", None)?;
    insert_person(&conn, "P-002", "Bob Jones", None)?;
    insert_person(&conn, "P-003", "Alice Brown", None)?;

    assert_eq!(count_people(&conn, "alice")?, 2);
    assert_eq!(count_people(&conn, "jones")?, 1);
    assert_eq!(count_people(&conn, "xyz_nomatch")?, 0);
    Ok(())
}

#[test]
fn person_row_is_stub_when_no_sync_state() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice", None)?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].is_stub, 1,
        "person without sync state should be stub"
    );
    assert!(rows[0].last_fetched_at.is_none());
    Ok(())
}

#[test]
fn person_row_not_stub_when_synced() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice", None)?;
    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at)
         VALUES ('P-001', '2024-06-01T12:00:00')",
        [],
    )?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows[0].is_stub, 0);
    assert_eq!(
        rows[0].last_fetched_at.as_deref(),
        Some("2024-06-01T12:00:00")
    );
    Ok(())
}

#[test]
fn portrait_url_derived_from_local_path() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice", None)?;
    // Insert a portrait media item
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, local_path, status, updated_at)
         VALUES ('mk-001', 'P-001', 'portrait', '/output/assets/portraits/P-001.jpg', 'downloaded', '2024-01-01T00:00:00')",
        [],
    )?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(
        rows[0].portrait_local_path.as_deref(),
        Some("/output/assets/portraits/P-001.jpg")
    );
    assert_eq!(
        rows[0].portrait_url.as_deref(),
        Some("/assets/portraits/P-001.jpg")
    );
    Ok(())
}

#[test]
fn create_person_generates_ged_id() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let person_id = create_person(&conn, Some("Juan Pérez"))?;
    assert!(
        person_id.starts_with("GED-"),
        "expected GED- prefix, got: {person_id}"
    );
    let rows = list_people(&conn, "Juan", 10, 0)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].person_id, person_id);
    assert_eq!(rows[0].name.as_deref(), Some("Juan Pérez"));
    Ok(())
}

#[test]
fn create_person_without_name() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let person_id = create_person(&conn, None)?;
    assert!(person_id.starts_with("GED-"));
    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].name.is_none());
    Ok(())
}

#[test]
fn create_person_ids_are_unique() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let id1 = create_person(&conn, Some("Persona Uno"))?;
    let id2 = create_person(&conn, Some("Persona Dos"))?;
    let id3 = create_person(&conn, Some("Persona Tres"))?;
    assert_ne!(id1, id2);
    assert_ne!(id2, id3);
    assert_eq!(count_people(&conn, "")?, 3);
    Ok(())
}

#[test]
fn create_person_appears_in_lookup() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let person_id = create_person(&conn, Some("María García"))?;
    let lookup = list_people_lookup(&conn)?;
    assert_eq!(lookup.len(), 1);
    assert_eq!(lookup[0].person_id, person_id);
    assert_eq!(lookup[0].name.as_deref(), Some("María García"));
    Ok(())
}

#[test]
fn create_person_skips_existing_ged_ids() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Pre-insert GED-0000001 and GED-0000002 manually
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES ('GED-0000001', 'Manual', NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01')",
        [],
    )?;
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES ('GED-0000002', 'Manual2', NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01')",
        [],
    )?;
    let new_id = create_person(&conn, Some("Nueva"))?;
    assert_ne!(new_id, "GED-0000001");
    assert_ne!(new_id, "GED-0000002");
    assert!(new_id.starts_with("GED-"));
    Ok(())
}

#[test]
fn update_person_profile_saves_all_fields() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Old Name", None)?;

    let profile = PersonProfileUpdate {
        name: Some("New Name"),
        gender: Some("Male"),
        birth_date: Some("15 Jan 1980"),
        birth_place: Some("Caracas"),
        death_date: None,
        death_place: None,
    };
    update_person_profile(&conn, "P-001", profile)?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows[0].name.as_deref(), Some("New Name"));
    assert_eq!(rows[0].gender.as_deref(), Some("Male"));
    assert_eq!(rows[0].birth_date.as_deref(), Some("15 Jan 1980"));
    assert_eq!(rows[0].birth_place.as_deref(), Some("Caracas"));
    Ok(())
}

#[test]
fn update_person_profile_updates_lifespan() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Test Person", None)?;

    // Birth + death → full lifespan
    let profile = PersonProfileUpdate {
        name: Some("Test Person"),
        gender: None,
        birth_date: Some("1950"),
        birth_place: None,
        death_date: Some("2020"),
        death_place: None,
    };
    update_person_profile(&conn, "P-001", profile)?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows[0].lifespan.as_deref(), Some("1950-2020"));
    Ok(())
}

#[test]
fn update_person_profile_lifespan_birth_only() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Living Person", None)?;

    let profile = PersonProfileUpdate {
        name: Some("Living Person"),
        gender: None,
        birth_date: Some("3 Mar 1985"),
        birth_place: None,
        death_date: None,
        death_place: None,
    };
    update_person_profile(&conn, "P-001", profile)?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert_eq!(rows[0].lifespan.as_deref(), Some("1985-"));
    Ok(())
}

#[test]
fn update_person_profile_lifespan_cleared_when_no_dates() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Insert with a lifespan already set
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES ('P-001', 'Test', NULL, '1900-1980', '1900', NULL, '1980', NULL, '{}', '2024-01-01')",
        [],
    )?;

    // Clear birth and death dates
    let profile = PersonProfileUpdate {
        name: Some("Test"),
        gender: None,
        birth_date: None,
        birth_place: None,
        death_date: None,
        death_place: None,
    };
    update_person_profile(&conn, "P-001", profile)?;

    let rows = list_people(&conn, "", 10, 0)?;
    assert!(
        rows[0].lifespan.is_none(),
        "lifespan should be cleared when both dates are removed"
    );
    Ok(())
}

#[test]
fn update_person_profile_returns_error_for_unknown_id() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let profile = PersonProfileUpdate::default();
    let result = update_person_profile(&conn, "NONEXISTENT", profile);
    assert!(result.is_err(), "should fail for unknown person_id");
    Ok(())
}
