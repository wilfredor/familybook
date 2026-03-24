use std::collections::{BTreeMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::Serialize;
use serde_json::Value;

use crate::db::people::decorate_portrait_url;

#[derive(Debug, Serialize, Clone)]
pub struct PersonDetail {
    pub person: PersonDetailPerson,
    pub facts: Vec<PersonFact>,
    pub relationships: Vec<RelationshipRow>,
    pub grouped_relationships: BTreeMap<String, Vec<GroupedRelationship>>,
    pub related_people: BTreeMap<String, RelatedPersonSummary>,
    pub stats: PersonDetailStats,
    pub biography: Option<PersonBiography>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonDetailPerson {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    pub updated_at: String,
    pub last_fetched_at: Option<String>,
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    pub portrait_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonFact {
    pub seq: i64,
    pub fact_type: String,
    pub fact_label: String,
    pub fact_group: String,
    pub date_original: Option<String>,
    pub place_original: Option<String>,
    pub fact_value: Option<String>,
    pub fact_url: Option<String>,
    pub has_visible_value: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct RelationshipRow {
    pub relation_type: String,
    pub related_person_id: String,
    pub fs_relationship_id: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct GroupedRelationship {
    pub relation_type: String,
    pub related_person_id: String,
    pub fs_relationship_id: Option<String>,
    pub related_person: Option<RelatedPersonSummary>,
}

#[derive(Debug, Serialize, Clone)]
pub struct RelatedPersonSummary {
    pub person_id: String,
    pub name: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    pub portrait_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonDetailStats {
    pub facts: usize,
    pub relationships: usize,
    pub parents: usize,
    pub spouses: usize,
    pub children: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonBiography {
    pub text: String,
    pub source: String,
    pub label: String,
}

pub fn get_person_detail(conn: &Connection, person_id: &str) -> Result<Option<PersonDetail>> {
    let Some(person) = load_person_detail_person(conn, person_id)
        .with_context(|| format!("load person row for {person_id}"))?
    else {
        return Ok(None);
    };

    let facts = list_person_detail_facts(conn, person_id)
        .with_context(|| format!("list facts for {person_id}"))?;
    let note_rows = list_person_detail_notes(conn, person_id)
        .with_context(|| format!("list notes for {person_id}"))?;
    let relationships = list_person_detail_relationships(conn, person_id)
        .with_context(|| format!("list relationships for {person_id}"))?;
    let related_ids = collect_related_ids(&relationships);
    let related_people = list_related_people(conn, &related_ids)
        .with_context(|| format!("list related people for {person_id}"))?;

    let mut grouped_relationships: BTreeMap<String, Vec<GroupedRelationship>> = BTreeMap::new();
    grouped_relationships.insert("father".to_string(), Vec::new());
    grouped_relationships.insert("mother".to_string(), Vec::new());
    grouped_relationships.insert("parent".to_string(), Vec::new()); // generic (gender unknown)
    grouped_relationships.insert("spouses".to_string(), Vec::new());
    grouped_relationships.insert("children".to_string(), Vec::new());

    for rel in &relationships {
        let group_key = normalize_relation_group(&rel.relation_type);
        let grouped = GroupedRelationship {
            relation_type: rel.relation_type.clone(),
            related_person_id: rel.related_person_id.clone(),
            fs_relationship_id: rel.fs_relationship_id.clone(),
            related_person: related_people.get(&rel.related_person_id).cloned(),
        };

        grouped_relationships
            .entry(group_key)
            .or_default()
            .push(grouped);
    }

    let stats = PersonDetailStats {
        facts: facts.len(),
        relationships: relationships.len(),
        parents: grouped_relationships.get("father").map_or(0, Vec::len)
            + grouped_relationships.get("mother").map_or(0, Vec::len)
            + grouped_relationships.get("parent").map_or(0, Vec::len),
        spouses: grouped_relationships.get("spouses").map_or(0, Vec::len),
        children: grouped_relationships.get("children").map_or(0, Vec::len),
    };

    let biography = extract_biography(&facts, &note_rows);

    Ok(Some(PersonDetail {
        person,
        facts,
        relationships,
        grouped_relationships,
        related_people,
        stats,
        biography,
    }))
}

fn load_person_detail_person(
    conn: &Connection,
    person_id: &str,
) -> Result<Option<PersonDetailPerson>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT p.person_id, p.name, p.gender, p.lifespan,
                   p.birth_date, p.birth_place, p.death_date, p.death_place,
                   p.updated_at, pss.last_fetched_at,
                   (
                       SELECT mi.local_path
                       FROM media_items mi
                       WHERE mi.person_id = p.person_id
                         AND mi.media_role = 'portrait'
                         AND mi.local_path IS NOT NULL
                       ORDER BY mi.updated_at DESC
                       LIMIT 1
                   ) AS portrait_local_path,
                   CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub
            FROM persons p
            LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
            WHERE p.person_id = ?1
            ",
        )
        .context("prepare get_person_detail person")?;

    stmt.query_row(params![person_id], |row| {
        let portrait_local_path: Option<String> = row.get(10)?;
        let portrait_url = decorate_portrait_url(portrait_local_path.as_deref());
        Ok(PersonDetailPerson {
            person_id: row.get(0)?,
            name: row.get(1)?,
            gender: row.get(2)?,
            lifespan: row.get(3)?,
            birth_date: row.get(4)?,
            birth_place: row.get(5)?,
            death_date: row.get(6)?,
            death_place: row.get(7)?,
            updated_at: row.get(8)?,
            last_fetched_at: row.get(9)?,
            is_stub: row.get(11)?,
            portrait_local_path,
            portrait_url,
        })
    })
    .optional()
    .context("query get_person_detail person")
}

fn list_person_detail_facts(conn: &Connection, person_id: &str) -> Result<Vec<PersonFact>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT seq, fact_type, date_original, place_original, value_json
            FROM person_facts
            WHERE person_id = ?1
            ORDER BY seq
            ",
        )
        .context("prepare get_person_detail facts")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?
                    .unwrap_or_else(|| "{}".to_string()),
            ))
        })
        .context("query get_person_detail facts")?;

    let mut out = Vec::new();
    for row in rows {
        let (seq, fact_type, date_original, place_original, value_json) =
            row.context("decode get_person_detail facts row")?;
        if let Some(normalized) = normalize_fact(
            seq,
            &fact_type,
            date_original.as_deref(),
            place_original.as_deref(),
            &value_json,
        ) {
            out.push(normalized);
        }
    }
    Ok(out)
}

fn list_person_detail_notes(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<(Option<String>, Option<String>)>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT subject, text_value
            FROM person_notes
            WHERE person_id = ?1
            ORDER BY updated_at DESC, note_key
            ",
        )
        .context("prepare get_person_detail notes")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })
        .context("query get_person_detail notes")?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.context("decode get_person_detail notes row")?);
    }
    Ok(out)
}

fn list_person_detail_relationships(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<RelationshipRow>> {
    // Query direct relationships PLUS inferred reverse relationships so that
    // stub / partially-synced people still show their family graph.
    let mut stmt = conn
        .prepare(
            "
            SELECT relation_type, related_person_id, fs_relationship_id
            FROM relationships
            WHERE person_id = ?1

            UNION

            -- Inferred parents: someone lists ?1 as their child;
            -- use their gender to pick father/mother/parent.
            SELECT
                CASE COALESCE(p.gender, '')
                    WHEN 'Male'   THEN 'father'
                    WHEN 'Female' THEN 'mother'
                    ELSE               'parent'
                END AS relation_type,
                r.person_id        AS related_person_id,
                r.fs_relationship_id
            FROM relationships r
            JOIN persons p ON p.person_id = r.person_id
            WHERE r.related_person_id = ?1
              AND r.relation_type = 'children'

            UNION

            -- Inferred children: someone lists ?1 as their father/mother/parent
            SELECT
                'children'         AS relation_type,
                r.person_id        AS related_person_id,
                r.fs_relationship_id
            FROM relationships r
            WHERE r.related_person_id = ?1
              AND r.relation_type IN ('father', 'mother', 'parent')

            UNION

            -- Inferred spouses: someone lists ?1 as their spouse
            SELECT
                'spouses'          AS relation_type,
                r.person_id        AS related_person_id,
                r.fs_relationship_id
            FROM relationships r
            WHERE r.related_person_id = ?1
              AND r.relation_type = 'spouses'

            ORDER BY relation_type, related_person_id
            ",
        )
        .context("prepare get_person_detail relationships")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(RelationshipRow {
                relation_type: row.get(0)?,
                related_person_id: row.get(1)?,
                fs_relationship_id: row.get(2)?,
            })
        })
        .context("query get_person_detail relationships")?;

    let raw = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_person_detail relationships")?;

    // Deduplicate by (relation_type, related_person_id): UNION deduplicates only when all
    // columns match, so rows with the same pair but different fs_relationship_id (one NULL,
    // one non-NULL) would appear twice. Keep the first occurrence for each pair.
    let mut seen = HashSet::new();
    let deduped = raw
        .into_iter()
        .filter(|r| seen.insert((r.relation_type.clone(), r.related_person_id.clone())))
        .collect();
    Ok(deduped)
}

fn collect_related_ids(relationships: &[RelationshipRow]) -> Vec<String> {
    let mut related_ids = Vec::new();
    for rel in relationships {
        if !related_ids.iter().any(|id| id == &rel.related_person_id) {
            related_ids.push(rel.related_person_id.clone());
        }
    }
    related_ids
}

fn list_related_people(
    conn: &Connection,
    related_ids: &[String],
) -> Result<BTreeMap<String, RelatedPersonSummary>> {
    if related_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let placeholders = vec!["?"; related_ids.len()].join(", ");
    let sql = format!(
        "
        SELECT p.person_id, p.name, p.lifespan, p.birth_date, p.death_date,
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
        WHERE p.person_id IN ({placeholders})
        "
    );

    let mut stmt = conn
        .prepare(&sql)
        .context("prepare get_person_detail related_people")?;
    let rows = stmt
        .query_map(params_from_iter(related_ids.iter()), |row| {
            let portrait_local_path: Option<String> = row.get(6)?;
            let portrait_url = decorate_portrait_url(portrait_local_path.as_deref());
            Ok(RelatedPersonSummary {
                person_id: row.get(0)?,
                name: row.get(1)?,
                lifespan: row.get(2)?,
                birth_date: row.get(3)?,
                death_date: row.get(4)?,
                is_stub: row.get(5)?,
                portrait_local_path,
                portrait_url,
            })
        })
        .context("query get_person_detail related_people")?;

    let mut map = BTreeMap::new();
    for row in rows {
        let person = row.context("decode get_person_detail related_people row")?;
        map.insert(person.person_id.clone(), person);
    }
    Ok(map)
}

fn normalize_fact(
    seq: i64,
    fact_type: &str,
    date_original: Option<&str>,
    place_original: Option<&str>,
    value_json: &str,
) -> Option<PersonFact> {
    let fact_type = fact_type.trim().to_string();
    let (fact_label, fact_group) = fact_label_group(&fact_type);
    let date_original = trim_to_option(date_original);
    let place_original = trim_to_option(place_original);
    let (fact_value, fact_url) = extract_fact_value(value_json);
    let has_visible_value =
        date_original.is_some() || place_original.is_some() || fact_value.is_some();

    if !has_visible_value {
        return None;
    }

    Some(PersonFact {
        seq,
        fact_type,
        fact_label,
        fact_group,
        date_original,
        place_original,
        fact_value,
        fact_url,
        has_visible_value,
    })
}

fn extract_fact_value(value_json: &str) -> (Option<String>, Option<String>) {
    let payload: Value = serde_json::from_str(value_json).unwrap_or_else(|e| {
        eprintln!("warn: malformed fact value_json: {e}");
        Value::Null
    });
    let raw_value = payload.get("value");

    let fact_value = match raw_value {
        Some(Value::String(v)) => trim_to_option(Some(v.as_str())),
        Some(Value::Object(map)) => {
            if let Some(Value::String(v)) = map.get("text") {
                trim_to_option(Some(v.as_str()))
            } else if let Some(Value::String(v)) = map.get("value") {
                trim_to_option(Some(v.as_str()))
            } else {
                None
            }
        }
        _ => None,
    };

    let fact_url = fact_value.as_ref().and_then(|v| {
        if v.starts_with("http://") || v.starts_with("https://") {
            Some(v.clone())
        } else {
            None
        }
    });

    (fact_value, fact_url)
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

fn extract_biography(
    facts: &[PersonFact],
    note_rows: &[(Option<String>, Option<String>)],
) -> Option<PersonBiography> {
    for fact in facts {
        let is_life_sketch =
            fact.fact_type.contains("LifeSketch") || fact.fact_label == "Life Sketch";
        if !is_life_sketch {
            continue;
        }

        if let Some(text) = clean_text_block(fact.fact_value.as_deref()) {
            return Some(PersonBiography {
                text,
                source: "life_sketch".to_string(),
                label: if fact.fact_label.trim().is_empty() {
                    "Life Sketch".to_string()
                } else {
                    fact.fact_label.clone()
                },
            });
        }
    }

    let mut first_note: Option<PersonBiography> = None;
    for (subject, text_value) in note_rows {
        let Some(text) = clean_text_block(text_value.as_deref()) else {
            continue;
        };

        let label = trim_to_option(subject.as_deref()).unwrap_or_else(|| "Note".to_string());
        let candidate = PersonBiography {
            text,
            source: "note".to_string(),
            label,
        };

        if first_note.is_none() {
            first_note = Some(candidate.clone());
        }

        let lower_subject = subject.as_deref().unwrap_or_default().to_ascii_lowercase();
        if lower_subject.contains("sketch") || lower_subject.contains("bio") {
            return Some(candidate);
        }
    }

    first_note
}

fn clean_text_block(value: Option<&str>) -> Option<String> {
    let text = trim_to_option(value)?;
    let mut out = String::new();
    let mut blank_run = 0usize;
    for raw_line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let line = raw_line.trim_end();
        if line.is_empty() {
            blank_run += 1;
            if blank_run <= 2 {
                out.push('\n');
            }
            continue;
        }

        blank_run = 0;
        out.push_str(line);
        out.push('\n');
    }

    trim_to_option(Some(out.trim_end()))
}

fn normalize_relation_group(relation_type: &str) -> String {
    match relation_type {
        "father" => "father".to_string(),
        "mother" => "mother".to_string(),
        "parent" => "parent".to_string(), // generic parent (gender unknown or unset)
        "spouse" | "spouses" => "spouses".to_string(),
        "child" | "children" => "children".to_string(),
        _ => relation_type.to_string(),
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
