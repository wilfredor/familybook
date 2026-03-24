use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::dna::get_dna_summary;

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
        rusqlite::params![person_id],
    )?;
    Ok(())
}

#[test]
fn dna_summary_all_false_when_no_data() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(!summary.has_segments);
    assert!(!summary.has_raw_snps);
    assert!(!summary.has_ethnicity);
    assert!(!summary.has_haplogroups);
    assert!(!summary.has_matches);
    assert!(summary.source.is_none());
    Ok(())
}

#[test]
fn dna_summary_has_segments_and_source() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_segments(person_id, source, chromosome, start_pos, end_pos, uploaded_at)
         VALUES ('P-001', 'AncestryDNA', '1', 100, 200, '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_segments);
    assert_eq!(summary.source.as_deref(), Some("AncestryDNA"));
    assert!(!summary.has_raw_snps);
    Ok(())
}

#[test]
fn dna_summary_has_ethnicity() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_ethnicity(person_id, region, percentage, updated_at)
         VALUES ('P-001', 'Iberian Peninsula', 45.5, '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_ethnicity);
    assert!(!summary.has_segments);
    Ok(())
}

#[test]
fn dna_summary_has_matches() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_matches(person_id, match_name, updated_at)
         VALUES ('P-001', 'John Smith', '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_matches);
    assert!(!summary.has_segments);
    Ok(())
}

#[test]
fn dna_summary_has_haplogroups() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_haplogroups(person_id, y_haplogroup, mt_haplogroup, updated_at)
         VALUES ('P-001', 'R1b', 'H', '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_haplogroups);
    Ok(())
}

#[test]
fn dna_summary_source_none_without_segments() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    // Only ethnicity, no segments
    conn.execute(
        "INSERT INTO dna_ethnicity(person_id, region, percentage, updated_at)
         VALUES ('P-001', 'Europe', 60.0, '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.source.is_none(), "source comes from dna_segments");
    Ok(())
}
