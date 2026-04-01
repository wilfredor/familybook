use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

/// A person row as returned by `list_people` / `count_people` queries.
/// Field names match the Python JSON contract exactly.
#[derive(Debug, Clone, Serialize)]
pub struct PersonRow {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    pub last_fetched_at: Option<String>,
    /// 0 = fully fetched, 1 = stub only. Serialised as integer to match Python output.
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    /// Derived from `portrait_local_path`; always present (may be null).
    pub portrait_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonLookupRow {
    pub person_id: String,
    pub name: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    /// FamilySearch external ID, if linked (`source_system = 'familysearch'`).
    pub fs_id: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PersonProfileUpdate<'a> {
    pub name: Option<&'a str>,
    pub gender: Option<&'a str>,
    pub birth_date: Option<&'a str>,
    pub birth_place: Option<&'a str>,
    pub death_date: Option<&'a str>,
    pub death_place: Option<&'a str>,
}

// SQL fragment shared by search and non-search variants.
const SELECT_CLAUSE: &str = "
    SELECT
        p.person_id,
        p.name,
        p.gender,
        p.lifespan,
        p.birth_date,
        p.birth_place,
        p.death_date,
        p.death_place,
        pss.last_fetched_at,
        CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub,
        (
            SELECT mi.local_path
            FROM media_items mi
            WHERE mi.person_id = p.person_id
              AND mi.media_role = 'portrait'
              AND mi.local_path IS NOT NULL
            ORDER BY mi.updated_at DESC
            LIMIT 1
        ) AS portrait_local_path
    FROM persons p
    LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
";

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonRow> {
    let portrait_local_path: Option<String> = row.get(10)?;
    let portrait_url = decorate_portrait_url(portrait_local_path.as_deref());
    Ok(PersonRow {
        person_id: row.get(0)?,
        name: row.get(1)?,
        gender: row.get(2)?,
        lifespan: row.get(3)?,
        birth_date: row.get(4)?,
        birth_place: row.get(5)?,
        death_date: row.get(6)?,
        death_place: row.get(7)?,
        last_fetched_at: row.get(8)?,
        is_stub: row.get(9)?,
        portrait_local_path,
        portrait_url,
    })
}

/// Derive a `/assets/portraits/<filename>` URL from a local FS path.
/// Filenames are assumed to be plain ASCII (no URL-encoding applied).
pub(crate) fn decorate_portrait_url(local_path: Option<&str>) -> Option<String> {
    let p = local_path?;
    let filename = std::path::Path::new(p).file_name()?.to_str()?;
    Some(format!("/assets/portraits/{filename}"))
}

/// List persons with optional full-text search, pagination.
/// Mirrors `familybook_mirror.list_people`.
pub fn list_people(
    conn: &Connection,
    query: &str,
    limit: u32,
    offset: u32,
) -> Result<Vec<PersonRow>> {
    let rows = if query.trim().is_empty() {
        let sql = format!(
            "{SELECT_CLAUSE}
            ORDER BY p.name COLLATE NOCASE, p.person_id
            LIMIT ?1 OFFSET ?2"
        );
        let mut stmt = conn.prepare(&sql).context("prepare list_people")?;

        stmt.query_map(params![limit, offset], map_row)
            .context("query list_people")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect list_people")?
    } else {
        let pattern = format!("%{}%", query.trim().to_lowercase());
        let sql = format!(
            "{SELECT_CLAUSE}
            WHERE lower(coalesce(p.name, '')) LIKE ?1
               OR lower(p.person_id) LIKE ?2
            ORDER BY p.name COLLATE NOCASE, p.person_id
            LIMIT ?3 OFFSET ?4"
        );
        let mut stmt = conn.prepare(&sql).context("prepare list_people (search)")?;

        stmt.query_map(params![pattern, pattern, limit, offset], map_row)
            .context("query list_people (search)")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect list_people (search)")?
    };
    Ok(rows)
}

/// Count persons matching an optional search query.
/// Mirrors `familybook_mirror.count_people`.
pub fn count_people(conn: &Connection, query: &str) -> Result<i64> {
    let count = if query.trim().is_empty() {
        conn.query_row("SELECT COUNT(*) FROM persons", [], |row| row.get(0))
            .context("count_people")?
    } else {
        let pattern = format!("%{}%", query.trim().to_lowercase());
        conn.query_row(
            "SELECT COUNT(*) FROM persons p
             WHERE lower(coalesce(p.name, '')) LIKE ?1
                OR lower(p.person_id) LIKE ?2",
            params![pattern, pattern],
            |row| row.get(0),
        )
        .context("count_people (search)")?
    };
    Ok(count)
}

pub fn list_people_lookup(conn: &Connection) -> Result<Vec<PersonLookupRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT p.person_id, p.name, p.birth_date, p.death_date,
                   pei.external_id AS fs_id
            FROM persons p
            LEFT JOIN person_external_ids pei
                   ON pei.person_id = p.person_id
                  AND pei.source_system = 'familysearch'
            ORDER BY p.name COLLATE NOCASE, p.person_id
            ",
        )
        .context("prepare list_people_lookup")?;

    let rows = stmt
        .query_map([], |row| {
            Ok(PersonLookupRow {
                person_id: row.get(0)?,
                name: row.get(1)?,
                birth_date: row.get(2)?,
                death_date: row.get(3)?,
                fs_id: row.get(4)?,
            })
        })
        .context("query list_people_lookup")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_people_lookup")?;

    Ok(rows)
}

/// Get a single person by ID. Returns `None` if person doesn't exist.
pub fn get_person(conn: &Connection, person_id: &str) -> Result<Option<PersonRow>> {
    let sql = format!(
        "{SELECT_CLAUSE}
        WHERE p.person_id = ?1"
    );
    let mut stmt = conn.prepare(&sql).context("prepare get_person")?;

    stmt.query_row(rusqlite::params![person_id], |row| map_row(row))
        .optional()
        .context("query get_person")
}

/// Create a new person locally with an auto-generated GED-XXXXXXX ID.
/// Returns the newly assigned `person_id`.
pub fn create_person(conn: &Connection, name: Option<&str>) -> Result<String> {
    let person_id = allocate_local_person_id(conn)?;
    let now = super::events::utc_now();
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
    let now = super::events::utc_now();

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
    let now = super::events::utc_now();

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

// ---------------------------------------------------------------------------
// find_name_candidates - search for duplicate detection
// ---------------------------------------------------------------------------

/// Backward-compatible re-export. The canonical definition now lives in
/// `domain::repositories::CandidateRow` (Dependency Inversion Principle).
pub type CandidateRow = crate::domain::repositories::CandidateRow;

/// Returns up to `limit` people whose name (in `persons.name`) contains
/// any of the search terms. Base for duplicate scoring.
pub fn find_name_candidates(
    conn: &Connection,
    given_name: Option<&str>,
    surname: Option<&str>,
    limit: u32,
) -> Result<Vec<CandidateRow>> {
    // Build a LIKE pattern using the most specific available term
    let search_term = match (given_name, surname) {
        (Some(g), Some(s)) => format!("%{}%{}%", g.trim(), s.trim()),
        (Some(g), None) => format!("%{}%", g.trim()),
        (None, Some(s)) => format!("%{}%", s.trim()),
        (None, None) => return Ok(vec![]),
    };
    let pattern = search_term.to_lowercase();

    let mut stmt = conn
        .prepare(
            "
            SELECT
                p.person_id,
                p.name,
                pn.given_name,
                pn.surname,
                p.gender,
                CAST(substr(p.birth_date, 1, 4) AS INTEGER) AS birth_year,
                p.birth_place
            FROM persons p
            LEFT JOIN person_names pn
                ON pn.person_id = p.person_id AND pn.preferred = 1
            WHERE lower(coalesce(p.name, '')) LIKE ?1
               OR lower(coalesce(pn.given_name, '')) LIKE ?2
               OR lower(coalesce(pn.surname, '')) LIKE ?3
            ORDER BY p.name COLLATE NOCASE
            LIMIT ?4
            ",
        )
        .context("prepare find_name_candidates")?;

    let given_pattern = given_name.map(|g| format!("%{}%", g.trim().to_lowercase()));
    let surname_pattern = surname.map(|s| format!("%{}%", s.trim().to_lowercase()));

    let rows = stmt
        .query_map(
            params![
                pattern,
                given_pattern.as_deref().unwrap_or("%"),
                surname_pattern.as_deref().unwrap_or("%"),
                limit,
            ],
            |row| {
                Ok(CandidateRow {
                    person_id: row.get(0)?,
                    full_name: row.get(1)?,
                    given_name: row.get(2)?,
                    surname: row.get(3)?,
                    gender: row.get(4)?,
                    birth_year: row.get(5)?,
                    birth_place: row.get(6)?,
                })
            },
        )
        .context("query find_name_candidates")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect find_name_candidates")?;

    Ok(rows)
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
