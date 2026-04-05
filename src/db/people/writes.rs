use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, params};

use super::PersonProfileUpdate;

/// Create a new person locally with an auto-generated GED-XXXXXXX ID.
/// Returns the newly assigned `person_id`.
pub fn create_person(conn: &Connection, name: Option<&str>) -> Result<String> {
    let person_id = allocate_local_person_id(conn)?;
    let now = super::super::events::utc_now();
    conn.execute(
        "INSERT INTO persons(
            person_id, name, gender, lifespan,
            birth_date, birth_place, death_date, death_place,
            raw_json, updated_at
         )
         VALUES(?1, ?2, NULL, NULL, NULL, NULL, NULL, NULL, '{}', ?3)",
        params![person_id, name, now],
    )
    .context("create_person insert")?;
    Ok(person_id)
}

/// Idempotent upsert of a person row with all core fields.
///
/// Used by import pipelines (GEDCOM, FamilySearch) that build person data
/// from external formats. On conflict, updates all mutable fields.
pub fn upsert_person_row(
    conn: &Connection,
    person_id: &str,
    name: Option<&str>,
    gender: Option<&str>,
    lifespan: Option<&str>,
    birth_date: Option<&str>,
    birth_place: Option<&str>,
    death_date: Option<&str>,
    death_place: Option<&str>,
    raw_json: &str,
    now: &str,
) -> Result<()> {
    conn.execute(
        "
        INSERT INTO persons(
            person_id, name, gender, lifespan,
            birth_date, birth_place, death_date, death_place,
            raw_json, updated_at
        )
        VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(person_id) DO UPDATE SET
            name = excluded.name,
            gender = excluded.gender,
            lifespan = excluded.lifespan,
            birth_date = excluded.birth_date,
            birth_place = excluded.birth_place,
            death_date = excluded.death_date,
            death_place = excluded.death_place,
            raw_json = excluded.raw_json,
            updated_at = excluded.updated_at
        ",
        params![
            person_id,
            name,
            gender,
            lifespan,
            birth_date,
            birth_place,
            death_date,
            death_place,
            raw_json,
            now,
        ],
    )
    .with_context(|| format!("upsert person {person_id}"))?;
    Ok(())
}

fn allocate_local_person_id(conn: &Connection) -> Result<String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM persons", [], |row| row.get(0))
        .context("count persons for id allocation")?;
    let mut candidate_num = (count as usize) + 1;
    loop {
        let candidate = format!("GED-{candidate_num:07}");
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM persons WHERE person_id = ?1",
                [&candidate],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return Ok(candidate);
        }
        candidate_num += 1;
    }
}

pub fn update_person_profile(
    conn: &Connection,
    person_id: &str,
    profile: PersonProfileUpdate<'_>,
) -> Result<()> {
    let lifespan = build_lifespan(profile.birth_date, profile.death_date);
    let now = super::super::events::utc_now();

    let updated = conn
        .execute(
            "
            UPDATE persons
            SET name       = ?2,
                gender     = ?3,
                birth_date = ?4,
                birth_place = ?5,
                death_date = ?6,
                death_place = ?7,
                lifespan   = ?8,
                updated_at = ?9
            WHERE person_id = ?1
            ",
            params![
                person_id,
                profile.name,
                profile.gender,
                profile.birth_date,
                profile.birth_place,
                profile.death_date,
                profile.death_place,
                lifespan,
                now,
            ],
        )
        .with_context(|| format!("update person profile {person_id}"))?;

    if updated == 0 {
        return Err(anyhow!("person not found: {person_id}"));
    }
    Ok(())
}

/// Derive a "YYYY-YYYY" lifespan string from birth and death date strings.
/// Delegates to the canonical implementation in `domain::text`.
fn build_lifespan(birth_date: Option<&str>, death_date: Option<&str>) -> Option<String> {
    crate::domain::text::build_lifespan(birth_date, death_date)
}

/// Batch-set `birth_place` on the given set of person_ids.
pub fn batch_set_birth_place(
    conn: &Connection,
    person_ids: &[String],
    birth_place: &str,
) -> Result<usize> {
    let now = super::super::events::utc_now();
    let mut count = 0usize;
    for pid in person_ids {
        count += conn
            .execute(
                "UPDATE persons SET birth_place = ?2, updated_at = ?3 WHERE person_id = ?1",
                params![pid, birth_place, now],
            )
            .with_context(|| format!("batch set birth_place for {pid}"))?;
    }
    Ok(count)
}

/// Batch-set `death_place` on the given set of person_ids.
pub fn batch_set_death_place(
    conn: &Connection,
    person_ids: &[String],
    death_place: &str,
) -> Result<usize> {
    let now = super::super::events::utc_now();
    let mut count = 0usize;
    for pid in person_ids {
        count += conn
            .execute(
                "UPDATE persons SET death_place = ?2, updated_at = ?3 WHERE person_id = ?1",
                params![pid, death_place, now],
            )
            .with_context(|| format!("batch set death_place for {pid}"))?;
    }
    Ok(count)
}

/// Batch mark persons as deceased by setting a generic death indicator.
/// Only sets `death_date` to "deceased" if it is currently NULL or empty.
pub fn batch_mark_deceased(conn: &Connection, person_ids: &[String]) -> Result<usize> {
    let now = super::super::events::utc_now();
    let mut count = 0usize;
    for pid in person_ids {
        count += conn
            .execute(
                "UPDATE persons SET death_date = COALESCE(NULLIF(death_date,''), 'deceased'), \
                 updated_at = ?2 WHERE person_id = ?1",
                params![pid, now],
            )
            .with_context(|| format!("batch mark deceased for {pid}"))?;
    }
    Ok(count)
}

// ---------------------------------------------------------------------------
// create_person_full - full create from domain
// ---------------------------------------------------------------------------

/// Creates a complete person from a `PersonDraft`.
///
/// The process is:
/// 1. Insert row in `persons` with fields derived from preferred name.
/// 2. Insert all names into `person_names`.
/// 3. Insert all vital facts into `person_facts_v2`.
/// 4. Insert notes into `person_notes`.
///
/// Returns the assigned `person_id` (format `GED-NNNNNNN`).
pub fn create_person_full(
    conn: &Connection,
    draft: &crate::domain::person::PersonDraft,
) -> Result<String> {
    use crate::db::{person_facts_v2, person_names};

    let person_id = allocate_local_person_id(conn)?;
    let now = super::super::events::utc_now();

    // Preferred name used to fill legacy `persons` fields
    let preferred = draft
        .names
        .iter()
        .find(|n| n.preferred)
        .or_else(|| draft.names.first());

    let display_name = preferred.map(|n| n.full_text.as_str());
    let birth_fact = draft
        .facts
        .iter()
        .find(|f| f.fact_type == crate::domain::person::FactType::Birth);
    let death_fact = draft
        .facts
        .iter()
        .find(|f| f.fact_type == crate::domain::person::FactType::Death);

    let birth_date = birth_fact
        .and_then(|f| f.date_normalized.as_ref())
        .map(|d| d.to_db_str());
    let birth_place = birth_fact
        .and_then(|f| f.place_normalized.as_ref().or(f.place_original.as_ref()))
        .map(String::as_str);
    let death_date = death_fact
        .and_then(|f| f.date_normalized.as_ref())
        .map(|d| d.to_db_str());
    let death_place = death_fact
        .and_then(|f| f.place_normalized.as_ref().or(f.place_original.as_ref()))
        .map(String::as_str);

    let lifespan = build_lifespan(birth_date.as_deref(), death_date.as_deref());

    conn.execute(
        "
        INSERT INTO persons
            (person_id, name, gender, lifespan,
             birth_date, birth_place, death_date, death_place,
             raw_json, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '{}', ?9)
        ",
        params![
            person_id,
            display_name,
            draft.gender.as_db_str(),
            lifespan,
            birth_date.as_deref(),
            birth_place,
            death_date.as_deref(),
            death_place,
            now,
        ],
    )
    .context("insert persons row (create_person_full)")?;

    // Insertar person_sync_state para que no quede marcado como stub
    conn.execute(
        "INSERT OR IGNORE INTO person_sync_state (person_id, last_fetched_at)
         VALUES (?1, ?2)",
        params![person_id, now],
    )
    .context("insert person_sync_state (create_person_full)")?;

    // Names estructurados
    for name in &draft.names {
        person_names::insert_person_name(conn, &person_id, name)
            .context("insert person name (create_person_full)")?;
    }

    // Vital facts estructurados
    for (i, fact) in draft.facts.iter().enumerate() {
        person_facts_v2::insert_person_fact(conn, &person_id, fact, i as i64)
            .context("insert person fact (create_person_full)")?;
    }

    // Notas
    for (i, note_text) in draft.notes.iter().enumerate() {
        let note_key = format!("local-{person_id}-{i}");
        conn.execute(
            "
            INSERT OR IGNORE INTO person_notes (person_id, note_key, text_value, raw_json, updated_at)
            VALUES (?1, ?2, ?3, '{}', ?4)
            ",
            params![person_id, note_key, note_text, now],
        )
        .context("insert person_note (create_person_full)")?;
    }

    Ok(person_id)
}

// ============================================================================
// Repository wrapper functions
// ============================================================================

/// Insert a person from a draft. Wrapper for use by PersonRepository trait.
/// Delegates to `create_person_full` which handles names and facts.
pub fn insert_person(
    conn: &Connection,
    draft: &crate::domain::person::PersonDraft,
) -> Result<String> {
    create_person_full(conn, draft)
}

/// Delete a person by ID. Wrapper matching PersonRepository trait signature.
pub fn delete_person(conn: &Connection, person_id: &str) -> Result<()> {
    delete_person_cascade(conn, person_id)?;
    Ok(())
}

/// Deletes a person and all dependent data in cascade.
///
/// Affected tables (safe order):
/// relationship_facts → relationships → person_facts_v2 → person_facts
/// → person_names → person_notes → person_external_ids
/// → person_sync_state → media_items → persons
///
/// Returns the number of rows deleted from `persons` (0 = it did not exist).
pub fn delete_person_cascade(conn: &Connection, person_id: &str) -> Result<usize> {
    conn.execute(
        "DELETE FROM relationship_facts WHERE person_id = ?1 OR related_person_id = ?1",
        params![person_id],
    )
    .context("delete relationship_facts for person")?;

    conn.execute(
        "DELETE FROM relationships WHERE person_id = ?1 OR related_person_id = ?1",
        params![person_id],
    )
    .context("delete relationships for person")?;

    conn.execute(
        "DELETE FROM person_facts_v2 WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete person_facts_v2")?;

    conn.execute(
        "DELETE FROM person_facts WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete person_facts")?;

    conn.execute(
        "DELETE FROM person_names WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete person_names")?;

    conn.execute(
        "DELETE FROM person_notes WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete person_notes")?;

    conn.execute(
        "DELETE FROM person_external_ids WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete person_external_ids")?;

    conn.execute(
        "DELETE FROM person_sync_state WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete person_sync_state")?;

    conn.execute(
        "DELETE FROM media_items WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete media_items")?;

    let affected = conn
        .execute(
            "DELETE FROM persons WHERE person_id = ?1",
            params![person_id],
        )
        .context("delete person row")?;

    Ok(affected)
}
