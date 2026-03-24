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
