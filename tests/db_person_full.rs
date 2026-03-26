use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::domain::person::{
    DateQualifier, ExternalPersonId, FactType, Gender, NormalizedDate, PersonDraft, PersonFact,
    PersonName,
};
use familybook::domain::relationship::{
    RelationshipDraft, RelationshipFact, RelationshipFactType, RelationshipType,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn open_test_db() -> rusqlite::Connection {
    let temp = tempdir().expect("tempdir");
    let path = temp.into_path().join("test.sqlite");
    let mut conn = db::open_connection(&path).expect("open_connection");
    db::ensure_schema(&mut conn).expect("ensure_schema");
    conn
}

fn minimal_draft(given: &str, surname: &str, gender: Gender) -> PersonDraft {
    let mut name = PersonName {
        given_name: Some(given.into()),
        surname: Some(surname.into()),
        ..Default::default()
    };
    name.compute_full_text();
    PersonDraft {
        living: false,
        gender,
        names: vec![name],
        ..Default::default()
    }
}

fn birth_fact(year: i32, place: Option<&str>) -> PersonFact {
    PersonFact {
        fact_type: FactType::Birth,
        date_original: Some(year.to_string()),
        date_normalized: Some(NormalizedDate::year_only(year)),
        date_qualifier: Some(DateQualifier::Exact),
        place_original: place.map(str::to_owned),
        place_normalized: place.map(str::to_owned),
        is_primary: true,
        ..Default::default()
    }
}

fn death_fact(year: i32) -> PersonFact {
    PersonFact {
        fact_type: FactType::Death,
        date_normalized: Some(NormalizedDate::year_only(year)),
        date_qualifier: Some(DateQualifier::About),
        is_primary: true,
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// create_person_full
// ---------------------------------------------------------------------------

#[test]
fn create_person_full_inserts_person_row() -> Result<()> {
    let conn = open_test_db();
    let draft = minimal_draft("María", "López", Gender::Female);

    let person_id = db::people::create_person_full(&conn, &draft)?;

    assert!(person_id.starts_with("GED-"), "ID format: {person_id}");

    let name: Option<String> = conn.query_row(
        "SELECT name FROM persons WHERE person_id = ?1",
        [&person_id],
        |row| row.get(0),
    )?;
    assert_eq!(name.as_deref(), Some("María López"));

    Ok(())
}

#[test]
fn create_person_full_stores_gender_and_living() -> Result<()> {
    let conn = open_test_db();
    let draft = PersonDraft {
        living: true,
        gender: Gender::Male,
        names: vec![PersonName {
            full_text: "Carlos Ruiz".into(),
            preferred: true,
            ..Default::default()
        }],
        ..Default::default()
    };

    let person_id = db::people::create_person_full(&conn, &draft)?;

    let gender: Option<String> = conn.query_row(
        "SELECT gender FROM persons WHERE person_id = ?1",
        [&person_id],
        |row| row.get(0),
    )?;
    assert_eq!(gender.as_deref(), Some("M"));

    Ok(())
}

#[test]
fn create_person_full_populates_birth_death_in_persons_row() -> Result<()> {
    let conn = open_test_db();
    let mut draft = minimal_draft("Juan", "García", Gender::Male);
    draft
        .facts
        .push(birth_fact(1935, Some("Guadalajara, Jalisco")));
    draft.facts.push(death_fact(1998));

    let person_id = db::people::create_person_full(&conn, &draft)?;

    let (birth_date, death_date, lifespan): (Option<String>, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT birth_date, death_date, lifespan FROM persons WHERE person_id = ?1",
            [&person_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;

    assert_eq!(birth_date.as_deref(), Some("1935"));
    assert_eq!(death_date.as_deref(), Some("1998"));
    assert_eq!(lifespan.as_deref(), Some("1935-1998"));

    Ok(())
}

#[test]
fn create_person_full_inserts_names_in_person_names() -> Result<()> {
    let conn = open_test_db();
    let draft = minimal_draft("Ana", "Martínez", Gender::Female);

    let person_id = db::people::create_person_full(&conn, &draft)?;

    let names = db::person_names::list_person_names(&conn, &person_id)?;
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].given_name.as_deref(), Some("Ana"));
    assert_eq!(names[0].surname.as_deref(), Some("Martínez"));
    assert!(names[0].preferred);

    Ok(())
}

#[test]
fn create_person_full_inserts_facts_in_person_facts_v2() -> Result<()> {
    let conn = open_test_db();
    let mut draft = minimal_draft("Pedro", "Sánchez", Gender::Male);
    draft.facts.push(birth_fact(1950, Some("Ciudad de México")));
    draft.facts.push(death_fact(2010));

    let person_id = db::people::create_person_full(&conn, &draft)?;

    let facts = db::person_facts_v2::list_person_facts(&conn, &person_id)?;
    assert_eq!(facts.len(), 2);
    assert_eq!(facts[0].fact_type, "birth");
    assert_eq!(facts[0].date_normalized.as_deref(), Some("1950"));
    assert_eq!(facts[0].place_original.as_deref(), Some("Ciudad de México"));

    Ok(())
}

#[test]
fn create_person_full_inserts_notes() -> Result<()> {
    let conn = open_test_db();
    let mut draft = minimal_draft("Rosa", "Flores", Gender::Female);
    draft.notes.push("Mencionada en carta de 1980.".into());

    let person_id = db::people::create_person_full(&conn, &draft)?;

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM person_notes WHERE person_id = ?1",
        [&person_id],
        |row| row.get(0),
    )?;
    assert_eq!(count, 1);

    Ok(())
}

#[test]
fn create_person_full_not_stub_after_creation() -> Result<()> {
    let conn = open_test_db();
    let draft = minimal_draft("Luis", "Herrera", Gender::Male);

    let person_id = db::people::create_person_full(&conn, &draft)?;

    let is_stub: i64 = conn.query_row(
        "SELECT CASE WHEN last_fetched_at IS NULL THEN 1 ELSE 0 END
         FROM person_sync_state WHERE person_id = ?1",
        [&person_id],
        |row| row.get(0),
    )?;
    assert_eq!(is_stub, 0, "persona recién creada no debe ser stub");

    Ok(())
}

// ---------------------------------------------------------------------------
// external_ids
// ---------------------------------------------------------------------------

#[test]
fn upsert_and_get_external_id_round_trip() -> Result<()> {
    let conn = open_test_db();
    let draft = minimal_draft("Elena", "Ríos", Gender::Female);
    let person_id = db::people::create_person_full(&conn, &draft)?;

    let ext = ExternalPersonId {
        source_system: "familysearch".into(),
        external_id: "FS-ABCD-1234".into(),
    };
    db::external_ids::upsert_external_id(&conn, &person_id, &ext)?;

    let retrieved = db::external_ids::get_external_id(&conn, &person_id, "familysearch")?;
    assert_eq!(retrieved.as_deref(), Some("FS-ABCD-1234"));

    Ok(())
}

#[test]
fn upsert_external_id_updates_on_conflict() -> Result<()> {
    let conn = open_test_db();
    let draft = minimal_draft("Tomás", "Vega", Gender::Male);
    let person_id = db::people::create_person_full(&conn, &draft)?;

    db::external_ids::upsert_external_id(
        &conn,
        &person_id,
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-OLD".into(),
        },
    )?;
    db::external_ids::upsert_external_id(
        &conn,
        &person_id,
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-NEW".into(),
        },
    )?;

    let retrieved = db::external_ids::get_external_id(&conn, &person_id, "familysearch")?;
    assert_eq!(retrieved.as_deref(), Some("FS-NEW"));

    Ok(())
}

#[test]
fn find_person_by_external_id_returns_correct_person() -> Result<()> {
    let conn = open_test_db();
    let draft = minimal_draft("Carmen", "Delgado", Gender::Female);
    let person_id = db::people::create_person_full(&conn, &draft)?;

    db::external_ids::upsert_external_id(
        &conn,
        &person_id,
        &ExternalPersonId {
            source_system: "ancestry".into(),
            external_id: "ANC-XYZ".into(),
        },
    )?;

    let found = db::external_ids::find_person_by_external_id(&conn, "ancestry", "ANC-XYZ")?;
    assert_eq!(found.as_deref(), Some(person_id.as_str()));

    Ok(())
}

// ---------------------------------------------------------------------------
// relationships
// ---------------------------------------------------------------------------

#[test]
fn create_relationship_typed_couple_creates_symmetric_rows() -> Result<()> {
    let conn = open_test_db();
    let id1 = db::people::create_person_full(&conn, &minimal_draft("Hombre", "Uno", Gender::Male))?;
    let id2 =
        db::people::create_person_full(&conn, &minimal_draft("Mujer", "Dos", Gender::Female))?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: id1.clone(),
        person2_id: id2.clone(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    db::relationships::create_relationship_typed(&conn, &draft)?;

    assert!(db::relationships::relationship_exists(
        &conn, &id1, "spouses", &id2
    )?);
    assert!(db::relationships::relationship_exists(
        &conn, &id2, "spouses", &id1
    )?);

    Ok(())
}

#[test]
fn create_relationship_typed_parent_child_creates_inverse_parent_row() -> Result<()> {
    let conn = open_test_db();
    let parent_id =
        db::people::create_person_full(&conn, &minimal_draft("Padre", "García", Gender::Male))?;
    let child_id =
        db::people::create_person_full(&conn, &minimal_draft("Hijo", "García", Gender::Male))?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::ParentChild,
        person1_id: parent_id.clone(),
        person2_id: child_id.clone(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    db::relationships::create_relationship_typed(&conn, &draft)?;

    // Directa: parent -> children (tipo "children" desde la perspectiva del padre)
    assert!(db::relationships::relationship_exists(
        &conn, &parent_id, "children", &child_id
    )?);
    // Inversa: child → parent; padre tiene Gender::Male ("M") → tipo preciso "father"
    assert!(db::relationships::relationship_exists(
        &conn, &child_id, "father", &parent_id
    )?);

    Ok(())
}

#[test]
fn create_duplicate_relationship_returns_error() -> Result<()> {
    let conn = open_test_db();
    let id1 = db::people::create_person_full(&conn, &minimal_draft("A", "B", Gender::Unknown))?;
    let id2 = db::people::create_person_full(&conn, &minimal_draft("C", "D", Gender::Unknown))?;

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: id1.clone(),
        person2_id: id2.clone(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    db::relationships::create_relationship_typed(&conn, &draft)?;

    let result = db::relationships::create_relationship_typed(&conn, &draft);
    assert!(result.is_err(), "debería rechazar relación duplicada");

    Ok(())
}

#[test]
fn create_relationship_with_marriage_fact_stores_fact_row() -> Result<()> {
    let conn = open_test_db();
    let id1 =
        db::people::create_person_full(&conn, &minimal_draft("Esposo", "Test", Gender::Male))?;
    let id2 =
        db::people::create_person_full(&conn, &minimal_draft("Esposa", "Test", Gender::Female))?;

    let marriage = RelationshipFact {
        fact_type: RelationshipFactType::Marriage,
        date_original: Some("15 junio 1960".into()),
        date_normalized: Some(NormalizedDate::full(1960, 6, 15)),
        date_qualifier: Some(DateQualifier::Exact),
        place_original: Some("Guadalajara, Jalisco".into()),
        place_normalized: Some("Guadalajara, Jalisco, México".into()),
    };

    let draft = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: id1.clone(),
        person2_id: id2.clone(),
        facts: vec![marriage],
        notes: vec![],
        source_keys: vec![],
    };
    db::relationships::create_relationship_typed(&conn, &draft)?;

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM relationship_facts WHERE person_id = ?1 AND fact_type = 'marriage'",
        [&id1],
        |row| row.get(0),
    )?;
    assert_eq!(count, 1);

    Ok(())
}

// ---------------------------------------------------------------------------
// find_name_candidates
// ---------------------------------------------------------------------------

#[test]
fn find_name_candidates_returns_matching_persons() -> Result<()> {
    let conn = open_test_db();
    db::people::create_person_full(&conn, &minimal_draft("Juan", "Pérez", Gender::Male))?;
    db::people::create_person_full(&conn, &minimal_draft("Juana", "Pérez", Gender::Female))?;
    db::people::create_person_full(&conn, &minimal_draft("Carlos", "García", Gender::Male))?;

    let candidates = db::people::find_name_candidates(&conn, Some("Juan"), Some("Pérez"), 50)?;
    assert!(
        candidates
            .iter()
            .any(|c| c.full_name.as_deref() == Some("Juan Pérez")),
        "debería incluir 'Juan Pérez'"
    );

    Ok(())
}

#[test]
fn find_name_candidates_with_no_terms_returns_empty() -> Result<()> {
    let conn = open_test_db();
    db::people::create_person_full(&conn, &minimal_draft("Ana", "López", Gender::Female))?;

    let candidates = db::people::find_name_candidates(&conn, None, None, 50)?;
    assert!(candidates.is_empty());

    Ok(())
}
