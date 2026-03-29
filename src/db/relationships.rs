use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::relationship::{RelationshipDraft, RelationshipFact};

// ---------------------------------------------------------------------------
// Escritura
// ---------------------------------------------------------------------------

/// Creates a typed relationship between two people.
///
/// La tabla `relationships` usa la PK compuesta `(person_id, relation_type, related_person_id)`.
/// For `Couple`, insert two symmetric rows so both people
/// can find each other as spouses.
///
/// Returns an error if the relationship already exists (without `override_existing`).
pub fn create_relationship_typed(conn: &Connection, draft: &RelationshipDraft) -> Result<()> {
    ensure_person_exists(conn, &draft.person1_id, "person1")?;
    ensure_person_exists(conn, &draft.person2_id, "person2")?;

    if relationship_exists(
        conn,
        &draft.person1_id,
        draft.db_relation_type(),
        &draft.person2_id,
    )? {
        return Err(anyhow::anyhow!(
            "relationship {:?} already exists between {} and {}",
            draft.relationship_type,
            draft.person1_id,
            draft.person2_id,
        ));
    }

    let now = super::events::utc_now();

    // Direct row: person1 → person2
    conn.execute(
        "
        INSERT OR IGNORE INTO relationships
            (person_id, relation_type, related_person_id, value_json, updated_at)
        VALUES (?1, ?2, ?3, '{}', ?4)
        ",
        params![
            draft.person1_id,
            draft.db_relation_type(),
            draft.person2_id,
            now,
        ],
    )
    .context("insert relationship (direct)")?;

    // For couples we insert the inverse row so search is symmetric.
    // Handle both "spouse" (legacy) and "spouses" (current convention).
    if matches!(draft.db_relation_type(), "spouse" | "spouses") {
        conn.execute(
            "
            INSERT OR IGNORE INTO relationships
                (person_id, relation_type, related_person_id, value_json, updated_at)
            VALUES (?1, ?2, ?3, '{}', ?4)
            ",
            params![
                draft.person2_id,
                draft.db_relation_type(),
                draft.person1_id,
                now,
            ],
        )
        .context("insert relationship (inverse spouse)")?;
    }

    // For father-child: determine whether the parent is 'father' or 'mother' by gender,
    // or use 'parent' as fallback if gender is unavailable.
    // Handle both "child" (legacy) and "children" (current convention).
    if matches!(draft.db_relation_type(), "child" | "children") {
        // Lookup parent gender to store a precise inverse type
        let parent_gender: Option<String> = conn
            .query_row(
                "SELECT gender FROM persons WHERE person_id = ?1",
                params![draft.person1_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .unwrap_or(None)
            .flatten();

        let inverse_type: &str = match parent_gender.as_deref() {
            Some(g) if g.eq_ignore_ascii_case("m") => "father",
            Some(g) if g.eq_ignore_ascii_case("f") => "mother",
            _ => "parent",
        };

        conn.execute(
            "
            INSERT OR IGNORE INTO relationships
                (person_id, relation_type, related_person_id, value_json, updated_at)
            VALUES (?1, ?2, ?3, '{}', ?4)
            ",
            params![draft.person2_id, inverse_type, draft.person1_id, now,],
        )
        .context("insert relationship (inverse parent)")?;
    }

    // Relationship facts
    for fact in &draft.facts {
        insert_relationship_fact(
            conn,
            &draft.person1_id,
            draft.db_relation_type(),
            &draft.person2_id,
            fact,
        )
        .context("insert relationship fact")?;
    }

    Ok(())
}

/// Idempotent upsert of a raw relationship row.
///
/// Used by import pipelines (GEDCOM, FamilySearch) that need to insert
/// relationships without the full `RelationshipDraft` ceremony.
pub fn upsert_relationship(
    conn: &Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
    now: &str,
) -> Result<()> {
    conn.execute(
        "
        INSERT INTO relationships(
            person_id, relation_type, related_person_id,
            value_json, fs_relationship_id, updated_at
        )
        VALUES(?1, ?2, ?3, '{}', NULL, ?4)
        ON CONFLICT(person_id, relation_type, related_person_id) DO UPDATE SET
            value_json = excluded.value_json,
            updated_at = excluded.updated_at
        ",
        params![person_id, relation_type, related_person_id, now],
    )
    .with_context(|| {
        format!("upsert relationship {person_id}:{relation_type}:{related_person_id}")
    })?;
    Ok(())
}

fn ensure_person_exists(conn: &Connection, person_id: &str, role: &str) -> Result<()> {
    let exists = conn
        .query_row(
            "SELECT 1 FROM persons WHERE person_id = ?1",
            params![person_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .with_context(|| format!("lookup {role} person {person_id}"))?;

    anyhow::ensure!(
        exists.is_some(),
        "cannot create relationship: {role} does not exist ({person_id})"
    );

    Ok(())
}

/// Inserta un hecho en `relationship_facts`.
pub fn insert_relationship_fact(
    conn: &Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
    fact: &RelationshipFact,
) -> Result<i64> {
    let date_norm = fact.date_normalized.as_ref().map(|d| d.to_db_str());
    let qualifier = fact.date_qualifier.as_ref().map(|q| q.as_db_str());

    conn.execute(
        "
        INSERT INTO relationship_facts
            (person_id, relation_type, related_person_id,
             fact_type, date_original, date_normalized, date_qualifier,
             place_original, place_normalized)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ",
        params![
            person_id,
            relation_type,
            related_person_id,
            fact.fact_type.as_db_str(),
            fact.date_original,
            date_norm,
            qualifier,
            fact.place_original,
            fact.place_normalized,
        ],
    )
    .context("insert relationship_fact")?;
    Ok(conn.last_insert_rowid())
}

// ---------------------------------------------------------------------------
// Read / verification
// ---------------------------------------------------------------------------

/// Returns `true` if a relationship with that composite PK already exists.
pub fn relationship_exists(
    conn: &Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
) -> Result<bool> {
    let count: i64 = conn
        .query_row(
            "
            SELECT COUNT(*) FROM relationships
            WHERE person_id = ?1
              AND relation_type = ?2
              AND related_person_id = ?3
            ",
            params![person_id, relation_type, related_person_id],
            |row| row.get(0),
        )
        .context("check relationship_exists")?;
    Ok(count > 0)
}

/// Lists relationships for a person by type.
pub fn list_relationships_for(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<RelationshipSummary>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT person_id, relation_type, related_person_id, updated_at
            FROM relationships
            WHERE person_id = ?1
            ORDER BY relation_type, related_person_id
            ",
        )
        .context("prepare list_relationships_for")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(RelationshipSummary {
                person_id: row.get(0)?,
                relation_type: row.get(1)?,
                related_person_id: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })
        .context("query list_relationships_for")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_relationships_for")?;

    Ok(rows)
}

#[derive(Debug, Clone)]
pub struct RelationshipSummary {
    pub person_id: String,
    pub relation_type: String,
    pub related_person_id: String,
    pub updated_at: String,
}

/// Deletes a link between two people and its symmetric inverse.
///
/// - `relation_type` is the stored type for person_id->related_person_id
///   (e.g. "spouse", "child", "parent").
/// - The inverse is computed automatically:
///   spouse↔spouse, child↔parent, parent↔child.
/// - Also deletes associated `relationship_facts`.
pub fn delete_relationship_pair(
    conn: &Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
) -> Result<()> {
    // Facts on the direct side
    conn.execute(
        "DELETE FROM relationship_facts
         WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
        params![person_id, relation_type, related_person_id],
    )
    .context("delete relationship_facts (direct)")?;

    // Direct row
    conn.execute(
        "DELETE FROM relationships
         WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
        params![person_id, relation_type, related_person_id],
    )
    .context("delete relationship (direct)")?;

    // For parent-child, the inverse may be "parent", "father", or "mother"
    // depending on when the link was created. We remove all possible variants.
    let inverse_types: Vec<&str> = match relation_type {
        "spouse" | "spouses" => vec!["spouse", "spouses"],
        "child" | "children" => vec!["parent", "father", "mother"],
        "parent" | "father" | "mother" => vec!["child", "children"],
        other => vec![other],
    };

    for inv in &inverse_types {
        // Facts on the inverse side
        conn.execute(
            "DELETE FROM relationship_facts
             WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
            params![related_person_id, inv, person_id],
        )
        .context("delete relationship_facts (inverse)")?;

        // Inverse row
        conn.execute(
            "DELETE FROM relationships
             WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
            params![related_person_id, inv, person_id],
        )
        .context("delete relationship (inverse)")?;
    }

    Ok(())
}

// ============================================================================
// Type aliases and repository wrappers
// ============================================================================

/// Alias for compatibility with repository trait.
pub type RelationshipRow = RelationshipSummary;

/// Get a single relationship. Wrapper for repository trait.
pub fn get_relationship(
    conn: &Connection,
    person1_id: &str,
    relation_type: &str,
    person2_id: &str,
) -> Result<Option<RelationshipRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT person_id, relation_type, related_person_id, updated_at
             FROM relationships
             WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
        )
        .context("prepare get_relationship")?;

    stmt.query_row(params![person1_id, relation_type, person2_id], |row| {
        Ok(RelationshipSummary {
            person_id: row.get(0)?,
            relation_type: row.get(1)?,
            related_person_id: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })
    .optional()
    .context("query get_relationship")
}

/// List relationships for a person. Wrapper for repository trait.
pub fn list_relationships(conn: &Connection, person_id: &str) -> Result<Vec<RelationshipRow>> {
    list_relationships_for(conn, person_id)
}

/// Delete a relationship by components. Wrapper for repository trait.
pub fn delete_relationship(
    conn: &Connection,
    person1_id: &str,
    relation_type: &str,
    person2_id: &str,
) -> Result<()> {
    delete_relationship_pair(conn, person1_id, relation_type, person2_id)
}
