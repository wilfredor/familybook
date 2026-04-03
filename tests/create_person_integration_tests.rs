use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::domain::dto::{AddPersonContext, CreatePersonRequest};
use familybook::domain::person::{
    ExternalPersonId, FactType, Gender, NormalizedDate, PersonDraft, PersonFact, PersonName,
};
use familybook::domain::relationship::{RelationshipDraft, RelationshipType};
use familybook::use_cases::{attach_source, create_person, create_relationship, find_duplicates};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn open_test_db() -> rusqlite::Connection {
    let path = tempdir().expect("tempdir").keep().join("test.sqlite");
    let mut conn = db::open_connection(&path).expect("open_connection");
    db::ensure_schema(&mut conn).expect("ensure_schema");
    conn
}

fn name(given: &str, surname: &str) -> PersonName {
    let mut n = PersonName {
        given_name: Some(given.into()),
        surname: Some(surname.into()),
        preferred: true,
        ..Default::default()
    };
    n.compute_full_text();
    n
}

fn birth(year: i32) -> PersonFact {
    PersonFact {
        fact_type: FactType::Birth,
        date_normalized: Some(NormalizedDate::year_only(year)),
        is_primary: true,
        ..Default::default()
    }
}

fn draft(given: &str, surname: &str, gender: Gender, year: Option<i32>) -> PersonDraft {
    let mut d = PersonDraft {
        living: false,
        gender,
        names: vec![name(given, surname)],
        ..Default::default()
    };
    if let Some(y) = year {
        d.facts.push(birth(y));
    }
    d
}

fn standalone_request(d: PersonDraft) -> CreatePersonRequest {
    CreatePersonRequest {
        draft: d,
        context: AddPersonContext::Standalone,
        override_duplicate_ids: vec![],
    }
}

// ---------------------------------------------------------------------------
// create_person_in_tree — flujos básicos
// ---------------------------------------------------------------------------

#[test]
fn create_standalone_person_succeeds() -> Result<()> {
    let conn = open_test_db();
    let req = standalone_request(draft("Ana", "Torres", Gender::Female, Some(1960)));
    let resp = create_person::create_person_in_tree(&conn, req)?;

    assert!(resp.person_id.starts_with("GED-"));
    assert!(!resp.relationship_created);
    Ok(())
}

#[test]
fn create_person_as_spouse_creates_relationship() -> Result<()> {
    let conn = open_test_db();

    // Crear cónyuge existente
    let spouse_id = db::people::create_person_full(
        &conn,
        &draft("María", "López", Gender::Female, Some(1938)),
    )?;

    let req = CreatePersonRequest {
        draft: draft("Juan", "García", Gender::Male, Some(1935)),
        context: AddPersonContext::AsSpouseOf {
            person_id: spouse_id.clone(),
            person_name: "María López".into(),
        },
        override_duplicate_ids: vec![],
    };
    let resp = create_person::create_person_in_tree(&conn, req)?;

    assert!(resp.relationship_created);
    assert!(db::relationships::relationship_exists(
        &conn,
        &resp.person_id,
        "spouses",
        &spouse_id
    )?);
    Ok(())
}

#[test]
fn create_person_as_child_of_creates_parent_child_relationship() -> Result<()> {
    let conn = open_test_db();

    let parent_id =
        db::people::create_person_full(&conn, &draft("Pedro", "Ruiz", Gender::Male, Some(1910)))?;

    let req = CreatePersonRequest {
        draft: draft("Carlos", "Ruiz", Gender::Male, Some(1940)),
        context: AddPersonContext::AsChildOf {
            parent_id: parent_id.clone(),
            parent_name: "Pedro Ruiz".into(),
        },
        override_duplicate_ids: vec![],
    };
    let resp = create_person::create_person_in_tree(&conn, req)?;

    assert!(resp.relationship_created);
    // El padre tiene al hijo como "children"
    assert!(db::relationships::relationship_exists(
        &conn,
        &parent_id,
        "children",
        &resp.person_id
    )?);
    // El hijo tiene al padre como "father" (padre con Gender::Male → "M" → tipo preciso)
    assert!(db::relationships::relationship_exists(
        &conn,
        &resp.person_id,
        "father",
        &parent_id
    )?);
    Ok(())
}

#[test]
fn create_person_as_parent_of_creates_correct_relationship() -> Result<()> {
    let conn = open_test_db();

    let child_id =
        db::people::create_person_full(&conn, &draft("Laura", "Vega", Gender::Female, Some(1970)))?;

    let req = CreatePersonRequest {
        draft: draft("Elena", "Vega", Gender::Female, Some(1945)),
        context: AddPersonContext::AsParentOf {
            child_id: child_id.clone(),
            child_name: "Laura Vega".into(),
        },
        override_duplicate_ids: vec![],
    };
    let resp = create_person::create_person_in_tree(&conn, req)?;

    assert!(resp.relationship_created);
    assert!(db::relationships::relationship_exists(
        &conn,
        &resp.person_id,
        "children",
        &child_id
    )?);
    Ok(())
}

#[test]
fn create_person_with_external_id_stores_it() -> Result<()> {
    let conn = open_test_db();
    let mut d = draft("Rosa", "Mendoza", Gender::Female, Some(1955));
    d.external_id = Some(ExternalPersonId {
        source_system: "familysearch".into(),
        external_id: "FS-TEST-9999".into(),
    });

    let req = standalone_request(d);
    let resp = create_person::create_person_in_tree(&conn, req)?;

    let stored = db::external_ids::get_external_id(&conn, &resp.person_id, "familysearch")?;
    assert_eq!(stored.as_deref(), Some("FS-TEST-9999"));
    Ok(())
}

// ---------------------------------------------------------------------------
// Validación bloqueante
// ---------------------------------------------------------------------------

#[test]
fn create_person_with_no_names_fails() {
    let conn = open_test_db();
    let req = standalone_request(PersonDraft::default());
    let result = create_person::create_person_in_tree(&conn, req);
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("validation failed")
    );
}

#[test]
fn create_living_person_with_death_fact_fails() {
    let conn = open_test_db();
    let mut d = draft("Vivo", "Test", Gender::Unknown, None);
    d.living = true;
    d.facts.push(PersonFact {
        fact_type: FactType::Death,
        date_normalized: Some(NormalizedDate::year_only(2020)),
        ..Default::default()
    });
    let result = create_person::create_person_in_tree(&conn, standalone_request(d));
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------
// Detección de duplicados
// ---------------------------------------------------------------------------

#[test]
fn create_person_blocked_on_probable_duplicate() -> Result<()> {
    let conn = open_test_db();

    // Sembrar persona existente
    db::people::create_person_full(&conn, &draft("Juan", "Pérez", Gender::Male, Some(1935)))?;

    // Intentar crear la misma persona sin override
    let req = standalone_request(draft("Juan", "Pérez", Gender::Male, Some(1935)));
    let result = create_person::create_person_in_tree(&conn, req);

    assert!(result.is_err(), "debería bloquearse por duplicado probable");
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("probable duplicate")
    );
    Ok(())
}

#[test]
fn create_person_with_override_bypasses_duplicate_block() -> Result<()> {
    let conn = open_test_db();

    let existing_id =
        db::people::create_person_full(&conn, &draft("Juan", "Pérez", Gender::Male, Some(1935)))?;

    // Mismo draft pero con override
    let req = CreatePersonRequest {
        draft: draft("Juan", "Pérez", Gender::Male, Some(1935)),
        context: AddPersonContext::Standalone,
        override_duplicate_ids: vec![existing_id],
    };
    let result = create_person::create_person_in_tree(&conn, req);

    assert!(result.is_ok(), "override debería permitir la creación");
    Ok(())
}

#[test]
fn find_duplicates_returns_probable_for_exact_match() -> Result<()> {
    let conn = open_test_db();
    db::people::create_person_full(&conn, &draft("Ana", "García", Gender::Female, Some(1960)))?;

    let req = familybook::domain::dto::FindDuplicatesRequest {
        given_name: Some("Ana".into()),
        surname: Some("García".into()),
        gender: Some(Gender::Female),
        birth_year: Some(1960),
        birth_place: None,
        context_person_id: None,
    };
    let candidates = find_duplicates::find_potential_duplicates(&conn, &req)?;

    assert!(
        !candidates.is_empty(),
        "debería encontrar al menos una coincidencia"
    );
    assert_eq!(
        candidates[0].confidence,
        familybook::domain::dto::DuplicateConfidence::ProbableDuplicate
    );
    Ok(())
}

#[test]
fn find_duplicates_returns_empty_for_unrelated_name() -> Result<()> {
    let conn = open_test_db();
    db::people::create_person_full(
        &conn,
        &draft("Zulema", "Quispe", Gender::Female, Some(1980)),
    )?;

    let req = familybook::domain::dto::FindDuplicatesRequest {
        given_name: Some("Carlos".into()),
        surname: Some("García".into()),
        gender: Some(Gender::Male),
        birth_year: Some(1950),
        birth_place: None,
        context_person_id: None,
    };
    let candidates = find_duplicates::find_potential_duplicates(&conn, &req)?;
    assert!(candidates.is_empty());
    Ok(())
}

// ---------------------------------------------------------------------------
// create_relationship (caso de uso independiente)
// ---------------------------------------------------------------------------

#[test]
fn create_relationship_use_case_works() -> Result<()> {
    let conn = open_test_db();
    let id1 = db::people::create_person_full(&conn, &draft("A", "B", Gender::Male, None))?;
    let id2 = db::people::create_person_full(&conn, &draft("C", "D", Gender::Female, None))?;

    let rel = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: id1.clone(),
        person2_id: id2.clone(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };
    create_relationship::create_relationship(&conn, &rel)?;

    assert!(db::relationships::relationship_exists(
        &conn, &id1, "spouses", &id2
    )?);
    Ok(())
}

#[test]
fn create_relationship_fails_with_clear_error_for_missing_person() {
    let conn = open_test_db();
    let existing_id = db::people::create_person_full(&conn, &draft("A", "B", Gender::Male, None))
        .expect("seed person");

    let rel = RelationshipDraft {
        relationship_type: RelationshipType::Couple,
        person1_id: existing_id,
        person2_id: "GED-4044040".to_string(),
        facts: vec![],
        notes: vec![],
        source_keys: vec![],
    };

    let err = create_relationship::create_relationship(&conn, &rel)
        .expect_err("missing person should fail");

    assert!(format!("{err:#}").contains("does not exist"));
}

// ---------------------------------------------------------------------------
// attach_source
// ---------------------------------------------------------------------------

#[test]
fn attach_source_is_idempotent() -> Result<()> {
    let conn = open_test_db();
    let person_id =
        db::people::create_person_full(&conn, &draft("Marcos", "León", Gender::Male, None))?;

    // Insertar una fuente manualmente
    let now = "2024-01-01T00:00:00";
    conn.execute(
        "INSERT INTO person_sources (person_id, source_key, raw_json, updated_at)
         VALUES (?1, 'SRC-001', '{}', ?2)",
        rusqlite::params![person_id, now],
    )?;

    // Primera llamada: adjunta
    attach_source::attach_source(&conn, &person_id, "SRC-001")?;
    // Segunda llamada: idempotente, no falla
    attach_source::attach_source(&conn, &person_id, "SRC-001")?;

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM person_sources WHERE person_id = ?1 AND source_key = 'SRC-001'",
        [&person_id],
        |row| row.get(0),
    )?;
    assert_eq!(count, 1, "no debería haber duplicado de fuente");
    Ok(())
}

#[test]
fn attach_source_to_unknown_person_fails() {
    let conn = open_test_db();
    let result = attach_source::attach_source(&conn, "GED-9999999", "SRC-X");
    assert!(result.is_err());
}
