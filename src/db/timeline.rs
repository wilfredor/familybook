use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::db::person_facts;
use crate::domain::text::{extract_year as extract_year_i32, trim_to_option};

/// Resolve birth and death year for a person.
/// First checks `persons.birth_date` / `persons.death_date`.
/// If birth_date is NULL, falls back to `person_facts_v2` (fact_type = 'birth'/'death').
fn resolve_person_life_years(conn: &Connection, person_id: &str) -> Result<(Option<i64>, Option<i64>)> {
    // Primary: persons table
    let row: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT birth_date, death_date FROM persons WHERE person_id = ?1",
            params![person_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .context("resolve_person_life_years persons")?;

    let (p_birth, p_death) = row.unwrap_or((None, None));

    let birth_year = p_birth.as_deref().and_then(|s| extract_year_i32(s).map(i64::from));
    let death_year = p_death.as_deref().and_then(|s| extract_year_i32(s).map(i64::from));

    // Fallback to person_facts_v2 if persons.birth_date is missing
    let birth_year = if birth_year.is_none() {
        conn.query_row(
            "SELECT COALESCE(date_normalized, date_original) FROM person_facts_v2
             WHERE person_id = ?1 AND fact_type = 'birth'
             ORDER BY is_primary DESC, id ASC LIMIT 1",
            params![person_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .unwrap_or(None)
        .flatten()
        .as_deref()
        .and_then(|s| extract_year_i32(s).map(i64::from))
    } else {
        birth_year
    };

    let death_year = if death_year.is_none() {
        conn.query_row(
            "SELECT COALESCE(date_normalized, date_original) FROM person_facts_v2
             WHERE person_id = ?1 AND fact_type = 'death'
             ORDER BY is_primary DESC, id ASC LIMIT 1",
            params![person_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .unwrap_or(None)
        .flatten()
        .as_deref()
        .and_then(|s| extract_year_i32(s).map(i64::from))
    } else {
        death_year
    };

    Ok((birth_year, death_year))
}

#[derive(Debug, Serialize, Clone)]
pub struct TimelineEntry {
    pub entry_type: String,
    pub year: i64,
    pub year_label: String,
    pub title: String,
    pub description: Option<String>,
    pub place: Option<String>,
    pub source_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub historical_scope: Option<String>,
}

pub fn get_person_timeline(
    conn: &Connection,
    person_id: &str,
) -> Result<Option<Vec<TimelineEntry>>> {
    let person = conn
        .query_row(
            "
            SELECT person_id, name, birth_date, birth_place, death_date, death_place
            FROM persons
            WHERE person_id = ?1
            ",
            params![person_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .optional()
        .context("query get_person_timeline person")?;

    let Some((_person_id, _name, birth_date, birth_place, death_date, death_place)) = person else {
        return Ok(None);
    };

    let mut timeline = Vec::new();

    let birth_year = birth_date
        .as_deref()
        .and_then(|s| extract_year_i32(s).map(i64::from));
    let death_year = death_date
        .as_deref()
        .and_then(|s| extract_year_i32(s).map(i64::from));

    if let Some(year) = birth_year {
        timeline.push(TimelineEntry {
            entry_type: "person_life".to_string(),
            year,
            year_label: year.to_string(),
            title: "Nacimiento".to_string(),
            description: trim_to_option(birth_date.as_deref()),
            place: trim_to_option(birth_place.as_deref()),
            source_url: None,
            historical_scope: None,
        });
    }

    if let Some(year) = death_year {
        timeline.push(TimelineEntry {
            entry_type: "person_life".to_string(),
            year,
            year_label: year.to_string(),
            title: "Fallecimiento".to_string(),
            description: trim_to_option(death_date.as_deref()),
            place: trim_to_option(death_place.as_deref()),
            source_url: None,
            historical_scope: None,
        });
    }

    let fact_rows = person_facts::list_person_facts(conn, person_id)
        .with_context(|| format!("list compatible timeline facts for {person_id}"))?;

    for row in fact_rows {
        let fact_type = row.fact_type;
        let date_original = row.date_original;
        let place_original = row.place_original;
        let Some(year) = date_original
            .as_deref()
            .and_then(|s| extract_year_i32(s).map(i64::from))
        else {
            continue;
        };

        let (fact_label, _fact_group) = fact_label_group(&fact_type);
        timeline.push(TimelineEntry {
            entry_type: "person_fact".to_string(),
            year,
            year_label: year.to_string(),
            title: fact_label,
            description: trim_to_option(date_original.as_deref()),
            place: trim_to_option(place_original.as_deref()),
            source_url: row.fact_url,
            historical_scope: None,
        });
    }

    add_family_timeline_events(conn, person_id, &mut timeline)?;

    // Historical events are NOT included here — load them on-demand via get_person_historical_events.

    timeline.sort_by(|left, right| {
        left.year
            .cmp(&right.year)
            .then_with(|| left.entry_type.cmp(&right.entry_type))
    });
    timeline.truncate(500);

    Ok(Some(timeline))
}

fn add_family_timeline_events(
    conn: &Connection,
    person_id: &str,
    timeline: &mut Vec<TimelineEntry>,
) -> Result<()> {
    let mut family_stmt = conn
        .prepare(
            "
            SELECT r.relation_type,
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
                   p.birth_date, p.birth_place, p.death_date, p.death_place
            FROM relationships r
            JOIN persons p ON p.person_id = r.related_person_id
            WHERE r.person_id = ?1
            ORDER BY
                CASE r.relation_type
                    WHEN 'father' THEN 0
                    WHEN 'mother' THEN 1
                    WHEN 'spouse' THEN 2
                    WHEN 'spouses' THEN 2
                    WHEN 'child' THEN 3
                    WHEN 'children' THEN 3
                    ELSE 4
                END,
                coalesce(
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
                    p.person_id
                ),
                p.person_id
            ",
        )
        .context("prepare get_person_timeline family events")?;

    let family_rows = family_stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })
        .context("query get_person_timeline family events")?;

    for row in family_rows {
        let (
            relation_type,
            related_person_id,
            name,
            rel_birth_date,
            rel_birth_place,
            rel_death_date,
            rel_death_place,
        ) = row.context("decode get_person_timeline family row")?;
        let Some(relation_label) = family_relation_label(&relation_type) else {
            continue;
        };
        let display_name =
            trim_to_option(name.as_deref()).unwrap_or_else(|| related_person_id.clone());

        if let Some(year) = rel_birth_date
            .as_deref()
            .and_then(|s| extract_year_i32(s).map(i64::from))
        {
            timeline.push(TimelineEntry {
                entry_type: "family_event".to_string(),
                year,
                year_label: year.to_string(),
                title: format!("Nacimiento de {relation_label}: {display_name}"),
                description: trim_to_option(rel_birth_date.as_deref()),
                place: trim_to_option(rel_birth_place.as_deref()),
                source_url: None,
                historical_scope: None,
            });
        }

        if let Some(year) = rel_death_date
            .as_deref()
            .and_then(|s| extract_year_i32(s).map(i64::from))
        {
            timeline.push(TimelineEntry {
                entry_type: "family_event".to_string(),
                year,
                year_label: year.to_string(),
                title: format!("Fallecimiento de {relation_label}: {display_name}"),
                description: trim_to_option(rel_death_date.as_deref()),
                place: trim_to_option(rel_death_place.as_deref()),
                source_url: None,
                historical_scope: None,
            });
        }
    }

    Ok(())
}

/// Count how many historical events exist for a person's lifetime (cheap, for showing/hiding the toggle).
pub fn count_person_historical_events(conn: &Connection, person_id: &str, lang: &str) -> usize {
    let (birth_year, death_year) = match resolve_person_life_years(conn, person_id) {
        Ok(v) => v,
        Err(_) => return 0,
    };
    let Some(birth_year) = birth_year else {
        return 0;
    };
    let current_year = query_current_year(conn).unwrap_or(2025);
    let end_year = death_year.unwrap_or(current_year);

    conn.query_row(
        "SELECT COUNT(*) FROM historical_events WHERE start_year >= ?1 AND start_year <= ?2 AND lang = ?3",
        params![birth_year, end_year, lang],
        |row| row.get::<_, i64>(0),
    )
    .unwrap_or(0) as usize
}

/// Load historical events for a person on-demand (keyed by their birth/death years).
pub fn get_person_historical_events(
    conn: &Connection,
    person_id: &str,
    lang: &str,
) -> Result<Vec<TimelineEntry>> {
    let (birth_year, death_year) = resolve_person_life_years(conn, person_id)?;
    let Some(birth_year) = birth_year else {
        return Ok(vec![]);
    };
    let current_year = query_current_year(conn)?;
    let end_year = death_year.unwrap_or(current_year);

    let mut entries = Vec::new();
    add_historical_timeline_events(conn, birth_year, end_year, lang, &mut entries)?;
    entries.sort_by_key(|e| e.year);
    Ok(entries)
}

fn add_historical_timeline_events(
    conn: &Connection,
    birth_year: i64,
    end_year: i64,
    lang: &str,
    timeline: &mut Vec<TimelineEntry>,
) -> Result<()> {
    let mut historical_stmt = conn
        .prepare(
            "
            SELECT title, description, start_year, source_url, scope
            FROM historical_events
            WHERE start_year >= ?1 AND start_year <= ?2 AND lang = ?3
            ORDER BY start_year
            LIMIT 100
            ",
        )
        .context("prepare get_person_timeline historical events")?;

    let historical_rows = historical_stmt
        .query_map(
            params![birth_year.saturating_sub(5), end_year.saturating_add(5), lang],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .context("query get_person_timeline historical events")?;

    for row in historical_rows {
        let (title, description, year, source_url, scope) =
            row.context("decode get_person_timeline historical row")?;
        timeline.push(TimelineEntry {
            entry_type: "historical_event".to_string(),
            year,
            year_label: year.to_string(),
            title,
            description: trim_to_option(description.as_deref()),
            place: None,
            source_url: trim_to_option(source_url.as_deref()),
            historical_scope: Some(scope),
        });
    }

    Ok(())
}

fn query_current_year(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT CAST(strftime('%Y', 'now') AS INTEGER)", [], |row| {
        row.get(0)
    })
    .context("query current year")
}

fn family_relation_label(relation_type: &str) -> Option<&'static str> {
    match relation_type {
        "father" => Some("padre"),
        "mother" => Some("madre"),
        "spouse" | "spouses" => Some("cónyuge"),
        "child" | "children" => Some("hijo/a"),
        _ => None,
    }
}

fn fact_label_group(fact_type: &str) -> (String, String) {
    match fact_type {
        "birth" => ("Birth".to_string(), "standard".to_string()),
        "http://gedcomx.org/Birth" => ("Birth".to_string(), "standard".to_string()),
        "death" => ("Death".to_string(), "standard".to_string()),
        "http://gedcomx.org/Death" => ("Death".to_string(), "standard".to_string()),
        "marriage" => ("Marriage".to_string(), "standard".to_string()),
        "http://gedcomx.org/Marriage" => ("Marriage".to_string(), "standard".to_string()),
        "divorce" => ("Divorce".to_string(), "standard".to_string()),
        "http://gedcomx.org/Divorce" => ("Divorce".to_string(), "standard".to_string()),
        "burial" => ("Burial".to_string(), "standard".to_string()),
        "http://gedcomx.org/Burial" => ("Burial".to_string(), "standard".to_string()),
        "residence" => ("Residence".to_string(), "standard".to_string()),
        "http://gedcomx.org/Residence" => ("Residence".to_string(), "standard".to_string()),
        "occupation" => ("Occupation".to_string(), "standard".to_string()),
        "http://gedcomx.org/Occupation" => ("Occupation".to_string(), "standard".to_string()),
        "education" => ("Education".to_string(), "standard".to_string()),
        "http://gedcomx.org/Education" => ("Education".to_string(), "standard".to_string()),
        "religion" => ("Religion".to_string(), "standard".to_string()),
        "http://gedcomx.org/Religion" => ("Religion".to_string(), "standard".to_string()),
        "military" => ("Military".to_string(), "standard".to_string()),
        "http://gedcomx.org/Military" => ("Military".to_string(), "standard".to_string()),
        "emigration" => ("Emigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Emigration" => ("Emigration".to_string(), "standard".to_string()),
        "immigration" => ("Immigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Immigration" => ("Immigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Census" => ("Census".to_string(), "standard".to_string()),
        "http://gedcomx.org/Naturalization" => {
            ("Naturalization".to_string(), "standard".to_string())
        }
        "christening" => ("Christening".to_string(), "standard".to_string()),
        "http://gedcomx.org/Christening" => ("Christening".to_string(), "standard".to_string()),
        "http://gedcomx.org/Baptism" => ("Baptism".to_string(), "standard".to_string()),
        "http://gedcomx.org/Confirmation" => ("Confirmation".to_string(), "standard".to_string()),
        _ => {
            let last_segment = fact_type.rsplit('/').next().unwrap_or(fact_type).trim();
            let label = if last_segment.is_empty() {
                "Other"
            } else {
                last_segment
            };
            let group = if fact_type.starts_with("http://") || fact_type.starts_with("https://") {
                "custom"
            } else {
                "other"
            };
            (label.to_string(), group.to_string())
        }
    }
}
