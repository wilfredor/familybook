/// Repository abstraction layer.
///
/// Traits define the contract for CRUD operations on domain entities.
/// This decouples business logic from persistence implementation (SQLite, in-memory, etc).
///
/// Usage:
/// - Tests can inject `MockPersonRepository` without DB
/// - Future implementations can swap SQLite for PostgreSQL, MongoDB, etc.
/// - Use Cases depend on traits, not concrete types
use anyhow::Result;

use super::person::{ExternalPersonId, PersonDraft};
use super::relationship::RelationshipDraft;
use crate::db::events::HistoricalEvent;
use crate::db::people::PersonRow;
use crate::db::relationships::RelationshipRow;

// ============================================================================
// CandidateRow — domain-level DTO for duplicate detection
// ============================================================================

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

// ============================================================================
// Person Repository
// ============================================================================

/// Trait for querying persons (read-only operations).
///
/// Separated from PersonCommands to enforce Interface Segregation Principle (ISP):
/// clients that only need to read shouldn't depend on write methods.
pub trait PersonQueries {
    /// List persons with optional full-text search and pagination.
    fn list_people(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>>;

    /// Count persons matching optional search query.
    fn count_people(&self, query: &str) -> Result<i64>;

    /// Get a single person by ID.
    fn get_person(&self, person_id: &str) -> Result<Option<PersonRow>>;

    /// Get full person details (from person_detail view with JOINs).
    fn get_person_detail(
        &self,
        person_id: &str,
    ) -> Result<Option<crate::db::person_detail::PersonDetail>>;

    /// List all persons for lookup (minimal columns).
    fn list_people_lookup(&self) -> Result<Vec<crate::db::people::PersonLookupRow>>;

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

/// Trait for mutating persons (write-only operations).
pub trait PersonCommands {
    /// Create a new person from a draft and return the assigned person_id.
    fn create_person(&self, draft: &PersonDraft) -> Result<String>;

    /// Update person profile (name, gender, birth/death dates, places).
    fn update_person_profile(
        &self,
        person_id: &str,
        update: &crate::db::people::PersonProfileUpdate,
    ) -> Result<()>;

    /// Delete a person by ID.
    fn delete_person(&self, person_id: &str) -> Result<()>;
}

/// Combined read+write repository for persons.
pub trait PersonRepository: PersonQueries + PersonCommands {}

impl<T: PersonQueries + PersonCommands + ?Sized> PersonRepository for T {}

// ============================================================================
// Relationship Repository
// ============================================================================

/// Trait for querying relationships.
pub trait RelationshipQueries {
    /// List relationships for a person.
    fn list_relationships(&self, person_id: &str) -> Result<Vec<RelationshipRow>>;

    /// Get a specific relationship.
    fn get_relationship(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<Option<RelationshipRow>>;

    /// Check if a relationship exists.
    fn relationship_exists(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<bool>;
}

/// Trait for mutating relationships.
pub trait RelationshipCommands {
    /// Create a typed relationship.
    fn create_relationship(&self, draft: &RelationshipDraft) -> Result<()>;

    /// Delete a relationship.
    fn delete_relationship(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<()>;
}

/// Combined repository for relationships.
pub trait RelationshipRepository: RelationshipQueries + RelationshipCommands {}

impl<T: RelationshipQueries + RelationshipCommands + ?Sized> RelationshipRepository for T {}

// ============================================================================
// Event Repository
// ============================================================================

/// Trait for querying historical events.
pub trait EventQueries {
    /// List historical events with optional filters and pagination.
    fn list_historical_events(
        &self,
        start_year: Option<i64>,
        end_year: Option<i64>,
        scope: Option<&str>,
        place_query: Option<&str>,
        lang: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<HistoricalEvent>>;

    /// Count historical events matching optional filters.
    fn count_historical_events(
        &self,
        start_year: Option<i64>,
        end_year: Option<i64>,
        scope: Option<&str>,
        place_query: Option<&str>,
        lang: Option<&str>,
    ) -> Result<usize>;
}

/// Trait for mutating events.
pub trait EventCommands {
    /// Insert a historical event.
    fn insert_event(
        &self,
        event_key: &str,
        scope: &str,
        title: &str,
        description: Option<&str>,
        start_year: i64,
        end_year: i64,
        source_url: Option<&str>,
    ) -> Result<()>;

    /// Delete an event by key.
    fn delete_event(&self, event_key: &str) -> Result<()>;
}

/// Combined repository for events.
pub trait EventRepository: EventQueries + EventCommands {}

impl<T: EventQueries + EventCommands + ?Sized> EventRepository for T {}

// ============================================================================
// ExternalId Repository
// ============================================================================

/// External ID mapping operations (e.g. FamilySearch, GEDCOM).
pub trait ExternalIdRepository {
    /// Create or update an external-system ID for a person.
    fn upsert_external_id(&self, person_id: &str, ext: &ExternalPersonId) -> Result<()>;
}

// ============================================================================
// Source Repository
// ============================================================================

/// Source-attachment operations for persons.
pub trait SourceRepository {
    /// Return `true` if the source is already linked to the person.
    fn is_source_attached(&self, person_id: &str, source_key: &str) -> Result<bool>;

    /// Insert a new person-source link.
    fn insert_source_link(&self, person_id: &str, source_key: &str) -> Result<()>;
}

// ============================================================================
// Mock implementations for testing
// ============================================================================

#[cfg(test)]
pub mod mocks {
    use super::*;
    use std::sync::Mutex;

    /// In-memory mock repository for testing.
    pub struct MockPersonRepository {
        people: Mutex<Vec<PersonRow>>,
    }

    impl MockPersonRepository {
        pub fn new() -> Self {
            Self {
                people: Mutex::new(Vec::new()),
            }
        }

        pub fn with_people(people: Vec<PersonRow>) -> Self {
            Self {
                people: Mutex::new(people),
            }
        }
    }

    impl Default for MockPersonRepository {
        fn default() -> Self {
            Self::new()
        }
    }

    impl PersonQueries for MockPersonRepository {
        fn list_people(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>> {
            let people = self.people.lock().unwrap();
            let filtered: Vec<_> = people
                .iter()
                .filter(|p| {
                    if query.is_empty() {
                        true
                    } else {
                        p.name
                            .as_ref()
                            .map(|n| n.to_lowercase().contains(&query.to_lowercase()))
                            .unwrap_or(false)
                    }
                })
                .cloned()
                .skip(offset as usize)
                .take(limit as usize)
                .collect();
            Ok(filtered)
        }

        fn count_people(&self, query: &str) -> Result<i64> {
            let people = self.people.lock().unwrap();
            let count = if query.is_empty() {
                people.len()
            } else {
                people
                    .iter()
                    .filter(|p| {
                        p.name
                            .as_ref()
                            .map(|n| n.to_lowercase().contains(&query.to_lowercase()))
                            .unwrap_or(false)
                    })
                    .count()
            };
            Ok(count as i64)
        }

        fn get_person(&self, person_id: &str) -> Result<Option<PersonRow>> {
            let people = self.people.lock().unwrap();
            Ok(people.iter().find(|p| p.person_id == person_id).cloned())
        }

        fn get_person_detail(
            &self,
            _person_id: &str,
        ) -> Result<Option<crate::db::person_detail::PersonDetail>> {
            Ok(None)
        }

        fn list_people_lookup(&self) -> Result<Vec<crate::db::people::PersonLookupRow>> {
            Ok(Vec::new())
        }

        fn find_name_candidates(
            &self,
            given_name: Option<&str>,
            surname: Option<&str>,
            _limit: u32,
        ) -> Result<Vec<CandidateRow>> {
            let people = self.people.lock().unwrap();
            let results = people
                .iter()
                .filter(|p| {
                    let name = p.name.as_deref().unwrap_or("").to_lowercase();
                    if let Some(g) = given_name {
                        if name.contains(&g.to_lowercase()) {
                            return true;
                        }
                    }
                    if let Some(s) = surname {
                        if name.contains(&s.to_lowercase()) {
                            return true;
                        }
                    }
                    false
                })
                .map(|p| CandidateRow {
                    person_id: p.person_id.clone(),
                    full_name: p.name.clone(),
                    given_name: None,
                    surname: None,
                    gender: p.gender.clone(),
                    birth_year: None,
                    birth_place: None,
                })
                .collect();
            Ok(results)
        }

        fn person_exists(&self, person_id: &str) -> Result<bool> {
            let people = self.people.lock().unwrap();
            Ok(people.iter().any(|p| p.person_id == person_id))
        }
    }

    impl PersonCommands for MockPersonRepository {
        fn create_person(&self, _draft: &PersonDraft) -> Result<String> {
            Ok("mock_id".to_string())
        }

        fn update_person_profile(
            &self,
            _person_id: &str,
            _update: &crate::db::people::PersonProfileUpdate,
        ) -> Result<()> {
            Ok(())
        }

        fn delete_person(&self, _person_id: &str) -> Result<()> {
            Ok(())
        }
    }
}
