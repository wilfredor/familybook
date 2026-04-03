use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::relationships::{
    create_relationship_typed, delete_relationship_pair, get_relationship,
    insert_relationship_fact, list_relationships_for, relationship_exists, upsert_relationship,
};
use familybook::domain::relationship::{
    RelationshipDraft, RelationshipFact, RelationshipFactType, RelationshipType,
};

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn insert_person(conn: &rusqlite::Connection, person_id: &str, gender: Option<&str>) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?1, ?2, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, gender],
    )?;
    Ok(())
}

// ── relationship_exists ───────────────────────────────────────────────────────

#[test]
fn relationship_exists_returns_false_when_absent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    assert!(!relationship_exists(&conn, "P-001", "spouses", "P-002")?);
    Ok(())
}

#[test]
fn relationship_exists_returns_true_after_insert() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    upsert_relationship(&conn, "P-001", "spouses", "P-002", "2024-01-01T00:00:00")?;

    assert!(relationship_exists(&conn, "P-001", "spouses", "P-002")?);
    Ok(())
}

// ── upsert_relationship ───────────────────────────────────────────────────────

#[test]
fn upsert_relationship_is_idempotent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    upsert_relationship(&conn, "P-001", "father", "P-002", "2024-01-01T00:00:00")?;
    upsert_relationship(&conn, "P-001", "father", "P-002", "2024-06-01T00:00:00")?;

    let rows = list_relationships_for(&conn, "P-001")?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].updated_at, "2024-06-01T00:00:00");
    Ok(())
}

// ── create_relationship_typed ─────────────────────────────────────────────────

#[test]
fn create_couple_inserts_symmetric_rows() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: "P-001".into(),
        person2_id: "P-002".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft)?;

    assert!(relationship_exists(&conn, "P-001", "spouses", "P-002")?);
    assert!(relationship_exists(&conn, "P-002", "spouses", "P-001")?);
    Ok(())
}

#[test]
fn create_parent_child_inserts_inverse_by_gender() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-DAD", Some("M"))?;
    insert_person(&conn, "P-CHILD", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::ParentChild,
        person1_id: "P-DAD".into(),
        person2_id: "P-CHILD".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft)?;

    // Direct: P-DAD has P-CHILD as children
    assert!(relationship_exists(&conn, "P-DAD", "children", "P-CHILD")?);
    // Inverse: P-CHILD has P-DAD as father (gender = M)
    assert!(relationship_exists(&conn, "P-CHILD", "father", "P-DAD")?);
    Ok(())
}

#[test]
fn create_parent_child_uses_mother_for_female_parent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-MOM", Some("F"))?;
    insert_person(&conn, "P-CHILD", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::ParentChild,
        person1_id: "P-MOM".into(),
        person2_id: "P-CHILD".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft)?;

    assert!(relationship_exists(&conn, "P-CHILD", "mother", "P-MOM")?);
    Ok(())
}

#[test]
fn create_parent_child_uses_parent_when_gender_unknown() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-PAR", None)?;
    insert_person(&conn, "P-CHILD", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::ParentChild,
        person1_id: "P-PAR".into(),
        person2_id: "P-CHILD".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft)?;

    assert!(relationship_exists(&conn, "P-CHILD", "parent", "P-PAR")?);
    Ok(())
}

#[test]
fn create_relationship_fails_for_missing_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: "P-001".into(),
        person2_id: "NOBODY".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    let result = create_relationship_typed(&conn, &draft);
    assert!(result.is_err());
    Ok(())
}

#[test]
fn create_relationship_fails_on_duplicate() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: "P-001".into(),
        person2_id: "P-002".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft.clone())?;
    let result = create_relationship_typed(&conn, &draft);
    assert!(result.is_err(), "duplicate relationship should fail");
    Ok(())
}

// ── insert_relationship_fact ──────────────────────────────────────────────────

#[test]
fn insert_relationship_fact_stores_marriage_date() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    upsert_relationship(&conn, "P-001", "spouses", "P-002", "2024-01-01T00:00:00")?;

    let fact = RelationshipFact {
        fact_type: RelationshipFactType::Marriage,
        date_original: Some("June 15, 1925".into()),
        date_normalized: None,
        date_qualifier: None,
        place_original: Some("Madrid".into()),
        place_normalized: None,
    };
    let id = insert_relationship_fact(&conn, "P-001", "spouses", "P-002", &fact)?;
    assert!(id > 0);

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM relationship_facts WHERE person_id = 'P-001' AND fact_type = 'marriage'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn create_relationship_typed_stores_facts() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: "P-001".into(),
        person2_id: "P-002".into(),
        facts: vec![RelationshipFact {
            fact_type: RelationshipFactType::Marriage,
            date_original: Some("1930".into()),
            date_normalized: None,
            date_qualifier: None,
            place_original: Some("Sevilla".into()),
            place_normalized: None,
        }],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft)?;

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM relationship_facts WHERE person_id = 'P-001'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(count, 1);
    Ok(())
}

// ── list_relationships_for ────────────────────────────────────────────────────

#[test]
fn list_relationships_for_returns_all_types() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-ROOT", None)?;
    insert_person(&conn, "P-FATHER", None)?;
    insert_person(&conn, "P-SPOUSE", None)?;
    insert_person(&conn, "P-CHILD", None)?;

    upsert_relationship(&conn, "P-ROOT", "father", "P-FATHER", "2024-01-01T00:00:00")?;
    upsert_relationship(
        &conn,
        "P-ROOT",
        "spouses",
        "P-SPOUSE",
        "2024-01-01T00:00:00",
    )?;
    upsert_relationship(
        &conn,
        "P-ROOT",
        "children",
        "P-CHILD",
        "2024-01-01T00:00:00",
    )?;

    let rows = list_relationships_for(&conn, "P-ROOT")?;
    assert_eq!(rows.len(), 3);

    let types: Vec<&str> = rows.iter().map(|r| r.relation_type.as_str()).collect();
    assert!(types.contains(&"father"));
    assert!(types.contains(&"spouses"));
    assert!(types.contains(&"children"));
    Ok(())
}

#[test]
fn list_relationships_for_returns_empty_for_new_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;

    let rows = list_relationships_for(&conn, "P-001")?;
    assert!(rows.is_empty());
    Ok(())
}

// ── get_relationship ──────────────────────────────────────────────────────────

#[test]
fn get_relationship_returns_some_when_exists() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    upsert_relationship(&conn, "P-001", "father", "P-002", "2024-01-01T00:00:00")?;

    let rel = get_relationship(&conn, "P-001", "father", "P-002")?;
    assert!(rel.is_some());
    let rel = rel.unwrap();
    assert_eq!(rel.person_id, "P-001");
    assert_eq!(rel.relation_type, "father");
    assert_eq!(rel.related_person_id, "P-002");
    Ok(())
}

#[test]
fn get_relationship_returns_none_when_absent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let rel = get_relationship(&conn, "P-001", "father", "P-002")?;
    assert!(rel.is_none());
    Ok(())
}

// ── delete_relationship_pair ──────────────────────────────────────────────────

#[test]
fn delete_relationship_pair_removes_spouse_symmetrically() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    upsert_relationship(&conn, "P-001", "spouses", "P-002", "2024-01-01T00:00:00")?;
    upsert_relationship(&conn, "P-002", "spouses", "P-001", "2024-01-01T00:00:00")?;

    delete_relationship_pair(&conn, "P-001", "spouses", "P-002")?;

    assert!(!relationship_exists(&conn, "P-001", "spouses", "P-002")?);
    assert!(!relationship_exists(&conn, "P-002", "spouses", "P-001")?);
    Ok(())
}

#[test]
fn delete_relationship_pair_removes_parent_child_and_inverse() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-DAD", Some("M"))?;
    insert_person(&conn, "P-CHILD", None)?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::ParentChild,
        person1_id: "P-DAD".into(),
        person2_id: "P-CHILD".into(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship_typed(&conn, &draft)?;

    // children row + father inverse row both exist
    assert!(relationship_exists(&conn, "P-DAD", "children", "P-CHILD")?);
    assert!(relationship_exists(&conn, "P-CHILD", "father", "P-DAD")?);

    delete_relationship_pair(&conn, "P-DAD", "children", "P-CHILD")?;

    assert!(!relationship_exists(&conn, "P-DAD", "children", "P-CHILD")?);
    assert!(!relationship_exists(&conn, "P-CHILD", "father", "P-DAD")?);
    Ok(())
}

#[test]
fn delete_relationship_pair_also_removes_facts() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", None)?;
    insert_person(&conn, "P-002", None)?;

    upsert_relationship(&conn, "P-001", "spouses", "P-002", "2024-01-01T00:00:00")?;
    insert_relationship_fact(
        &conn,
        "P-001",
        "spouses",
        "P-002",
        &RelationshipFact {
            fact_type: RelationshipFactType::Marriage,
            date_original: Some("1940".into()),
            date_normalized: None,
            date_qualifier: None,
            place_original: None,
            place_normalized: None,
        },
    )?;

    delete_relationship_pair(&conn, "P-001", "spouses", "P-002")?;

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM relationship_facts WHERE person_id = 'P-001'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(count, 0, "facts should be deleted with the relationship");
    Ok(())
}

#[test]
fn delete_relationship_pair_noop_when_absent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Should not error even if rows don't exist
    delete_relationship_pair(&conn, "GHOST", "spouses", "ALSO-GHOST")?;
    Ok(())
}
