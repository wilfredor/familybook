//! Trait implementations that bridge the domain repository abstractions with
//! the concrete SQLite-backed `db` module.
//!
//! This file is the integration seam mandated by the **Dependency Inversion
//! Principle**: use-case code depends on `domain::repository::*` traits;
//! this module satisfies those contracts via `rusqlite::Connection`.

use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::domain::person::{ExternalPersonId, PersonDraft};
use crate::domain::relationship::RelationshipDraft;
use crate::domain::repository::{
    CandidateRow, ExternalIdRepository, PersonRepository, RelationshipRepository, SourceRepository,
};

use super::{external_ids, people, relationships, sources};

// ---------------------------------------------------------------------------
// PersonRepository
// ---------------------------------------------------------------------------

impl PersonRepository for Connection {
    fn create_person(&self, draft: &PersonDraft) -> Result<String> {
        people::create_person_full(self, draft)
    }

    fn find_name_candidates(
        &self,
        given_name: Option<&str>,
        surname: Option<&str>,
        limit: u32,
    ) -> Result<Vec<CandidateRow>> {
        let rows = people::find_name_candidates(self, given_name, surname, limit)?;
        Ok(rows
            .into_iter()
            .map(|r| CandidateRow {
                person_id: r.person_id,
                full_name: r.full_name,
                given_name: r.given_name,
                surname: r.surname,
                gender: r.gender,
                birth_year: r.birth_year,
                birth_place: r.birth_place,
            })
            .collect())
    }

    fn person_exists(&self, person_id: &str) -> Result<bool> {
        self.query_row(
            "SELECT EXISTS(SELECT 1 FROM persons WHERE person_id = ?1)",
            [person_id],
            |row| row.get(0),
        )
        .context("check person existence")
    }
}

// ---------------------------------------------------------------------------
// RelationshipRepository
// ---------------------------------------------------------------------------

impl RelationshipRepository for Connection {
    fn create_relationship(&self, draft: &RelationshipDraft) -> Result<()> {
        relationships::create_relationship_typed(self, draft)
    }
}

// ---------------------------------------------------------------------------
// ExternalIdRepository
// ---------------------------------------------------------------------------

impl ExternalIdRepository for Connection {
    fn upsert_external_id(&self, person_id: &str, ext: &ExternalPersonId) -> Result<()> {
        external_ids::upsert_external_id(self, person_id, ext)
    }
}

// ---------------------------------------------------------------------------
// SourceRepository
// ---------------------------------------------------------------------------

impl SourceRepository for Connection {
    fn is_source_attached(&self, person_id: &str, source_key: &str) -> Result<bool> {
        sources::is_source_attached(self, person_id, source_key)
    }

    fn insert_source_link(&self, person_id: &str, source_key: &str) -> Result<()> {
        sources::insert_source_link(self, person_id, source_key)
    }
}
