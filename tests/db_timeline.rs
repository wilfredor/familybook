use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::timeline::{get_person_timeline, get_person_historical_events};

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
    birth_place: Option<&str>,
    death_date: Option<&str>,
    death_place: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?2, NULL, NULL, ?3, ?4, ?5, ?6, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![
            person_id,
            name,
            birth_date,
            birth_place,
            death_date,
            death_place
        ],
    )?;
    Ok(())
}

fn insert_historical_event(
    conn: &rusqlite::Connection,
    event_key: &str,
    title: &str,
    start_year: i64,
    scope: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO historical_events(event_key, scope, title, description, start_year, end_year,
                                       source_url, match_terms_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'https://example.com/event', '[]', '2024-01-01T00:00:00')",
        rusqlite::params![
            event_key,
            scope,
            title,
            format!("{title} description"),
            start_year
        ],
    )?;
    Ok(())
}

#[test]
fn get_person_timeline_returns_none_for_missing_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    assert!(get_person_timeline(&conn, "UNKNOWN")?.is_none());
    Ok(())
}

#[test]
fn get_person_timeline_empty_for_person_without_events() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Empty Person", None, None, None, None)?;

    let timeline = get_person_timeline(&conn, "P-001")?.expect("person should exist");

    assert!(timeline.is_empty());
    Ok(())
}

#[test]
fn get_person_timeline_filters_historical_events_by_lifespan_window() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(
        &conn,
        "P-001",
        "Alice Example",
        Some("1900-01-01"),
        Some("Madrid"),
        Some("1950-01-01"),
        Some("Sevilla"),
    )?;

    insert_historical_event(&conn, "ev-1894", "Too Early", 1894, "global")?;
    insert_historical_event(&conn, "ev-1895", "Lower Bound", 1895, "local")?;
    insert_historical_event(&conn, "ev-1955", "Upper Bound", 1955, "global")?;
    insert_historical_event(&conn, "ev-1956", "Too Late", 1956, "global")?;

    let historical = get_person_historical_events(&conn, "P-001", "en")?;

    let historical_titles: Vec<_> = historical
        .iter()
        .map(|entry| entry.title.as_str())
        .collect();

    assert_eq!(historical_titles, vec!["Lower Bound", "Upper Bound"]);

    let base_timeline = get_person_timeline(&conn, "P-001")?.expect("person should exist");
    let mut combined: Vec<_> = base_timeline.iter().chain(historical.iter()).collect();
    combined.sort_by(|a, b| a.year.cmp(&b.year).then_with(|| a.entry_type.cmp(&b.entry_type)));

    assert_eq!(combined.len(), 4, "birth + death + 2 historical events");
    assert_eq!(combined[0].title, "Lower Bound");
    assert_eq!(combined[0].year_label, "1895");
    assert_eq!(combined[1].title, "Nacimiento");
    assert_eq!(combined[2].title, "Fallecimiento");
    assert_eq!(combined[3].title, "Upper Bound");
    Ok(())
}

#[test]
fn get_person_timeline_includes_facts_and_family_events() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(
        &conn,
        "P-001",
        "Root Person",
        Some("1900-01-01"),
        Some("Lisboa"),
        None,
        None,
    )?;
    insert_person(
        &conn,
        "P-FATHER",
        "Father Person",
        Some("1870-03-10"),
        Some("Porto"),
        Some("1940-07-20"),
        Some("Braga"),
    )?;
    insert_person(
        &conn,
        "P-SPOUSE",
        "Spouse Person",
        Some("1905-02-15"),
        Some("Coimbra"),
        None,
        None,
    )?;
    insert_person(
        &conn,
        "P-CHILD",
        "Child Person",
        Some("1930-05-04"),
        Some("Faro"),
        None,
        None,
    )?;

    conn.execute(
        "INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
         VALUES ('P-001', 0, 'http://gedcomx.org/Residence', '1920-05-01', 'Madrid',
                 '{\"value\":\"https://example.com/fact\"}', '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'father', 'P-FATHER', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'spouse', 'P-SPOUSE', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-001', 'children', 'P-CHILD', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;

    let timeline = get_person_timeline(&conn, "P-001")?.expect("person should exist");

    assert!(timeline.iter().any(|entry| entry.title == "Residence"
        && entry.source_url.as_deref() == Some("https://example.com/fact")));
    assert!(
        timeline
            .iter()
            .any(|entry| entry.title == "Nacimiento de padre: Father Person")
    );
    assert!(
        timeline
            .iter()
            .any(|entry| entry.title == "Fallecimiento de padre: Father Person")
    );
    assert!(
        timeline
            .iter()
            .any(|entry| entry.title == "Nacimiento de cónyuge: Spouse Person")
    );
    assert!(
        timeline
            .iter()
            .any(|entry| entry.title == "Nacimiento de hijo/a: Child Person")
    );

    Ok(())
}

#[test]
fn get_person_timeline_reads_structured_facts_when_available() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(
        &conn,
        "P-001",
        "Root Person",
        Some("1900-01-01"),
        Some("Lisboa"),
        None,
        None,
    )?;

    conn.execute(
        "INSERT INTO person_facts_v2(person_id, fact_type, date_original, place_original, value, is_primary, sort_order, updated_at)
         VALUES ('P-001', 'residence', '1920-05-01', 'Madrid', 'https://example.com/fact-v2', 0, 0, '2024-01-01T00:00:00')",
        [],
    )?;

    let timeline = get_person_timeline(&conn, "P-001")?.expect("person should exist");

    assert!(timeline.iter().any(|entry| entry.title == "Residence"
        && entry.source_url.as_deref() == Some("https://example.com/fact-v2")));
    Ok(())
}
