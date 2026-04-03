use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::dna_snp_annotations::{count_annotations, get_annotation, upsert_batch};
use familybook::db::external_ids::{
    find_person_by_external_id, get_external_id, list_external_ids, upsert_external_id,
};
use familybook::db::person_facts_v2::{get_primary_fact, insert_person_fact, list_person_facts};
use familybook::db::person_names::{
    clear_preferred_names, get_preferred_name, insert_person_name, list_person_names,
};
use familybook::domain::person::{ExternalPersonId, FactType, NameType, PersonFact, PersonName};
use familybook::sync::snp_download::SnpAnnotation;

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn insert_person(conn: &rusqlite::Connection, person_id: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?1, NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        [person_id],
    )?;
    Ok(())
}

// ── external_ids ──────────────────────────────────────────────────────────────

#[test]
fn external_id_upsert_and_retrieve() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let ext = ExternalPersonId {
        source_system: "familysearch".into(),
        external_id: "FS-123".into(),
    };
    upsert_external_id(&conn, "P-001", &ext)?;

    let result = get_external_id(&conn, "P-001", "familysearch")?;
    assert_eq!(result.as_deref(), Some("FS-123"));
    Ok(())
}

#[test]
fn external_id_get_returns_none_for_missing() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let result = get_external_id(&conn, "NOBODY", "familysearch")?;
    assert!(result.is_none());
    Ok(())
}

#[test]
fn external_id_upsert_updates_existing() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    upsert_external_id(
        &conn,
        "P-001",
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-OLD".into(),
        },
    )?;
    upsert_external_id(
        &conn,
        "P-001",
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-NEW".into(),
        },
    )?;

    let result = get_external_id(&conn, "P-001", "familysearch")?;
    assert_eq!(result.as_deref(), Some("FS-NEW"));
    Ok(())
}

#[test]
fn external_id_list_all_for_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    upsert_external_id(
        &conn,
        "P-001",
        &ExternalPersonId {
            source_system: "ancestry".into(),
            external_id: "ANC-001".into(),
        },
    )?;
    upsert_external_id(
        &conn,
        "P-001",
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-001".into(),
        },
    )?;

    let ids = list_external_ids(&conn, "P-001")?;
    assert_eq!(ids.len(), 2);
    // ordered by source_system
    assert_eq!(ids[0].source_system, "ancestry");
    assert_eq!(ids[1].source_system, "familysearch");
    Ok(())
}

#[test]
fn find_person_by_external_id_returns_correct_local_id() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    insert_person(&conn, "P-002")?;

    upsert_external_id(
        &conn,
        "P-001",
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-ALICE".into(),
        },
    )?;
    upsert_external_id(
        &conn,
        "P-002",
        &ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: "FS-BOB".into(),
        },
    )?;

    let found = find_person_by_external_id(&conn, "familysearch", "FS-BOB")?;
    assert_eq!(found.as_deref(), Some("P-002"));

    let not_found = find_person_by_external_id(&conn, "familysearch", "FS-UNKNOWN")?;
    assert!(not_found.is_none());
    Ok(())
}

// ── person_names ──────────────────────────────────────────────────────────────

#[test]
fn person_names_insert_and_list() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let name = PersonName {
        name_type: NameType::Birth,
        preferred: true,
        full_text: "Juan García".into(),
        given_name: Some("Juan".into()),
        surname: Some("García".into()),
        prefix: None,
        suffix: None,
        language: Some("es".into()),
    };
    insert_person_name(&conn, "P-001", &name)?;

    let rows = list_person_names(&conn, "P-001")?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].full_text, "Juan García");
    assert_eq!(rows[0].given_name.as_deref(), Some("Juan"));
    assert_eq!(rows[0].surname.as_deref(), Some("García"));
    assert!(rows[0].preferred);
    assert_eq!(rows[0].language.as_deref(), Some("es"));
    Ok(())
}

#[test]
fn person_names_get_preferred_returns_preferred() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    insert_person_name(
        &conn,
        "P-001",
        &PersonName {
            preferred: false,
            full_text: "Juan García Alias".into(),
            name_type: NameType::Aka,
            ..Default::default()
        },
    )?;
    insert_person_name(
        &conn,
        "P-001",
        &PersonName {
            preferred: true,
            full_text: "Juan García".into(),
            name_type: NameType::Birth,
            ..Default::default()
        },
    )?;

    let preferred = get_preferred_name(&conn, "P-001")?.expect("should have preferred name");
    assert_eq!(preferred.full_text, "Juan García");
    assert!(preferred.preferred);
    Ok(())
}

#[test]
fn person_names_get_preferred_returns_none_when_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let preferred = get_preferred_name(&conn, "P-001")?;
    assert!(preferred.is_none());
    Ok(())
}

#[test]
fn person_names_clear_preferred_demotes_all() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    insert_person_name(
        &conn,
        "P-001",
        &PersonName {
            preferred: true,
            full_text: "Juan García".into(),
            ..Default::default()
        },
    )?;
    insert_person_name(
        &conn,
        "P-001",
        &PersonName {
            preferred: true,
            full_text: "John Garcia".into(),
            name_type: NameType::Aka,
            ..Default::default()
        },
    )?;

    clear_preferred_names(&conn, "P-001")?;

    let preferred = get_preferred_name(&conn, "P-001")?;
    assert!(
        preferred.is_none(),
        "no name should be preferred after clear"
    );
    Ok(())
}

#[test]
fn person_names_list_preferred_comes_first() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    insert_person_name(
        &conn,
        "P-001",
        &PersonName {
            preferred: false,
            full_text: "Alias Name".into(),
            name_type: NameType::Aka,
            ..Default::default()
        },
    )?;
    insert_person_name(
        &conn,
        "P-001",
        &PersonName {
            preferred: true,
            full_text: "Birth Name".into(),
            name_type: NameType::Birth,
            ..Default::default()
        },
    )?;

    let rows = list_person_names(&conn, "P-001")?;
    assert_eq!(rows[0].full_text, "Birth Name");
    assert_eq!(rows[1].full_text, "Alias Name");
    Ok(())
}

// ── person_facts_v2 ───────────────────────────────────────────────────────────

#[test]
fn person_facts_v2_insert_and_list() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let fact = PersonFact {
        fact_type: FactType::Birth,
        date_original: Some("1900-01-15".into()),
        date_normalized: None,
        date_qualifier: None,
        place_original: Some("Sevilla".into()),
        place_normalized: None,
        value: None,
        is_primary: true,
    };
    insert_person_fact(&conn, "P-001", &fact, 0)?;

    let rows = list_person_facts(&conn, "P-001")?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].fact_type, "birth");
    assert_eq!(rows[0].date_original.as_deref(), Some("1900-01-15"));
    assert_eq!(rows[0].place_original.as_deref(), Some("Sevilla"));
    assert!(rows[0].is_primary);
    Ok(())
}

#[test]
fn person_facts_v2_list_ordered_by_sort_order() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    insert_person_fact(
        &conn,
        "P-001",
        &PersonFact {
            fact_type: FactType::Death,
            date_original: Some("1980-06-01".into()),
            ..Default::default()
        },
        10,
    )?;
    insert_person_fact(
        &conn,
        "P-001",
        &PersonFact {
            fact_type: FactType::Birth,
            date_original: Some("1900-01-01".into()),
            ..Default::default()
        },
        0,
    )?;

    let rows = list_person_facts(&conn, "P-001")?;
    assert_eq!(rows[0].fact_type, "birth");
    assert_eq!(rows[1].fact_type, "death");
    Ok(())
}

#[test]
fn person_facts_v2_get_primary_fact_returns_correct_type() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    insert_person_fact(
        &conn,
        "P-001",
        &PersonFact {
            fact_type: FactType::Birth,
            date_original: Some("1900-01-01".into()),
            place_original: Some("Madrid".into()),
            is_primary: true,
            ..Default::default()
        },
        0,
    )?;
    insert_person_fact(
        &conn,
        "P-001",
        &PersonFact {
            fact_type: FactType::Residence,
            date_original: Some("1920-05-01".into()),
            ..Default::default()
        },
        1,
    )?;

    let birth = get_primary_fact(&conn, "P-001", "birth")?.expect("should find birth fact");
    assert_eq!(birth.fact_type, "birth");
    assert_eq!(birth.place_original.as_deref(), Some("Madrid"));

    let missing = get_primary_fact(&conn, "P-001", "marriage")?;
    assert!(missing.is_none());
    Ok(())
}

#[test]
fn person_facts_v2_custom_type_roundtrips() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    insert_person_fact(
        &conn,
        "P-001",
        &PersonFact {
            fact_type: FactType::Custom("military_service".into()),
            date_original: Some("1918".into()),
            value: Some("Infantry, 1st Division".into()),
            ..Default::default()
        },
        0,
    )?;

    let rows = list_person_facts(&conn, "P-001")?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].fact_type, "military_service");
    assert_eq!(rows[0].value.as_deref(), Some("Infantry, 1st Division"));
    Ok(())
}

#[test]
fn person_facts_v2_empty_list_for_new_person() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let rows = list_person_facts(&conn, "P-001")?;
    assert!(rows.is_empty());
    Ok(())
}

// ── dna_snp_annotations ───────────────────────────────────────────────────────

#[test]
fn snp_annotations_upsert_batch_and_retrieve() -> Result<()> {
    let (_tmp, mut conn) = setup_db()?;

    let items = vec![
        SnpAnnotation {
            rsid: "rs1234567".into(),
            gene: Some("BRCA1".into()),
            consequence: Some("missense_variant".into()),
            maf: Some(0.05),
            minor_allele: Some("T".into()),
            clinical_significance: Some("benign".into()),
            source: "ensembl".into(),
        },
        SnpAnnotation {
            rsid: "rs7654321".into(),
            gene: None,
            consequence: Some("intron_variant".into()),
            maf: Some(0.32),
            minor_allele: Some("A".into()),
            clinical_significance: None,
            source: "ensembl".into(),
        },
    ];

    upsert_batch(&mut conn, &items)?;

    let count = count_annotations(&conn)?;
    assert_eq!(count, 2);

    let ann = get_annotation(&conn, "rs1234567")?.expect("rs1234567 should exist");
    assert_eq!(ann.rsid, "rs1234567");
    assert_eq!(ann.gene.as_deref(), Some("BRCA1"));
    assert_eq!(ann.consequence.as_deref(), Some("missense_variant"));
    assert!((ann.maf.unwrap() - 0.05).abs() < 1e-9);
    assert_eq!(ann.minor_allele.as_deref(), Some("T"));
    assert_eq!(ann.clinical_significance.as_deref(), Some("benign"));
    Ok(())
}

#[test]
fn snp_annotations_get_returns_none_for_missing() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    let result = get_annotation(&conn, "rs0000000")?;
    assert!(result.is_none());
    Ok(())
}

#[test]
fn snp_annotations_upsert_batch_updates_existing() -> Result<()> {
    let (_tmp, mut conn) = setup_db()?;

    upsert_batch(
        &mut conn,
        &[SnpAnnotation {
            rsid: "rs1234567".into(),
            gene: Some("OLD_GENE".into()),
            consequence: None,
            maf: None,
            minor_allele: None,
            clinical_significance: None,
            source: "ensembl".into(),
        }],
    )?;

    upsert_batch(
        &mut conn,
        &[SnpAnnotation {
            rsid: "rs1234567".into(),
            gene: Some("NEW_GENE".into()),
            consequence: Some("synonymous_variant".into()),
            maf: Some(0.1),
            minor_allele: Some("G".into()),
            clinical_significance: None,
            source: "ensembl".into(),
        }],
    )?;

    let count = count_annotations(&conn)?;
    assert_eq!(count, 1, "upsert should not create duplicate");

    let ann = get_annotation(&conn, "rs1234567")?.unwrap();
    assert_eq!(ann.gene.as_deref(), Some("NEW_GENE"));
    assert_eq!(ann.consequence.as_deref(), Some("synonymous_variant"));
    Ok(())
}

#[test]
fn snp_annotations_count_starts_at_zero() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    assert_eq!(count_annotations(&conn)?, 0);
    Ok(())
}

#[test]
fn snp_annotations_empty_batch_is_noop() -> Result<()> {
    let (_tmp, mut conn) = setup_db()?;
    upsert_batch(&mut conn, &[])?;
    assert_eq!(count_annotations(&conn)?, 0);
    Ok(())
}
