use anyhow::{Context, Result};
use rusqlite::params;
use tempfile::tempdir;

use familybook::db;
use familybook::db::export::export_gedcom;

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn seed_person(
    conn: &rusqlite::Connection,
    person_id: &str,
    name: &str,
    gender: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(
            person_id, name, gender, lifespan, birth_date, birth_place,
            death_date, death_place, raw_json, updated_at
        ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            person_id,
            name,
            gender,
            "1900-2000",
            "1900-01-01",
            "Test City",
            Option::<String>::None,
            Option::<String>::None,
            "{}",
            "2026-01-01T00:00:00Z",
        ],
    )
    .with_context(|| format!("insert person {person_id}"))?;
    Ok(())
}

#[test]
fn export_gedcom_empty_database_contains_head_and_trailer() -> Result<()> {
    let (_temp, conn) = setup_db()?;
    let bytes = export_gedcom(&conn)?;
    let content = String::from_utf8(bytes).context("decode GEDCOM bytes")?;

    assert!(content.contains("0 HEAD"));
    assert!(content.contains("0 TRLR"));
    Ok(())
}

#[test]
fn export_gedcom_includes_people_and_family_links() -> Result<()> {
    let (_temp, conn) = setup_db()?;

    seed_person(&conn, "P-001", "John Doe", "Male")?;
    seed_person(&conn, "P-002", "Jane Doe", "Female")?;
    seed_person(&conn, "P-003", "Kid Doe", "Male")?;

    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, updated_at)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params!["P-003", "father", "P-001", "{}", "2026-01-01T00:00:00Z"],
    )
    .context("insert father relationship")?;
    conn.execute(
        "INSERT INTO relationships(person_id, relation_type, related_person_id, value_json, updated_at)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params!["P-003", "mother", "P-002", "{}", "2026-01-01T00:00:00Z"],
    )
    .context("insert mother relationship")?;

    let bytes = export_gedcom(&conn)?;
    let content = String::from_utf8(bytes).context("decode GEDCOM bytes")?;

    assert!(content.contains("1 NAME John /Doe/"));
    assert!(content.contains("1 NAME Jane /Doe/"));
    assert!(content.contains("1 NAME Kid /Doe/"));
    assert!(content.contains("1 HUSB @I0001@"));
    assert!(content.contains("1 WIFE @I0002@"));
    assert!(content.contains("1 CHIL @I0003@"));
    Ok(())
}
