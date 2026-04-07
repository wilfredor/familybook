use anyhow::{Context, Result};
use rusqlite::{Connection, params};

use crate::domain::person::{DateQualifier, FactType, NormalizedDate, PersonFact};

// ---------------------------------------------------------------------------
// Row type
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PersonFactRow {
    pub id: i64,
    pub person_id: String,
    pub fact_type: String,
    pub date_original: Option<String>,
    pub date_normalized: Option<String>,
    pub date_qualifier: Option<String>,
    pub place_original: Option<String>,
    pub place_normalized: Option<String>,
    pub value: Option<String>,
    pub is_primary: bool,
    pub sort_order: i64,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonFactRow> {
    Ok(PersonFactRow {
        id: row.get(0)?,
        person_id: row.get(1)?,
        fact_type: row.get(2)?,
        date_original: row.get(3)?,
        date_normalized: row.get(4)?,
        date_qualifier: row.get(5)?,
        place_original: row.get(6)?,
        place_normalized: row.get(7)?,
        value: row.get(8)?,
        is_primary: row.get::<_, i64>(9)? != 0,
        sort_order: row.get(10)?,
    })
}

// ---------------------------------------------------------------------------
// Write
// ---------------------------------------------------------------------------

/// Inserts a structured vital fact and returns its `id`.
pub fn insert_person_fact(
    conn: &Connection,
    person_id: &str,
    fact: &PersonFact,
    sort_order: i64,
) -> Result<i64> {
    let date_norm_str = fact.date_normalized.as_ref().map(|d| d.to_db_str());
    let qualifier_str = fact.date_qualifier.as_ref().map(|q| q.as_db_str());
    let custom_type = match &fact.fact_type {
        FactType::Custom(s) => Some(s.clone()),
        _ => None,
    };
    let type_str = custom_type
        .as_deref()
        .unwrap_or_else(|| fact.fact_type.as_db_str());

    conn.execute(
        "
        INSERT INTO person_facts_v2
            (person_id, fact_type, date_original, date_normalized, date_qualifier,
             place_original, place_normalized, value, is_primary, sort_order)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ",
        params![
            person_id,
            type_str,
            fact.date_original,
            date_norm_str,
            qualifier_str,
            fact.place_original,
            fact.place_normalized,
            fact.value,
            fact.is_primary as i64,
            sort_order,
        ],
    )
    .context("insert person_facts_v2 row")?;
    Ok(conn.last_insert_rowid())
}

// ---------------------------------------------------------------------------
// Read
// ---------------------------------------------------------------------------

/// Lists all facts for a person, ordered by `sort_order`.
pub fn list_person_facts(conn: &Connection, person_id: &str) -> Result<Vec<PersonFactRow>> {
    let mut stmt = conn
        .prepare_cached(
            "
            SELECT id, person_id, fact_type, date_original, date_normalized,
                   date_qualifier, place_original, place_normalized, value,
                   is_primary, sort_order
            FROM person_facts_v2
            WHERE person_id = ?1
            ORDER BY sort_order ASC, id ASC
            ",
        )
        .context("prepare_cached list_person_facts")?;

    let rows = stmt
        .query_map(params![person_id], map_row)
        .context("query list_person_facts")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_person_facts")?;

    Ok(rows)
}

/// Devuelve el primer hecho de un tipo dado (p.ej. el nacimiento).
pub fn get_primary_fact(
    conn: &Connection,
    person_id: &str,
    fact_type: &str,
) -> Result<Option<PersonFactRow>> {
    let mut stmt = conn
        .prepare_cached(
            "
            SELECT id, person_id, fact_type, date_original, date_normalized,
                   date_qualifier, place_original, place_normalized, value,
                   is_primary, sort_order
            FROM person_facts_v2
            WHERE person_id = ?1 AND fact_type = ?2
            ORDER BY is_primary DESC, id ASC
            LIMIT 1
            ",
        )
        .context("prepare_cached get_primary_fact")?;

    let mut rows = stmt
        .query_map(params![person_id, fact_type], map_row)
        .context("query get_primary_fact")?;

    rows.next().transpose().context("map get_primary_fact row")
}

/// Insert a raw fact with only date_original, place_original, and value (no normalization).
/// Returns the new row id.
pub fn insert_raw_fact(
    conn: &Connection,
    person_id: &str,
    fact_type: &str,
    date_original: Option<&str>,
    place_original: Option<&str>,
    value: Option<&str>,
) -> Result<i64> {
    // Place after existing facts for this person
    let sort_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM person_facts_v2 WHERE person_id = ?1",
            params![person_id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    conn.execute(
        "INSERT INTO person_facts_v2
            (person_id, fact_type, date_original, place_original, value, is_primary, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
        params![
            person_id,
            fact_type,
            date_original,
            place_original,
            value,
            sort_order
        ],
    )
    .context("insert_raw_fact")?;
    Ok(conn.last_insert_rowid())
}

/// Update an existing fact row (by id). Only updates the editable user fields.
pub fn update_fact(
    conn: &Connection,
    id: i64,
    fact_type: &str,
    date_original: Option<&str>,
    place_original: Option<&str>,
    value: Option<&str>,
) -> Result<()> {
    conn.execute(
        "UPDATE person_facts_v2
         SET fact_type = ?2, date_original = ?3, place_original = ?4, value = ?5,
             updated_at = datetime('now')
         WHERE id = ?1",
        params![id, fact_type, date_original, place_original, value],
    )
    .context("update_fact")?;
    Ok(())
}

/// Delete a fact row by id.
pub fn delete_fact(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM person_facts_v2 WHERE id = ?1", params![id])
        .context("delete_fact")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Row -> domain conversion
// ---------------------------------------------------------------------------

impl From<PersonFactRow> for PersonFact {
    fn from(row: PersonFactRow) -> Self {
        let fact_type = match row.fact_type.as_str() {
            "birth" => FactType::Birth,
            "christening" => FactType::Christening,
            "death" => FactType::Death,
            "burial" => FactType::Burial,
            "marriage" => FactType::Marriage,
            "divorce" => FactType::Divorce,
            "residence" => FactType::Residence,
            "occupation" => FactType::Occupation,
            other => FactType::Custom(other.to_string()),
        };

        let date_normalized = row
            .date_normalized
            .as_deref()
            .and_then(parse_normalized_date);
        let date_qualifier = row.date_qualifier.as_deref().and_then(parse_qualifier);

        Self {
            fact_type,
            date_original: row.date_original,
            date_normalized,
            date_qualifier,
            place_original: row.place_original,
            place_normalized: row.place_normalized,
            value: row.value,
            is_primary: row.is_primary,
        }
    }
}

fn parse_normalized_date(s: &str) -> Option<NormalizedDate> {
    let parts: Vec<&str> = s.split('-').collect();
    let year = parts.first()?.parse::<i32>().ok()?;
    let month = parts.get(1).and_then(|m| m.parse::<u32>().ok());
    let day = parts.get(2).and_then(|d| d.parse::<u32>().ok());
    Some(NormalizedDate { year, month, day })
}

fn parse_qualifier(s: &str) -> Option<DateQualifier> {
    match s {
        "exact" => Some(DateQualifier::Exact),
        "about" => Some(DateQualifier::About),
        "estimated" => Some(DateQualifier::Estimated),
        "calculated" => Some(DateQualifier::Calculated),
        "before" => Some(DateQualifier::Before),
        "after" => Some(DateQualifier::After),
        _ => None,
    }
}
