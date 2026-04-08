//! Pure domain DTO for a person entity.
//!
//! `PersonData` is a domain-level representation that does not depend on any
//! database row type. GUI layers and business logic should prefer this type
//! over `PersonRow` to keep the domain layer decoupled from persistence.

use serde::{Deserialize, Serialize};

/// A person as seen by the domain/business layer.
///
/// All fields are optional to accommodate both stub records (fetched as
/// summaries from FamilySearch) and fully-hydrated local records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonData {
    pub id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    /// Formatted lifespan string e.g. "1820–1895".
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    /// Local path to a cached portrait image.
    pub portrait_path: Option<String>,
    /// Remote URL for the portrait (may differ from local path).
    pub portrait_url: Option<String>,
    /// True when the record is a stub (summary only, not fully fetched).
    pub is_stub: bool,
}

impl PersonData {
    /// Display name, falling back to the person ID if no name is available.
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    /// Best available birth year as a 4-digit integer, if parseable.
    pub fn birth_year(&self) -> Option<i32> {
        self.birth_date
            .as_deref()?
            .split('-')
            .next()?
            .parse::<i32>()
            .ok()
    }

    /// Best available death year as a 4-digit integer, if parseable.
    pub fn death_year(&self) -> Option<i32> {
        self.death_date
            .as_deref()?
            .split('-')
            .next()?
            .parse::<i32>()
            .ok()
    }
}

/// A relationship as seen by the domain/business layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelationshipData {
    pub relation_type: String,
    pub related_person_id: String,
    pub fs_relationship_id: Option<String>,
}
