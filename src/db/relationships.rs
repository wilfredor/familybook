use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::relationship::{RelationshipDraft, RelationshipFact};

// ---------------------------------------------------------------------------
// Escritura
// ---------------------------------------------------------------------------

/// Crea una relación tipada entre dos personas.
///
/// La tabla `relationships` usa la PK compuesta `(person_id, relation_type, related_person_id)`.
/// Para `Couple` insertamos dos filas simétricas para que ambas personas
/// puedan encontrarse mutuamente como cónyuge.
///
/// Devuelve error si la relación ya existe (sin `override_existing`).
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
            "la relación {:?} ya existe entre {} y {}",
            draft.relationship_type,
            draft.person1_id,
            draft.person2_id,
        ));
    }

    let now = super::events::utc_now();

    // Fila directa: person1 → person2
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

    // Para pareja insertamos la fila inversa para que la busqueda sea simetrica.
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

    // Para padre-hijo: determinar si el padre es 'father' o 'mother' por genero,
    // o usar 'parent' como fallback si el genero no esta disponible.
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

    // Hechos de la relación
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
        "no se puede crear la relación: {role} no existe ({person_id})"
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
// Lectura / verificación
// ---------------------------------------------------------------------------

/// Devuelve `true` si ya existe una relación con esa PK compuesta.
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

/// Lista las relaciones de una persona por tipo.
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

/// Elimina un vínculo entre dos personas y su inverso simétrico.
///
/// - `relation_type` es el tipo almacenado para person_id→related_person_id
///   (ej. "spouse", "child", "parent").
/// - El inverso se calcula automáticamente:
///   spouse↔spouse, child↔parent, parent↔child.
/// - También elimina los `relationship_facts` asociados.
pub fn delete_relationship_pair(
    conn: &Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
) -> Result<()> {
    // Hechos del lado directo
    conn.execute(
        "DELETE FROM relationship_facts
         WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
        params![person_id, relation_type, related_person_id],
    )
    .context("delete relationship_facts (direct)")?;

    // Fila directa
    conn.execute(
        "DELETE FROM relationships
         WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
        params![person_id, relation_type, related_person_id],
    )
    .context("delete relationship (direct)")?;

    // Para parent-child, el inverso puede ser "parent", "father", o "mother"
    // dependiendo de cuando fue creado el vínculo. Eliminamos todos los posibles.
    let inverse_types: Vec<&str> = match relation_type {
        "spouse" | "spouses" => vec!["spouse", "spouses"],
        "child" | "children" => vec!["parent", "father", "mother"],
        "parent" | "father" | "mother" => vec!["child", "children"],
        other => vec![other],
    };

    for inv in &inverse_types {
        // Hechos del lado inverso
        conn.execute(
            "DELETE FROM relationship_facts
             WHERE person_id = ?1 AND relation_type = ?2 AND related_person_id = ?3",
            params![related_person_id, inv, person_id],
        )
        .context("delete relationship_facts (inverse)")?;

        // Fila inversa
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
