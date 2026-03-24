use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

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

#[allow(clippy::too_many_lines)]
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

    let birth_year = birth_date.as_deref().and_then(extract_year);
    let death_year = death_date.as_deref().and_then(extract_year);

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

    let mut facts_stmt = conn
        .prepare(
            "
            SELECT fact_type, date_original, place_original, value_json
            FROM person_facts
            WHERE person_id = ?1
            ORDER BY seq
            ",
        )
        .context("prepare get_person_timeline facts")?;

    let fact_rows = facts_stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?
                    .unwrap_or_else(|| "{}".to_string()),
            ))
        })
        .context("query get_person_timeline facts")?;

    for row in fact_rows {
        let (fact_type, date_original, place_original, value_json) =
            row.context("decode get_person_timeline facts row")?;
        let Some(year) = date_original.as_deref().and_then(extract_year) else {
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
            source_url: extract_fact_url(&value_json),
            historical_scope: None,
        });
    }

    let mut family_stmt = conn
        .prepare(
            "
            SELECT r.relation_type, p.person_id, p.name,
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
                coalesce(p.name, p.person_id),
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

        if let Some(year) = rel_birth_date.as_deref().and_then(extract_year) {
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

        if let Some(year) = rel_death_date.as_deref().and_then(extract_year) {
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

    if let Some(birth_year) = birth_year {
        let current_year =
            query_current_year(conn).context("query current year for get_person_timeline")?;
        let end_year = death_year.unwrap_or(current_year);

        let mut historical_stmt = conn
            .prepare(
                "
                SELECT title, description, start_year, source_url, scope
                FROM historical_events
                WHERE start_year >= ?1 AND start_year <= ?2
                ORDER BY start_year
                LIMIT 100
                ",
            )
            .context("prepare get_person_timeline historical events")?;

        let historical_rows = historical_stmt
            .query_map(
                params![birth_year.saturating_sub(5), end_year.saturating_add(5)],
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
    }

    timeline.sort_by(|left, right| {
        left.year
            .cmp(&right.year)
            .then_with(|| left.entry_type.cmp(&right.entry_type))
    });
    timeline.truncate(500);

    Ok(Some(timeline))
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

fn extract_fact_url(value_json: &str) -> Option<String> {
    let payload: Value = serde_json::from_str(value_json).unwrap_or(Value::Null);
    let raw_value = payload.get("value");

    let fact_value = match raw_value {
        Some(Value::String(value)) => trim_to_option(Some(value.as_str())),
        Some(Value::Object(map)) => {
            if let Some(Value::String(value)) = map.get("text") {
                trim_to_option(Some(value.as_str()))
            } else if let Some(Value::String(value)) = map.get("value") {
                trim_to_option(Some(value.as_str()))
            } else {
                None
            }
        }
        _ => None,
    };

    fact_value.and_then(|value| {
        if value.starts_with("http://") || value.starts_with("https://") {
            Some(value)
        } else {
            None
        }
    })
}

fn fact_label_group(fact_type: &str) -> (String, String) {
    match fact_type {
        "http://gedcomx.org/Birth" => ("Birth".to_string(), "standard".to_string()),
        "http://gedcomx.org/Death" => ("Death".to_string(), "standard".to_string()),
        "http://gedcomx.org/Marriage" => ("Marriage".to_string(), "standard".to_string()),
        "http://gedcomx.org/Divorce" => ("Divorce".to_string(), "standard".to_string()),
        "http://gedcomx.org/Burial" => ("Burial".to_string(), "standard".to_string()),
        "http://gedcomx.org/Residence" => ("Residence".to_string(), "standard".to_string()),
        "http://gedcomx.org/Occupation" => ("Occupation".to_string(), "standard".to_string()),
        "http://gedcomx.org/Education" => ("Education".to_string(), "standard".to_string()),
        "http://gedcomx.org/Religion" => ("Religion".to_string(), "standard".to_string()),
        "http://gedcomx.org/Military" => ("Military".to_string(), "standard".to_string()),
        "http://gedcomx.org/Emigration" => ("Emigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Immigration" => ("Immigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Census" => ("Census".to_string(), "standard".to_string()),
        "http://gedcomx.org/Naturalization" => {
            ("Naturalization".to_string(), "standard".to_string())
        }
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

fn trim_to_option(value: Option<&str>) -> Option<String> {
    let value = value?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn extract_year(s: &str) -> Option<i64> {
    s.split(|c: char| !c.is_ascii_digit()).find_map(|chunk| {
        if chunk.len() == 4 {
            chunk
                .parse::<i64>()
                .ok()
                .filter(|year| (1000..=2100).contains(year))
        } else {
            None
        }
    })
}
