use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use super::{CandidateRow, PersonLookupRow, PersonRow};

// SQL fragment shared by search and non-search variants.
const DISPLAY_NAME_SQL: &str = "
    COALESCE(
        NULLIF(trim(p.name), ''),
        (
            SELECT COALESCE(
                NULLIF(trim(pn.full_text), ''),
                NULLIF(
                    trim(
                        COALESCE(pn.prefix || ' ', '') ||
                        COALESCE(pn.given_name || ' ', '') ||
                        COALESCE(pn.surname || ' ', '') ||
                        COALESCE(pn.suffix, '')
                    ),
                    ''
                )
            )
            FROM person_names pn
            WHERE pn.person_id = p.person_id
              AND pn.preferred = 1
            ORDER BY pn.id ASC
            LIMIT 1
        )
    )
";

const SELECT_CLAUSE: &str = "
    SELECT
        p.person_id,
        COALESCE(
            NULLIF(trim(p.name), ''),
            (
                SELECT COALESCE(
                    NULLIF(trim(pn.full_text), ''),
                    NULLIF(
                        trim(
                            COALESCE(pn.prefix || ' ', '') ||
                            COALESCE(pn.given_name || ' ', '') ||
                            COALESCE(pn.surname || ' ', '') ||
                            COALESCE(pn.suffix, '')
                        ),
                        ''
                    )
                )
                FROM person_names pn
                WHERE pn.person_id = p.person_id
                  AND pn.preferred = 1
                ORDER BY pn.id ASC
                LIMIT 1
            )
        ) AS name,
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

pub(super) fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonRow> {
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
            ORDER BY name COLLATE NOCASE, p.person_id
            LIMIT ?1 OFFSET ?2"
        );
        let mut stmt = conn
            .prepare_cached(&sql)
            .context("prepare_cached list_people")?;

        stmt.query_map(params![limit, offset], map_row)
            .context("query list_people")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect list_people")?
    } else {
        let pattern = format!("%{}%", query.trim().to_lowercase());
        let sql = format!(
            "{SELECT_CLAUSE}
            WHERE lower(coalesce({DISPLAY_NAME_SQL}, '')) LIKE ?1
               OR lower(p.person_id) LIKE ?2
            ORDER BY name COLLATE NOCASE, p.person_id
            LIMIT ?3 OFFSET ?4"
        );
        let mut stmt = conn
            .prepare_cached(&sql)
            .context("prepare_cached list_people (search)")?;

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
             WHERE lower(coalesce(
                 NULLIF(trim(p.name), ''),
                 (
                     SELECT COALESCE(
                         NULLIF(trim(pn.full_text), ''),
                         NULLIF(
                             trim(
                                 COALESCE(pn.prefix || ' ', '') ||
                                 COALESCE(pn.given_name || ' ', '') ||
                                 COALESCE(pn.surname || ' ', '') ||
                                 COALESCE(pn.suffix, '')
                             ),
                             ''
                         )
                     )
                     FROM person_names pn
                     WHERE pn.person_id = p.person_id
                       AND pn.preferred = 1
                     ORDER BY pn.id ASC
                     LIMIT 1
                 ),
                 ''
             )) LIKE ?1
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
        .prepare_cached(
            "
            SELECT p.person_id,
                   COALESCE(
                       NULLIF(trim(p.name), ''),
                       (
                           SELECT COALESCE(
                               NULLIF(trim(pn.full_text), ''),
                               NULLIF(
                                   trim(
                                       COALESCE(pn.prefix || ' ', '') ||
                                       COALESCE(pn.given_name || ' ', '') ||
                                       COALESCE(pn.surname || ' ', '') ||
                                       COALESCE(pn.suffix, '')
                                   ),
                                   ''
                               )
                           )
                           FROM person_names pn
                           WHERE pn.person_id = p.person_id
                             AND pn.preferred = 1
                           ORDER BY pn.id ASC
                           LIMIT 1
                       )
                   ) AS name,
                   p.birth_date, p.death_date,
                   pei.external_id AS fs_id,
                   p.gender, p.birth_place
            FROM persons p
            LEFT JOIN person_external_ids pei
                   ON pei.person_id = p.person_id
                  AND pei.source_system = 'familysearch'
            ORDER BY name COLLATE NOCASE, p.person_id
            ",
        )
        .context("prepare_cached list_people_lookup")?;

    let rows = stmt
        .query_map([], |row| {
            Ok(PersonLookupRow {
                person_id: row.get(0)?,
                name: row.get(1)?,
                birth_date: row.get(2)?,
                death_date: row.get(3)?,
                fs_id: row.get(4)?,
                gender: row.get(5)?,
                birth_place: row.get(6)?,
            })
        })
        .context("query list_people_lookup")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_people_lookup")?;

    Ok(rows)
}

/// Lightweight query for the geographic map view — returns place fields only.
pub fn list_people_for_map(conn: &Connection) -> Result<Vec<super::PersonMapRow>> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT
                p.person_id,
                p.name,
                COALESCE(p.birth_place, bp.name) AS birth_place,
                COALESCE(p.death_place, dp.name) AS death_place
             FROM persons p
             LEFT JOIN places bp ON p.birth_place_id = bp.id
             LEFT JOIN places dp ON p.death_place_id = dp.id
             WHERE p.birth_place IS NOT NULL
                OR p.death_place IS NOT NULL
                OR p.birth_place_id IS NOT NULL
                OR p.death_place_id IS NOT NULL
             ORDER BY p.person_id",
        )
        .context("prepare list_people_for_map")?;
    let rows = stmt
        .query_map([], |row| {
            Ok(super::PersonMapRow {
                person_id: row.get(0)?,
                name: row.get(1)?,
                birth_place: row.get(2)?,
                death_place: row.get(3)?,
            })
        })
        .context("query list_people_for_map")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_people_for_map")?;
    Ok(rows)
}

/// Get a single person by ID. Returns `None` if person doesn't exist.
pub fn get_person(conn: &Connection, person_id: &str) -> Result<Option<PersonRow>> {
    let sql = format!(
        "{SELECT_CLAUSE}
        WHERE p.person_id = ?1"
    );
    let mut stmt = conn
        .prepare_cached(&sql)
        .context("prepare_cached get_person")?;

    stmt.query_row(rusqlite::params![person_id], |row| map_row(row))
        .optional()
        .context("query get_person")
}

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
        .prepare_cached(
            "
            SELECT
                p.person_id,
                COALESCE(
                    NULLIF(trim(p.name), ''),
                    (
                        SELECT COALESCE(
                            NULLIF(trim(pn2.full_text), ''),
                            NULLIF(
                                trim(
                                    COALESCE(pn2.prefix || ' ', '') ||
                                    COALESCE(pn2.given_name || ' ', '') ||
                                    COALESCE(pn2.surname || ' ', '') ||
                                    COALESCE(pn2.suffix, '')
                                ),
                                ''
                            )
                        )
                        FROM person_names pn2
                        WHERE pn2.person_id = p.person_id
                          AND pn2.preferred = 1
                        ORDER BY pn2.id ASC
                        LIMIT 1
                    )
                ) AS name,
                pn.given_name,
                pn.surname,
                p.gender,
                CAST(substr(p.birth_date, 1, 4) AS INTEGER) AS birth_year,
                p.birth_place
            FROM persons p
            LEFT JOIN person_names pn
                ON pn.person_id = p.person_id AND pn.preferred = 1
            WHERE lower(coalesce(
                      COALESCE(
                          NULLIF(trim(p.name), ''),
                          (
                              SELECT COALESCE(
                                  NULLIF(trim(pn2.full_text), ''),
                                  NULLIF(
                                      trim(
                                          COALESCE(pn2.prefix || ' ', '') ||
                                          COALESCE(pn2.given_name || ' ', '') ||
                                          COALESCE(pn2.surname || ' ', '') ||
                                          COALESCE(pn2.suffix, '')
                                      ),
                                      ''
                                  )
                              )
                              FROM person_names pn2
                              WHERE pn2.person_id = p.person_id
                                AND pn2.preferred = 1
                              ORDER BY pn2.id ASC
                              LIMIT 1
                          )
                      ),
                      ''
                  )) LIKE ?1
               OR lower(coalesce(pn.given_name, '')) LIKE ?2
               OR lower(coalesce(pn.surname, '')) LIKE ?3
            ORDER BY name COLLATE NOCASE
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
