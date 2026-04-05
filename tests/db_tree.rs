use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::tree::{get_pedigree, get_tree_family};
use familybook::gedcom::importer::import_gedcom;
use familybook::gedcom::parser::{GedcomFamily, GedcomIndividual};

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
         VALUES (?1, ?2, NULL, ?3, ?4, NULL, ?5, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, name, lifespan, birth_date, death_date],
    )?;
    Ok(())
}

#[test]
fn get_tree_family_returns_none_for_missing_root() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    assert!(get_tree_family(&conn, "UNKNOWN")?.is_none());
    Ok(())
}

#[test]
fn get_tree_family_builds_fixed_levels_and_normalizes_relationships() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(
        &conn,
        "P-ROOT",
        "Root Person",
        Some("1900-1980"),
        Some("1900-01-01"),
        Some("1980-01-01"),
    )?;
    insert_person(
        &conn,
        "P-FATHER",
        "Father Person",
        Some("1870-1940"),
        Some("1870-01-01"),
        Some("1940-01-01"),
    )?;
    insert_person(
        &conn,
        "P-MOTHER",
        "Mother Person",
        Some("1875-1955"),
        Some("1875-01-01"),
        Some("1955-01-01"),
    )?;
    insert_person(
        &conn,
        "P-SPOUSE",
        "Spouse Person",
        Some("1905-1990"),
        Some("1905-01-01"),
        Some("1990-01-01"),
    )?;
    insert_person(
        &conn,
        "P-CHILD",
        "Child Person",
        Some("1930-2010"),
        Some("1930-01-01"),
        Some("2010-01-01"),
    )?;

    conn.execute(
        "INSERT INTO person_sync_state(person_id, last_fetched_at)
         VALUES ('P-ROOT', '2024-06-01T12:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO media_items(media_key, person_id, media_role, local_path, status, updated_at)
         VALUES ('mk-root', 'P-ROOT', 'portrait', '/tmp/P-ROOT.jpg', 'downloaded', '2024-01-01T00:00:00')",
        [],
    )?;

    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-ROOT', 'mother', 'P-MOTHER', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-ROOT', 'father', 'P-FATHER', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-ROOT', 'spouse', 'P-SPOUSE', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-ROOT', 'children', 'P-CHILD', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;

    let tree = get_tree_family(&conn, "P-ROOT")?.expect("root should exist");

    assert_eq!(tree.root_person_id, "P-ROOT");
    assert_eq!(tree.root.name.as_deref(), Some("Root Person"));
    assert_eq!(tree.root.is_stub, 0);
    // tree.rs returns the raw local_path so GPUI can load the file directly
    assert_eq!(tree.root.portrait_url.as_deref(), Some("/tmp/P-ROOT.jpg"));

    assert_eq!(tree.levels.len(), 4);
    assert_eq!(tree.levels[0].label, "Parents");
    assert_eq!(tree.levels[1].label, "Selected");
    assert_eq!(tree.levels[2].label, "Spouses");
    assert_eq!(tree.levels[3].label, "Children");

    let parent_ids: Vec<_> = tree.levels[0]
        .nodes
        .iter()
        .map(|person| person.person_id.as_str())
        .collect();
    assert_eq!(parent_ids, vec!["P-FATHER", "P-MOTHER"]);
    assert_eq!(tree.levels[1].nodes[0].person_id, "P-ROOT");
    assert_eq!(tree.levels[2].nodes[0].person_id, "P-SPOUSE");
    assert_eq!(tree.levels[3].nodes[0].person_id, "P-CHILD");

    Ok(())
}

#[test]
fn get_pedigree_skips_missing_slots_and_compacts_indices() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    insert_person(
        &conn,
        "P-ROOT",
        "Root Person",
        Some("1900-1980"),
        Some("1900-01-01"),
        Some("1980-01-01"),
    )?;
    insert_person(
        &conn,
        "P-FATHER",
        "Father Person",
        Some("1870-1940"),
        Some("1870-01-01"),
        Some("1940-01-01"),
    )?;
    insert_person(
        &conn,
        "P-GF",
        "Grandfather",
        Some("1840-1910"),
        Some("1840-01-01"),
        Some("1910-01-01"),
    )?;
    insert_person(
        &conn,
        "P-GM",
        "Grandmother",
        Some("1845-1915"),
        Some("1845-01-01"),
        Some("1915-01-01"),
    )?;

    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-ROOT', 'father', 'P-FATHER', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-ROOT', 'mother', 'P-MISSING', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-FATHER', 'father', 'P-GF', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at)
         VALUES ('P-FATHER', 'mother', 'P-GM', '{}', NULL, '2024-01-01T00:00:00')",
        [],
    )?;

    let tree = get_pedigree(&conn, "P-ROOT", 3)?.expect("root should exist");

    assert_eq!(tree.root_person_id, "P-ROOT");
    assert_eq!(tree.generations, 3);
    assert_eq!(tree.levels.len(), 3);

    assert_eq!(tree.levels[0].nodes.len(), 1);
    assert_eq!(tree.levels[0].nodes[0].slot, 1);
    assert_eq!(tree.levels[0].nodes[0].index, 0);
    assert_eq!(tree.levels[0].nodes[0].person_id, "P-ROOT");

    assert_eq!(tree.levels[1].nodes.len(), 1);
    assert_eq!(tree.levels[1].nodes[0].slot, 2);
    assert_eq!(tree.levels[1].nodes[0].index, 0);
    assert_eq!(tree.levels[1].nodes[0].person_id, "P-FATHER");

    assert_eq!(tree.levels[2].nodes.len(), 2);
    assert_eq!(tree.levels[2].nodes[0].slot, 4);
    assert_eq!(tree.levels[2].nodes[0].index, 0);
    assert_eq!(tree.levels[2].nodes[1].slot, 5);
    assert_eq!(tree.levels[2].nodes[1].index, 1);

    let edges: Vec<_> = tree.edges.iter().map(|edge| (edge.from, edge.to)).collect();
    assert_eq!(edges, vec![(2, 1), (4, 2), (5, 2)]);

    Ok(())
}

#[test]
fn gedcom_imported_people_render_with_names_in_tree() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    let individuals = vec![GedcomIndividual {
        xref: "@I1@".to_string(),
        name: Some("Ana /Pérez/".to_string()),
        sex: Some("F".to_string()),
        birth_date: Some("1900".to_string()),
        birth_place: None,
        death_date: None,
        death_place: None,
        famc: Vec::new(),
        fams: Vec::new(),
        fsid: None,
        media: Vec::new(),
        custom_tags: Vec::new(),
    }];
    let families: Vec<GedcomFamily> = Vec::new();

    let report = import_gedcom(&conn, &individuals, &families)?;
    assert_eq!(report.created, 1);

    let root_id: String = conn.query_row(
        "SELECT person_id FROM persons ORDER BY person_id LIMIT 1",
        [],
        |row| row.get(0),
    )?;
    let tree = get_tree_family(&conn, &root_id)?.expect("root should exist after GEDCOM import");

    assert_eq!(tree.root.name.as_deref(), Some("Ana Pérez"));
    assert_eq!(tree.root.is_stub, 0);

    let last_fetched_at: Option<String> = conn.query_row(
        "SELECT last_fetched_at FROM person_sync_state WHERE person_id = ?1",
        [&root_id],
        |row| row.get(0),
    )?;
    assert!(last_fetched_at.is_some());

    Ok(())
}
