use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone)]
pub struct RelationshipFactRow {
    pub id: i64,
    pub person_id: String,
    pub relation_type: String,
    pub related_person_id: String,
    pub fact_type: String,
    pub date_original: Option<String>,
    pub place_original: Option<String>,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RelationshipFactRow> {
    Ok(RelationshipFactRow {
        id: row.get(0)?,
        person_id: row.get(1)?,
        relation_type: row.get(2)?,
        related_person_id: row.get(3)?,
        fact_type: row.get(4)?,
        date_original: row.get(5)?,
        place_original: row.get(6)?,
    })
}

/// Load all relationship facts for a person (used for displaying marriage date/place).
pub fn list_for_person(conn: &Connection, person_id: &str) -> Result<Vec<RelationshipFactRow>> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT id, person_id, relation_type, related_person_id, fact_type,
                    date_original, place_original
             FROM relationship_facts
             WHERE person_id = ?1
             ORDER BY relation_type, id",
        )
        .context("prepare list_for_person relationship_facts")?;

    let rows = stmt
        .query_map(params![person_id], map_row)
        .context("query list_for_person relationship_facts")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_for_person relationship_facts")?;
    Ok(rows)
}

/// Upsert a marriage fact for a spouse relationship.
/// If a 'marriage' fact already exists for this pair, update it.
/// Returns the row id.
pub fn upsert_marriage_fact(
    conn: &Connection,
    person_id: &str,
    spouse_id: &str,
    date_original: Option<&str>,
    place_original: Option<&str>,
) -> Result<()> {
    // Check if row exists
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM relationship_facts
             WHERE person_id = ?1 AND relation_type = 'spouse'
               AND related_person_id = ?2 AND fact_type = 'marriage'
             LIMIT 1",
            params![person_id, spouse_id],
            |row| row.get(0),
        )
        .optional()
        .context("check existing marriage fact")?;

    if let Some(id) = existing {
        conn.execute(
            "UPDATE relationship_facts
             SET date_original = ?2, place_original = ?3
             WHERE id = ?1",
            params![id, date_original, place_original],
        )
        .context("update marriage fact")?;
    } else {
        conn.execute(
            "INSERT INTO relationship_facts
                (person_id, relation_type, related_person_id, fact_type,
                 date_original, place_original)
             VALUES (?1, 'spouse', ?2, 'marriage', ?3, ?4)",
            params![person_id, spouse_id, date_original, place_original],
        )
        .context("insert marriage fact")?;
    }
    Ok(())
}

/// Delete a marriage fact for a spouse pair.
pub fn delete_marriage_fact(conn: &Connection, person_id: &str, spouse_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM relationship_facts
         WHERE person_id = ?1 AND relation_type = 'spouse'
           AND related_person_id = ?2 AND fact_type = 'marriage'",
        params![person_id, spouse_id],
    )
    .context("delete marriage fact")?;
    Ok(())
}
