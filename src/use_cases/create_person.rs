use anyhow::{Context, Result, bail};

use super::find_duplicates::find_potential_duplicates;
use crate::domain::dto::{
    AddPersonContext, CreatePersonRequest, CreatePersonResponse, DuplicateConfidence,
    FindDuplicatesRequest,
};
use crate::domain::repositories::{ExternalIdRepository, PersonRepository, RelationshipRepository};
use crate::domain::validation::PersonValidator;

/// Creates a new person in the family tree.
///
/// Flow:
/// 1. Validate the draft (blocking errors -> immediate error).
/// 2. Find unresolved probable duplicates -> error if any.
/// 3. Insert the person (names, facts, notes).
/// 4. Create the family relationship if context requires it.
/// 5. Save external ID if present in the draft.
///
/// Returns the assigned `person_id` and the list of warnings.
///
/// # Dependency Inversion
///
/// This function depends on repository *traits* rather than on a concrete
/// `rusqlite::Connection`.  The caller is responsible for providing an
/// implementation (e.g. the SQLite adapter in `db::adapters`).
pub fn create_person_in_tree(
    repo: &(impl PersonRepository + RelationshipRepository + ExternalIdRepository),
    request: CreatePersonRequest,
) -> Result<CreatePersonResponse> {
    // 1. Domain validation
    let report = PersonValidator::validate(&request.draft);
    if !report.is_valid() {
        bail!(
            "validation failed: {}",
            report
                .blocking
                .iter()
                .map(|e| e.user_message())
                .collect::<Vec<_>>()
                .join("; ")
        );
    }

    // 2. Detection of unresolved probable duplicates
    let dup_req = FindDuplicatesRequest::from_draft(&request.draft);
    let candidates =
        find_potential_duplicates(repo, &dup_req).context("duplicate search before save")?;

    let unresolved: Vec<_> = candidates
        .iter()
        .filter(|c| {
            c.confidence == DuplicateConfidence::ProbableDuplicate
                && !request.override_duplicate_ids.contains(&c.person_id)
        })
        .collect();

    if !unresolved.is_empty() {
        let names: Vec<&str> = unresolved.iter().map(|c| c.full_name.as_str()).collect();
        bail!(
            "there are {} unresolved probable duplicate(s): {}. \
             Confirm that it is not the same person before saving.",
            unresolved.len(),
            names.join(", ")
        );
    }

    // 3. Create person
    let person_id = repo
        .create_person(&request.draft)
        .context("insert new person")?;

    // 4. Create family relationship if context requires it
    let relationship_created = if request.context != AddPersonContext::Standalone {
        if let Some(rel_draft) = request.context.into_relationship_draft(&person_id) {
            repo.create_relationship(&rel_draft)
                .context("create family relationship")?;
            true
        } else {
            false
        }
    } else {
        false
    };

    // 5. Save external ID if present in draft
    if let Some(ext) = &request.draft.external_id {
        repo.upsert_external_id(&person_id, ext)
            .context("save external ID")?;
    }

    Ok(CreatePersonResponse {
        person_id,
        relationship_created,
        warnings: report.warnings,
    })
}
