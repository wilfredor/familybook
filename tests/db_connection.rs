use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::connection::{
    describe_path_relationship, get_connection_view, get_multi_connection_view,
};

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
    // Mark as fetched (not stub)
    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at) VALUES (?1, '2024-01-01T00:00:00')",
        rusqlite::params![person_id],
    )?;
    Ok(())
}

fn insert_relationship(
    conn: &rusqlite::Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, updated_at)
         VALUES (?1, ?2, ?3, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, relation_type, related_person_id],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// describe_path_relationship tests
// ---------------------------------------------------------------------------

#[test]
fn relationship_self_empty_edges() {
    let result = describe_path_relationship(&[]);
    assert_eq!(result, "self");
}

#[test]
fn relationship_parent_one_up() {
    let edges = vec!["father".to_string()];
    assert_eq!(describe_path_relationship(&edges), "parent");
}

#[test]
fn relationship_grandparent_two_up() {
    let edges = vec!["father".to_string(), "father".to_string()];
    assert_eq!(describe_path_relationship(&edges), "grandparent");
}

#[test]
fn relationship_great_grandparent_three_up() {
    let edges = vec![
        "father".to_string(),
        "mother".to_string(),
        "father".to_string(),
    ];
    assert_eq!(
        describe_path_relationship(&edges),
        "great-great-grandparent"
    );
}

#[test]
fn relationship_child_one_down() {
    let edges = vec!["child".to_string()];
    assert_eq!(describe_path_relationship(&edges), "child");
}

#[test]
fn relationship_grandchild_two_down() {
    let edges = vec!["child".to_string(), "child".to_string()];
    assert_eq!(describe_path_relationship(&edges), "grandchild");
}

#[test]
fn relationship_spouse_only() {
    let edges = vec!["spouse".to_string()];
    assert_eq!(describe_path_relationship(&edges), "spouse");
}

#[test]
fn relationship_sibling_up_down() {
    // Up to parent, down to sibling
    let edges = vec!["father".to_string(), "child".to_string()];
    assert_eq!(describe_path_relationship(&edges), "sibling");
}

#[test]
fn relationship_uncle_aunt() {
    // Up to grandparent, down one to uncle
    let edges = vec![
        "father".to_string(),
        "father".to_string(),
        "child".to_string(),
    ];
    assert_eq!(describe_path_relationship(&edges), "aunt/uncle");
}

#[test]
fn relationship_niece_nephew() {
    // Down to sibling's child
    let edges = vec![
        "father".to_string(),
        "child".to_string(),
        "child".to_string(),
    ];
    assert_eq!(describe_path_relationship(&edges), "niece/nephew");
}

#[test]
fn relationship_first_cousin() {
    // Up 2, down 2
    let edges = vec![
        "father".to_string(),
        "father".to_string(),
        "child".to_string(),
        "child".to_string(),
    ];
    assert_eq!(describe_path_relationship(&edges), "1st cousin");
}

#[test]
fn relationship_first_cousin_once_removed_up() {
    // Up 2, down 3 (p1=2, p2=3 -> degree=1, removed=1)
    let edges = vec![
        "father".to_string(),
        "father".to_string(),
        "child".to_string(),
        "child".to_string(),
        "child".to_string(),
    ];
    assert_eq!(describe_path_relationship(&edges), "1st cousin 1× removed");
}

#[test]
fn relationship_parent_in_law() {
    let edges = vec!["father".to_string(), "spouse".to_string()];
    assert_eq!(describe_path_relationship(&edges), "parent-in-law");
}

#[test]
fn relationship_child_in_law() {
    let edges = vec!["child".to_string(), "spouse".to_string()];
    assert_eq!(describe_path_relationship(&edges), "child-in-law");
}

// ---------------------------------------------------------------------------
// get_connection_view tests
// ---------------------------------------------------------------------------

#[test]
fn connection_view_not_found_returns_none() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice")?;

    // target does not exist
    let view = get_connection_view(&conn, "P-001", "P-999", 10, 3)?;
    assert!(view.is_none());
    Ok(())
}

#[test]
fn connection_view_source_not_found_returns_none() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-002", "Bob")?;

    let view = get_connection_view(&conn, "P-999", "P-002", 10, 3)?;
    assert!(view.is_none());
    Ok(())
}

#[test]
fn connection_view_no_path_returns_found_false() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice")?;
    insert_person(&conn, "P-002", "Bob")?;
    // No relationships

    let view = get_connection_view(&conn, "P-001", "P-002", 10, 3)?;
    let view = view.expect("should return a view even when not connected");
    assert!(!view.found);
    assert!(view.paths.is_empty());
    Ok(())
}

#[test]
fn connection_view_direct_parent_child() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice")?;
    insert_person(&conn, "P-002", "Bob")?;

    // Alice is father of Bob
    insert_relationship(&conn, "P-002", "father", "P-001")?;

    let view = get_connection_view(&conn, "P-001", "P-002", 10, 3)?;
    let view = view.expect("view should be Some");
    assert!(view.found);
    assert!(!view.paths.is_empty());
    let first = &view.paths[0];
    assert_eq!(first.length, 1);
    // Relationship should be 'child' (from P-001 -> P-002)
    assert_eq!(first.relationship, "child");
    Ok(())
}

#[test]
fn connection_view_sibling_via_shared_parent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-parent", "Parent")?;
    insert_person(&conn, "P-001", "Alice")?;
    insert_person(&conn, "P-002", "Bob")?;

    // Both are children of parent
    insert_relationship(&conn, "P-001", "father", "P-parent")?;
    insert_relationship(&conn, "P-002", "father", "P-parent")?;

    let view = get_connection_view(&conn, "P-001", "P-002", 10, 3)?;
    let view = view.expect("view should be Some");
    assert!(view.found);
    let first = &view.paths[0];
    assert_eq!(first.relationship, "sibling");
    assert_eq!(first.length, 2);
    Ok(())
}

// ---------------------------------------------------------------------------
// get_multi_connection_view tests
// ---------------------------------------------------------------------------

#[test]
fn multi_connection_requires_at_least_two() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let result = get_multi_connection_view(&conn, &[], 10, 2)?;
    assert!(result.is_empty());

    let result = get_multi_connection_view(&conn, &["P-001".to_string()], 10, 2)?;
    assert!(result.is_empty());
    Ok(())
}

#[test]
fn multi_connection_consecutive_pairs() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice")?;
    insert_person(&conn, "P-002", "Bob")?;
    insert_person(&conn, "P-003", "Carol")?;

    insert_relationship(&conn, "P-002", "father", "P-001")?;

    let ids = vec![
        "P-001".to_string(),
        "P-002".to_string(),
        "P-003".to_string(),
    ];
    let result = get_multi_connection_view(&conn, &ids, 10, 2)?;

    // Should produce 2 entries: (P-001, P-002) and (P-002, P-003)
    assert_eq!(result.len(), 2);

    // First pair should be connected
    assert!(result[0].found);
    // Second pair: no relationship
    assert!(!result[1].found);
    Ok(())
}
