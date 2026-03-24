use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::person::ExternalPersonId;

// ---------------------------------------------------------------------------
// Write
// ---------------------------------------------------------------------------

/// Crea o actualiza el ID externo de una persona para un sistema dado.
/// Si ya existe un registro para `(person_id, source_system)`, actualiza el `external_id`.
pub fn upsert_external_id(
    conn: &Connection,
    person_id: &str,
    ext: &ExternalPersonId,
) -> Result<()> {
    let now = super::events::utc_now();
    conn.execute(
        "
        INSERT INTO person_external_ids (person_id, source_system, external_id, synced_at)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(person_id, source_system)
        DO UPDATE SET external_id = excluded.external_id,
                      synced_at   = excluded.synced_at
        ",
        params![person_id, ext.source_system, ext.external_id, now],
    )
    .context("upsert person_external_id")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Read
// ---------------------------------------------------------------------------

/// Devuelve el ID externo de una persona en un sistema dado, o `None`.
pub fn get_external_id(
    conn: &Connection,
    person_id: &str,
    source_system: &str,
) -> Result<Option<String>> {
    conn.query_row(
        "
        SELECT external_id FROM person_external_ids
        WHERE person_id = ?1 AND source_system = ?2
        ",
        params![person_id, source_system],
        |row| row.get(0),
    )
    .optional()
    .context("get person_external_id")
}

/// Lista todos los IDs externos de una persona.
pub fn list_external_ids(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<ExternalPersonId>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT source_system, external_id
            FROM person_external_ids
            WHERE person_id = ?1
            ORDER BY source_system
            ",
        )
        .context("prepare list_external_ids")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(ExternalPersonId {
                source_system: row.get(0)?,
                external_id:   row.get(1)?,
            })
        })
        .context("query list_external_ids")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_external_ids")?;

    Ok(rows)
}

/// Busca el `person_id` local asociado a un ID externo dado.
/// Útil para evitar importar dos veces la misma persona de FamilySearch.
pub fn find_person_by_external_id(
    conn: &Connection,
    source_system: &str,
    external_id: &str,
) -> Result<Option<String>> {
    conn.query_row(
        "
        SELECT person_id FROM person_external_ids
        WHERE source_system = ?1 AND external_id = ?2
        LIMIT 1
        ",
        params![source_system, external_id],
        |row| row.get(0),
    )
    .optional()
    .context("find person by external_id")
}
