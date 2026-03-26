use anyhow::{Result, bail};

use crate::domain::repository::{PersonRepository, SourceRepository};

/// Asocia una fuente existente a una persona, evitando duplicados.
///
/// `source_key` debe ser una clave ya presente en `person_sources`.
/// Si la persona ya tiene esa fuente, devuelve `Ok(())` sin insertar de nuevo.
///
/// # SOLID improvements
///
/// - **Single Responsibility**: raw SQL moved to `db::sources`; this function
///   contains only orchestration logic.
/// - **Dependency Inversion**: accepts repository traits instead of a concrete
///   `rusqlite::Connection`.
pub fn attach_source(
    repo: &(impl PersonRepository + SourceRepository),
    person_id: &str,
    source_key: &str,
) -> Result<()> {
    // Verificar que la persona existe
    if !repo.person_exists(person_id)? {
        bail!("persona no encontrada: {person_id}");
    }

    // Verificar duplicado de fuente (idempotente)
    if repo.is_source_attached(person_id, source_key)? {
        return Ok(());
    }

    repo.insert_source_link(person_id, source_key)?;
    Ok(())
}
