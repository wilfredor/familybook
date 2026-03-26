//! Repository traits for the domain layer.
//!
//! These abstractions follow the **Dependency Inversion Principle** (DIP):
//! use-case logic depends on traits defined here, not on concrete storage
//! implementations. The `db` module provides the SQLite-backed implementations.

use anyhow::Result;

use super::person::{ExternalPersonId, PersonDraft};
use super::relationship::RelationshipDraft;

// ---------------------------------------------------------------------------
// CandidateRow — domain-level DTO for duplicate detection
// ---------------------------------------------------------------------------

/// Minimal row returned by the person search used during duplicate detection.
/// Lives in the domain layer so that both `use_cases::matcher` and the
/// repository implementations can reference it without circular dependencies.
#[derive(Debug, Clone)]
pub struct CandidateRow {
    pub person_id: String,
    pub full_name: Option<String>,
    pub given_name: Option<String>,
    pub surname: Option<String>,
    pub gender: Option<String>,
    pub birth_year: Option<i32>,
    pub birth_place: Option<String>,
}

// ---------------------------------------------------------------------------
// PersonRepository
// ---------------------------------------------------------------------------

/// Read/write operations on persons required by the use-case layer.
pub trait PersonRepository {
    /// Persist a full person draft and return the assigned `person_id`.
    fn create_person(&self, draft: &PersonDraft) -> Result<String>;

    /// Search for persons whose name matches the given terms.
    /// Used by the duplicate-detection pipeline.
    fn find_name_candidates(
        &self,
        given_name: Option<&str>,
        surname: Option<&str>,
        limit: u32,
    ) -> Result<Vec<CandidateRow>>;

    /// Return `true` if a person with the given ID exists in the store.
    fn person_exists(&self, person_id: &str) -> Result<bool>;
}

// ---------------------------------------------------------------------------
// RelationshipRepository
// ---------------------------------------------------------------------------

/// Relationship persistence required by the use-case layer.
pub trait RelationshipRepository {
    /// Create a typed relationship (couple, parent-child, etc.) between two persons.
    fn create_relationship(&self, draft: &RelationshipDraft) -> Result<()>;
}

// ---------------------------------------------------------------------------
// ExternalIdRepository
// ---------------------------------------------------------------------------

/// External ID mapping operations (e.g. FamilySearch, GEDCOM).
pub trait ExternalIdRepository {
    /// Create or update an external-system ID for a person.
    fn upsert_external_id(&self, person_id: &str, ext: &ExternalPersonId) -> Result<()>;
}

// ---------------------------------------------------------------------------
// SourceRepository
// ---------------------------------------------------------------------------

/// Source-attachment operations for persons.
pub trait SourceRepository {
    /// Return `true` if the source is already linked to the person.
    fn is_source_attached(&self, person_id: &str, source_key: &str) -> Result<bool>;

    /// Insert a new person-source link.
    fn insert_source_link(&self, person_id: &str, source_key: &str) -> Result<()>;
}
