use anyhow::{Context, Result};

use crate::domain::relationship::RelationshipDraft;
use crate::domain::repositories::RelationshipRepository;

/// Creates a typed relationship between two existing people in the DB.
///
/// Rejects with error if:
/// - The direct relationship already exists (avoids silent duplicates).
///
/// For couples inserts symmetric rows (person1->person2 and person2->person1).
/// For father-child inserts the inverse row with type "parent".
///
/// # Dependency Inversion
///
/// Accepts any `RelationshipRepository` instead of a concrete connection.
pub fn create_relationship(
    repo: &impl RelationshipRepository,
    draft: &RelationshipDraft,
) -> Result<()> {
    repo.create_relationship(draft)
        .context("create typed relationship")
}
