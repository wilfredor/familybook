use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::dedupe::{
    extract_year_from_text, ignore_duplicate_pair, list_duplicate_candidates,
    normalize_text_for_identity,
};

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
    gender: Option<&str>,
    birth_date: Option<&str>,
    death_date: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?2, ?3, NULL, ?4, NULL, ?5, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, name, gender, birth_date, death_date],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// normalize_text_for_identity
// ---------------------------------------------------------------------------

#[test]
fn normalize_basic_lowercase() {
    assert_eq!(normalize_text_for_identity("Hello World"), "hello world");
}

#[test]
fn normalize_compact_whitespace() {
    assert_eq!(normalize_text_for_identity("  John   Doe  "), "john doe");
}

#[test]
fn normalize_accented_characters() {
    // José -> jose after NFD stripping
    let result = normalize_text_for_identity("José");
    assert_eq!(result, "jose");
}

#[test]
fn normalize_multiple_accents() {
    let result = normalize_text_for_identity("Ángel García");
    assert_eq!(result, "angel garcia");
}

#[test]
fn normalize_already_normalized() {
    assert_eq!(normalize_text_for_identity("john doe"), "john doe");
}

// ---------------------------------------------------------------------------
// extract_year_from_text
// ---------------------------------------------------------------------------

#[test]
fn extract_year_from_simple_date() {
    assert_eq!(extract_year_from_text("1985-06-15"), Some(1985));
}

#[test]
fn extract_year_from_text_with_text() {
    assert_eq!(extract_year_from_text("born 1942 in Spain"), Some(1942));
}

#[test]
fn extract_year_too_old() {
    assert_eq!(extract_year_from_text("999 AD"), None);
}

#[test]
fn extract_year_too_new() {
    assert_eq!(extract_year_from_text("2200-01-01"), None);
}

#[test]
fn extract_year_boundary_1000() {
    assert_eq!(extract_year_from_text("1000-01-01"), Some(1000));
}

#[test]
fn extract_year_boundary_2100() {
    assert_eq!(extract_year_from_text("2100-12-31"), Some(2100));
}

#[test]
fn extract_year_none_when_no_4digit() {
    assert_eq!(extract_year_from_text("no date here"), None);
}

#[test]
fn extract_year_from_5digit_number_skips() {
    // 12345 should not match since it's 5 digits
    assert_eq!(extract_year_from_text("12345"), None);
}

// ---------------------------------------------------------------------------
// list_duplicate_candidates
// ---------------------------------------------------------------------------

#[test]
fn no_candidates_with_no_duplicates() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alice Smith", None, None, None)?;
    insert_person(&conn, "P-002", "Bob Jones", None, None, None)?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 0);
    assert!(result.items.is_empty());
    Ok(())
}

#[test]
fn detects_same_name_candidates() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "John Smith", None, None, None)?;
    insert_person(&conn, "P-002", "John Smith", None, None, None)?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 1);
    let candidate = &result.items[0];
    assert!(candidate.reasons.contains(&"same_name".to_string()));
    // Base score 45, no date/gender bonuses
    assert_eq!(candidate.score, 45);
    Ok(())
}

#[test]
fn exact_birth_year_adds_score() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "John Smith", None, Some("1985-06-15"), None)?;
    insert_person(&conn, "P-002", "John Smith", None, Some("1985-03-20"), None)?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 1);
    let candidate = &result.items[0];
    // 45 base + 28 birth_year_exact = 73
    assert_eq!(candidate.score, 73);
    assert!(candidate.reasons.contains(&"birth_year_exact".to_string()));
    Ok(())
}

#[test]
fn far_birth_year_reduces_score() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "John Smith", None, Some("1960-01-01"), None)?;
    insert_person(&conn, "P-002", "John Smith", None, Some("1990-01-01"), None)?;

    // 45 - 35 = 10, below default min_score 55 → empty
    // But we query with min_score=0
    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 1);
    let candidate = &result.items[0];
    assert!(candidate.reasons.contains(&"birth_year_far".to_string()));
    assert!(candidate.score < 45);
    Ok(())
}

#[test]
fn gender_mismatch_reduces_score() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alex Jones", Some("Male"), None, None)?;
    insert_person(&conn, "P-002", "Alex Jones", Some("Female"), None, None)?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 1);
    let candidate = &result.items[0];
    // 45 - 22 = 23
    assert_eq!(candidate.score, 23);
    assert!(candidate.reasons.contains(&"gender_mismatch".to_string()));
    Ok(())
}

#[test]
fn gender_match_adds_score() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "Alex Jones", Some("Male"), None, None)?;
    insert_person(&conn, "P-002", "Alex Jones", Some("Male"), None, None)?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 1);
    let candidate = &result.items[0];
    // 45 + 5 = 50
    assert_eq!(candidate.score, 50);
    assert!(candidate.reasons.contains(&"gender_match".to_string()));
    Ok(())
}

#[test]
fn min_score_filter_works() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Gender mismatch: score = 45 - 22 = 23
    insert_person(&conn, "P-001", "Alex Jones", Some("Male"), None, None)?;
    insert_person(&conn, "P-002", "Alex Jones", Some("Female"), None, None)?;

    // min_score=55 should exclude the candidate
    let result = list_duplicate_candidates(&conn, 100, 55, 0)?;
    assert_eq!(result.total, 0);
    Ok(())
}

#[test]
fn score_clamped_to_100() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Same name + exact birth + exact death + gender match = 45+28+20+5 = 98
    insert_person(
        &conn,
        "P-001",
        "John Smith",
        Some("Male"),
        Some("1985-06-15"),
        Some("2020-01-01"),
    )?;
    insert_person(
        &conn,
        "P-002",
        "John Smith",
        Some("Male"),
        Some("1985-11-20"),
        Some("2020-06-15"),
    )?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(result.total, 1);
    assert!(result.items[0].score <= 100);
    Ok(())
}

#[test]
fn pagination_works() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // Create 3 pairs of duplicates, each pair with a unique name
    let names = ["Alice Smith", "Bob Jones", "Carol White"];
    for (i, name) in names.iter().enumerate() {
        insert_person(&conn, &format!("P-{i:03}a"), name, None, None, None)?;
        insert_person(&conn, &format!("P-{i:03}b"), name, None, None, None)?;
    }

    let page1 = list_duplicate_candidates(&conn, 2, 0, 0)?;
    assert_eq!(page1.total, 3);
    assert_eq!(page1.items.len(), 2);

    let page2 = list_duplicate_candidates(&conn, 2, 0, 2)?;
    assert_eq!(page2.total, 3);
    assert_eq!(page2.items.len(), 1);
    Ok(())
}

// ---------------------------------------------------------------------------
// ignore_duplicate_pair
// ---------------------------------------------------------------------------

#[test]
fn ignore_pair_persists() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "John Smith", None, None, None)?;
    insert_person(&conn, "P-002", "John Smith", None, None, None)?;

    // Before ignore: 1 candidate
    let before = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(before.total, 1);

    ignore_duplicate_pair(&conn, "P-001", "P-002", Some("confirmed different"))?;

    // After ignore: 0 candidates
    let after = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(after.total, 0);
    Ok(())
}

#[test]
fn ignore_pair_is_symmetric() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "John Smith", None, None, None)?;
    insert_person(&conn, "P-002", "John Smith", None, None, None)?;

    // Ignore in reverse order
    ignore_duplicate_pair(&conn, "P-002", "P-001", None)?;

    let after = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(after.total, 0);
    Ok(())
}

#[test]
fn ignore_pair_idempotent() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001", "John Smith", None, None, None)?;
    insert_person(&conn, "P-002", "John Smith", None, None, None)?;

    // Ignore twice (upsert should not fail)
    ignore_duplicate_pair(&conn, "P-001", "P-002", Some("first"))?;
    ignore_duplicate_pair(&conn, "P-001", "P-002", Some("second"))?;

    let after = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(after.total, 0);
    Ok(())
}

#[test]
fn accented_names_group_together() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    // "José" and "Jose" should normalize to the same key
    insert_person(&conn, "P-001", "José García", None, None, None)?;
    insert_person(&conn, "P-002", "Jose Garcia", None, None, None)?;

    let result = list_duplicate_candidates(&conn, 100, 0, 0)?;
    assert_eq!(
        result.total, 1,
        "accented and unaccented names should match"
    );
    Ok(())
}
