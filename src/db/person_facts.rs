use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde_json::Value;

use crate::db::person_facts_v2;

#[derive(Debug, Clone)]
pub struct UnifiedPersonFactRow {
    pub seq: i64,
    pub fact_type: String,
    pub date_original: Option<String>,
    pub place_original: Option<String>,
    pub fact_value: Option<String>,
    pub fact_url: Option<String>,
}

pub fn list_person_facts_compat(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<UnifiedPersonFactRow>> {
    let rows_v2 = person_facts_v2::list_person_facts(conn, person_id)
        .with_context(|| format!("list structured person facts for {person_id}"))?;

    if !rows_v2.is_empty() {
        return Ok(rows_v2.into_iter().map(map_v2_fact).collect());
    }

    list_legacy_person_facts(conn, person_id)
}

fn list_legacy_person_facts(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<UnifiedPersonFactRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT seq, fact_type, date_original, place_original, value_json
            FROM person_facts
            WHERE person_id = ?1
            ORDER BY seq
            ",
        )
        .context("prepare list legacy person facts")?;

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
        .with_context(|| format!("query legacy person facts for {person_id}"))?;

    let mut facts = Vec::new();
    for row in rows {
        let (seq, fact_type, date_original, place_original, value_json) =
            row.context("decode legacy person fact row")?;
        let (fact_value, fact_url) = extract_fact_value(&value_json);
        facts.push(UnifiedPersonFactRow {
            seq,
            fact_type,
            date_original,
            place_original,
            fact_value,
            fact_url,
        });
    }

    Ok(facts)
}

fn map_v2_fact(row: person_facts_v2::PersonFactRow) -> UnifiedPersonFactRow {
    let fact_value = trim_to_option(row.value.as_deref());
    let fact_url = fact_value.as_ref().and_then(as_http_url);

    UnifiedPersonFactRow {
        seq: row.sort_order,
        fact_type: row.fact_type,
        date_original: row.date_original.or(row.date_normalized),
        place_original: row.place_original.or(row.place_normalized),
        fact_value,
        fact_url,
    }
}

fn extract_fact_value(value_json: &str) -> (Option<String>, Option<String>) {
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

    let fact_url = fact_value.as_ref().and_then(as_http_url);
    (fact_value, fact_url)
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

fn as_http_url(value: &String) -> Option<String> {
    if value.starts_with("http://") || value.starts_with("https://") {
        Some(value.clone())
    } else {
        None
    }
}
