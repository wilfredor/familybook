use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::events::{
    HistoricalEvent, UpsertEventParams, count_historical_events, list_historical_events,
    upsert_historical_event,
};

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn make_event(
    conn: &rusqlite::Connection,
    key: &str,
    scope: &str,
    title: &str,
    start_year: i64,
    end_year: i64,
    match_terms: Vec<String>,
) -> Result<HistoricalEvent> {
    let p = UpsertEventParams {
        event_key: key.to_string(),
        scope: scope.to_string(),
        title: title.to_string(),
        description: None,
        start_year,
        end_year,
        source_url: None,
        match_terms,
        lang: "en".to_string(),
    };
    upsert_historical_event(conn, &p)
}

fn list_with_total(
    conn: &rusqlite::Connection,
    start_year: Option<i64>,
    end_year: Option<i64>,
    scope: Option<&str>,
    place_query: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<(Vec<HistoricalEvent>, usize)> {
    let items = list_historical_events(
        conn,
        start_year,
        end_year,
        scope,
        place_query,
        None,
        offset,
        limit,
    )?;
    let total = count_historical_events(conn, start_year, end_year, scope, place_query, None)?;
    Ok((items, total))
}

// ---------------------------------------------------------------------------
// upsert_historical_event
// ---------------------------------------------------------------------------

#[test]
fn upsert_creates_event() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let event = make_event(
        &conn,
        "evt:001",
        "global",
        "World War II",
        1939,
        1945,
        vec![],
    )?;

    assert_eq!(event.event_key, "evt:001");
    assert_eq!(event.scope, "global");
    assert_eq!(event.title, "World War II");
    assert_eq!(event.start_year, 1939);
    assert_eq!(event.end_year, 1945);
    Ok(())
}

#[test]
fn upsert_updates_existing_event() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    make_event(
        &conn,
        "evt:001",
        "global",
        "Original Title",
        1939,
        1945,
        vec![],
    )?;

    // Update the same key
    let p = UpsertEventParams {
        event_key: "evt:001".to_string(),
        scope: "global".to_string(),
        title: "Updated Title".to_string(),
        description: Some("A description".to_string()),
        start_year: 1939,
        end_year: 1945,
        source_url: None,
        match_terms: vec!["term1".to_string()],
        lang: "en".to_string(),
    };
    let updated = upsert_historical_event(&conn, &p)?;

    assert_eq!(updated.title, "Updated Title");
    assert_eq!(updated.description.as_deref(), Some("A description"));
    assert_eq!(updated.match_terms, vec!["term1".to_string()]);
    Ok(())
}

#[test]
fn upsert_stores_match_terms() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let event = make_event(
        &conn,
        "evt:002",
        "local",
        "Local Flood",
        1960,
        1960,
        vec!["flood".to_string(), "river".to_string()],
    )?;

    assert_eq!(event.match_terms.len(), 2);
    assert!(event.match_terms.contains(&"flood".to_string()));
    assert!(event.match_terms.contains(&"river".to_string()));
    Ok(())
}

// ---------------------------------------------------------------------------
// list_historical_events
// ---------------------------------------------------------------------------

#[test]
fn list_empty_returns_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let (items, total) = list_with_total(&conn, None, None, None, None, 0, 100)?;
    assert_eq!(total, 0);
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_returns_all_events() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    make_event(&conn, "e1", "global", "Event One", 1900, 1910, vec![])?;
    make_event(&conn, "e2", "local", "Event Two", 1920, 1930, vec![])?;

    let (items, total) = list_with_total(&conn, None, None, None, None, 0, 100)?;
    assert_eq!(total, 2);
    assert_eq!(items.len(), 2);
    Ok(())
}

#[test]
fn list_filters_by_scope() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    make_event(&conn, "e1", "global", "Global Event", 1900, 1910, vec![])?;
    make_event(&conn, "e2", "local", "Local Event", 1920, 1930, vec![])?;

    let (items, total) = list_with_total(&conn, None, None, Some("global"), None, 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(items[0].scope, "global");

    let (items, total) = list_with_total(&conn, None, None, Some("local"), None, 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(items[0].scope, "local");
    Ok(())
}

#[test]
fn list_invalid_scope_returns_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    make_event(&conn, "e1", "global", "Event", 1900, 1910, vec![])?;

    let (items, total) = list_with_total(&conn, None, None, Some("invalid"), None, 0, 100)?;
    assert_eq!(total, 0);
    assert!(items.is_empty());
    Ok(())
}

#[test]
fn list_filters_by_year_range() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    make_event(&conn, "e1", "global", "Ancient", 1400, 1500, vec![])?;
    make_event(&conn, "e2", "global", "Modern", 1900, 1950, vec![])?;
    make_event(&conn, "e3", "global", "Contemporary", 1980, 2000, vec![])?;

    // Filter for events overlapping 1850-1960
    let (items, total) = list_with_total(&conn, Some(1850), Some(1960), None, None, 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(items[0].title, "Modern");
    Ok(())
}

#[test]
fn list_year_range_includes_spanning_events() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Event spans 1800-2000
    make_event(&conn, "e1", "global", "Long Event", 1800, 2000, vec![])?;

    // Filter for 1900-1950 - should include the spanning event
    let (items, total) = list_with_total(&conn, Some(1900), Some(1950), None, None, 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(items[0].title, "Long Event");
    Ok(())
}

#[test]
fn list_filters_by_place_query() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let p = UpsertEventParams {
        event_key: "e1".to_string(),
        scope: "global".to_string(),
        title: "Paris Commune".to_string(),
        description: Some("Events in Paris, France".to_string()),
        start_year: 1871,
        end_year: 1871,
        source_url: None,
        match_terms: vec!["france".to_string(), "commune".to_string()],
        lang: "en".to_string(),
    };
    upsert_historical_event(&conn, &p)?;
    make_event(&conn, "e2", "global", "Berlin Congress", 1878, 1878, vec![])?;

    // Search for "paris"
    let (items, total) = list_with_total(&conn, None, None, None, Some("paris"), 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(items[0].title, "Paris Commune");
    Ok(())
}

#[test]
fn list_place_query_searches_match_terms() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let p = UpsertEventParams {
        event_key: "e1".to_string(),
        scope: "local".to_string(),
        title: "Unnamed Event".to_string(),
        description: None,
        start_year: 1900,
        end_year: 1905,
        source_url: None,
        match_terms: vec!["valparaiso".to_string()],
        lang: "en".to_string(),
    };
    upsert_historical_event(&conn, &p)?;

    let (_items, total) = list_with_total(&conn, None, None, None, Some("valparaiso"), 0, 100)?;
    assert_eq!(total, 1);
    Ok(())
}

#[test]
fn list_pagination_works() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    for i in 0..5 {
        make_event(
            &conn,
            &format!("e{i}"),
            "global",
            &format!("Event {i:04}"),
            1900 + i as i64,
            1901 + i as i64,
            vec![],
        )?;
    }

    let (page1, total) = list_with_total(&conn, None, None, None, None, 0, 2)?;
    assert_eq!(total, 5);
    assert_eq!(page1.len(), 2);

    let (page2, total2) = list_with_total(&conn, None, None, None, None, 2, 2)?;
    assert_eq!(total2, 5);
    assert_eq!(page2.len(), 2);

    let (page3, total3) = list_with_total(&conn, None, None, None, None, 4, 2)?;
    assert_eq!(total3, 5);
    assert_eq!(page3.len(), 1);
    Ok(())
}

#[test]
fn list_ordered_by_start_year_title() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    make_event(&conn, "e3", "global", "Zebra Event", 1850, 1860, vec![])?;
    make_event(&conn, "e1", "global", "Alpha Event", 1900, 1910, vec![])?;
    make_event(&conn, "e2", "global", "Beta Event", 1850, 1860, vec![])?;

    let (items, _) = list_with_total(&conn, None, None, None, None, 0, 100)?;
    assert_eq!(items.len(), 3);
    // Ordered by start_year then title
    assert_eq!(items[0].title, "Beta Event");
    assert_eq!(items[1].title, "Zebra Event");
    assert_eq!(items[2].title, "Alpha Event");
    Ok(())
}

#[test]
fn match_terms_roundtrip() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let terms = vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()];
    let event = make_event(&conn, "e1", "global", "Test", 2000, 2000, terms.clone())?;

    assert_eq!(event.match_terms, terms);

    // Now list and verify terms come back correctly
    let (items, _) = list_with_total(&conn, None, None, None, None, 0, 100)?;
    assert_eq!(items[0].match_terms, terms);
    Ok(())
}

#[test]
fn event_key_uniqueness_upsert() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    // Insert same key twice
    make_event(
        &conn,
        "unique-key",
        "global",
        "First Version",
        1900,
        1910,
        vec![],
    )?;
    make_event(
        &conn,
        "unique-key",
        "local",
        "Second Version",
        1920,
        1930,
        vec![],
    )?;

    // Should only have one row
    let (items, total) = list_with_total(&conn, None, None, None, None, 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(items[0].title, "Second Version");
    assert_eq!(items[0].scope, "local");
    Ok(())
}
