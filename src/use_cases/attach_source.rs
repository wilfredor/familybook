use anyhow::{Result, bail};

use crate::domain::repositories::{PersonRepository, SourceRepository};

/// Associates an existing source to a person, avoiding duplicates.
///
/// `source_key` must be a key already present in `person_sources`.
/// If the person already has that source, returns `Ok(())` without inserting again.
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
    // Verify that the person exists
    if !repo.person_exists(person_id)? {
        bail!("person not found: {person_id}");
    }

    // Verify source duplicate (idempotent)
    if repo.is_source_attached(person_id, source_key)? {
        return Ok(());
    }

    repo.insert_source_link(person_id, source_key)?;
    Ok(())
}
