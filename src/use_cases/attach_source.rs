use anyhow::{Context, Result, bail};
use rusqlite::Connection;

use crate::db::events::utc_now;

/// Asocia una fuente existente a una persona, evitando duplicados.
///
/// `source_key` debe ser una clave ya presente en `person_sources`.
/// Si la persona ya tiene esa fuente, devuelve `Ok(())` sin insertar de nuevo.
pub fn attach_source(
    conn: &Connection,
    person_id: &str,
    source_key: &str,
) -> Result<()> {
    // Verificar que la persona existe
    let person_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM persons WHERE person_id = ?1)",
            [person_id],
            |row| row.get(0),
        )
        .context("verificar existencia de persona")?;

    if !person_exists {
        bail!("persona no encontrada: {person_id}");
    }

    // Verificar duplicado de fuente
    let already_attached: bool = conn
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM person_sources
                WHERE person_id = ?1 AND source_key = ?2
             )",
            [person_id, source_key],
            |row| row.get(0),
        )
        .context("verificar fuente existente")?;

    if already_attached {
        // Idempotente: no es un error, solo no hacemos nada
        return Ok(());
    }

    let now = utc_now();
    conn.execute(
        "
        INSERT INTO person_sources (person_id, source_key, title, citation, raw_json, updated_at)
        VALUES (?1, ?2, NULL, NULL, '{}', ?3)
        ",
        rusqlite::params![person_id, source_key, now],
    )
    .context("insertar person_source")?;

    Ok(())
}
