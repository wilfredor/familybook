mod reads;
mod writes;

pub use reads::*;
pub use writes::*;

use serde::Serialize;

/// A person row as returned by `list_people` / `count_people` queries.
/// Field names match the Python JSON contract exactly.
#[derive(Debug, Clone, Serialize)]
pub struct PersonRow {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    pub last_fetched_at: Option<String>,
    /// 0 = fully fetched, 1 = stub only. Serialised as integer to match Python output.
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    /// Derived from `portrait_local_path`; always present (may be null).
    pub portrait_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonLookupRow {
    pub person_id: String,
    pub name: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    /// FamilySearch external ID, if linked (`source_system = 'familysearch'`).
    pub fs_id: Option<String>,
    /// Gender code from `persons.gender` ("M", "F", or other).
    pub gender: Option<String>,
    /// Birth place from `persons.birth_place`.
    pub birth_place: Option<String>,
}

/// Lightweight row used by the geographic map view.
#[derive(Debug, Clone)]
pub struct PersonMapRow {
    pub person_id: String,
    pub name: Option<String>,
    pub birth_place: Option<String>,
    pub death_place: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PersonProfileUpdate<'a> {
    pub name: Option<&'a str>,
    pub gender: Option<&'a str>,
    pub birth_date: Option<&'a str>,
    pub birth_place: Option<&'a str>,
    pub death_date: Option<&'a str>,
    pub death_place: Option<&'a str>,
}

/// Backward-compatible re-export. The canonical definition now lives in
/// `domain::repositories::CandidateRow` (Dependency Inversion Principle).
pub type CandidateRow = crate::domain::repositories::CandidateRow;
