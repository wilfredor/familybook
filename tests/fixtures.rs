/// Shared test fixtures and helpers for integration tests.
///
/// Import with:
/// ```rust
/// mod fixtures;
/// use fixtures::{setup_db, insert_person, insert_dna_match};
/// ```
use anyhow::Result;
use tempfile::TempDir;

use familybook::db;

// ── Database setup ────────────────────────────────────────────────────────────

/// Open a fresh in-memory-style temp DB, run all migrations, return (dir, conn).
/// Keep the TempDir alive as long as you need the DB.
pub fn setup_db() -> Result<(TempDir, rusqlite::Connection)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.sqlite");
    let mut conn = db::open_connection(&path)?;
    db::ensure_schema(&mut conn)?;
    Ok((dir, conn))
}

// ── Person fixtures ───────────────────────────────────────────────────────────

/// Insert a minimal person row. Returns `person_id`.
pub fn insert_person(conn: &rusqlite::Connection, person_id: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?1, NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id],
    )?;
    Ok(())
}

/// Insert a person with name and birth year.
pub fn insert_person_named(
    conn: &rusqlite::Connection,
    person_id: &str,
    name: &str,
    birth_year: Option<i32>,
) -> Result<()> {
    let birth_date = birth_year.map(|y| format!("{y}-01-01"));
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?2, NULL, NULL, ?3, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, name, birth_date],
    )?;
    Ok(())
}

// ── Relationship fixtures ─────────────────────────────────────────────────────

/// Insert a parent-child relationship.
pub fn insert_parent_child(
    conn: &rusqlite::Connection,
    parent_id: &str,
    child_id: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO relationships(person1_id, person2_id, relationship_type, raw_json, updated_at)
         VALUES (?1, ?2, 'parent-child', '{}', '2024-01-01T00:00:00')",
        rusqlite::params![parent_id, child_id],
    )?;
    Ok(())
}

// ── DNA fixtures ──────────────────────────────────────────────────────────────

/// Insert a DNA match row.
pub fn insert_dna_match(
    conn: &rusqlite::Connection,
    person_id: &str,
    match_name: &str,
    shared_cm: f64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO dna_matches(person_id, match_name, shared_cm, shared_segments,
                                 relationship_label, created_at)
         VALUES (?1, ?2, ?3, 1, '', '2024-01-01T00:00:00')",
        rusqlite::params![person_id, match_name, shared_cm],
    )?;
    Ok(())
}

/// Insert a DNA segment for a match.
pub fn insert_dna_segment(
    conn: &rusqlite::Connection,
    person_id: &str,
    match_name: &str,
    chromosome: &str,
    start_pos: i64,
    end_pos: i64,
    centimorgans: f64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO dna_segments(person_id, match_name, chromosome, start_position,
                                  end_position, centimorgans, snp_count, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 500, '2024-01-01T00:00:00')",
        rusqlite::params![person_id, match_name, chromosome, start_pos, end_pos, centimorgans],
    )?;
    Ok(())
}
