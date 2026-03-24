use anyhow::{Context, Result};

use familybook::db;
use familybook::gedcom::{importer, parser};

#[test]
fn parse_gedcom_records_extracts_media_objects() -> Result<()> {
    let gedcom = r#"
0 HEAD
1 SOUR TEST
1 GEDC
2 VERS 5.5.1
0 @M1@ OBJE
1 FILE /tmp/shared.pdf
1 FORM pdf
1 TITL Shared Document
0 @I1@ INDI
1 NAME John /Doe/
1 SEX M
1 OBJE @M1@
1 OBJE
2 FILE https://example.org/photo.jpg
2 FORM jpg
2 TITL Profile Photo
0 TRLR
"#;

    let (individuals, _families) = parser::parse_gedcom_records(gedcom.as_bytes())?;
    assert_eq!(individuals.len(), 1);
    assert!(
        individuals[0].media.len() >= 2,
        "expected shared OBJE + inline OBJE media entries"
    );
    assert!(
        individuals[0]
            .media
            .iter()
            .any(|item| item.file.as_deref() == Some("/tmp/shared.pdf"))
    );
    assert!(
        individuals[0]
            .media
            .iter()
            .any(|item| item.file.as_deref() == Some("https://example.org/photo.jpg"))
    );

    Ok(())
}

#[test]
fn import_gedcom_persists_media_items_for_person() -> Result<()> {
    let gedcom = r#"
0 HEAD
1 SOUR TEST
1 GEDC
2 VERS 5.5.1
0 @M1@ OBJE
1 FILE /tmp/shared.pdf
1 FORM pdf
1 TITL Shared Document
0 @I1@ INDI
1 NAME Jane /Doe/
1 SEX F
1 OBJE @M1@
1 OBJE
2 FILE https://example.org/photo.jpg
2 FORM jpg
2 TITL Profile Photo
0 TRLR
"#;

    let (individuals, families) = parser::parse_gedcom_records(gedcom.as_bytes())?;

    let tmp = tempfile::tempdir().context("create temp dir")?;
    let db_path = tmp.path().join("familybook.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    let report = importer::import_gedcom(&conn, &individuals, &families)?;
    assert_eq!(report.errors.len(), 0, "unexpected import errors");

    let person_id: String = conn.query_row(
        "SELECT person_id FROM persons ORDER BY person_id LIMIT 1",
        [],
        |row| row.get(0),
    )?;

    let mut stmt = conn.prepare(
        "
        SELECT media_role, remote_url, local_path
        FROM media_items
        WHERE person_id = ?1
        ORDER BY media_role, media_key
        ",
    )?;
    let rows = stmt
        .query_map([person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    assert!(rows.iter().any(|(role, _, _)| role == "portrait"));
    assert!(rows.iter().any(|(role, _, _)| role == "document"));
    assert!(
        rows.iter().any(|(_, remote_url, _)| {
            remote_url
                .as_deref()
                .is_some_and(|url| url.contains("example.org/photo.jpg"))
        }),
        "expected remote media URL entry"
    );
    assert!(
        rows.iter().any(|(_, _, local_path)| {
            local_path
                .as_deref()
                .is_some_and(|path| path == "/tmp/shared.pdf")
        }),
        "expected local media path entry"
    );

    Ok(())
}

#[test]
fn import_gedcom_reimport_keeps_structured_birth_death_facts_idempotent() -> Result<()> {
    let gedcom = r#"
0 HEAD
1 SOUR TEST
1 GEDC
2 VERS 5.5.1
0 @I1@ INDI
1 NAME Jane /Doe/
1 SEX F
1 BIRT
2 DATE 15 MAR 1900
2 PLAC Caracas
1 DEAT
2 DATE 20 APR 1980
2 PLAC Valencia
0 TRLR
"#;

    let (individuals, families) = parser::parse_gedcom_records(gedcom.as_bytes())?;

    let tmp = tempfile::tempdir().context("create temp dir")?;
    let db_path = tmp.path().join("familybook.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    let report_1 = importer::import_gedcom(&conn, &individuals, &families)?;
    assert!(report_1.errors.is_empty(), "unexpected first import errors");

    let report_2 = importer::import_gedcom(&conn, &individuals, &families)?;
    assert!(
        report_2.errors.is_empty(),
        "unexpected second import errors"
    );

    let person_id: String = conn.query_row(
        "SELECT person_id FROM persons ORDER BY person_id LIMIT 1",
        [],
        |row| row.get(0),
    )?;

    let facts: Vec<(String, Option<String>, Option<String>)> = conn
        .prepare(
            "
            SELECT fact_type, date_original, place_original
            FROM person_facts_v2
            WHERE person_id = ?1
            ORDER BY sort_order, id
            ",
        )?
        .query_map([&person_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    assert_eq!(
        facts.len(),
        2,
        "reimport should not duplicate structured facts"
    );
    assert_eq!(facts[0].0, "birth");
    assert_eq!(facts[0].1.as_deref(), Some("15 MAR 1900"));
    assert_eq!(facts[0].2.as_deref(), Some("Caracas"));
    assert_eq!(facts[1].0, "death");
    assert_eq!(facts[1].1.as_deref(), Some("20 APR 1980"));
    assert_eq!(facts[1].2.as_deref(), Some("Valencia"));

    Ok(())
}
