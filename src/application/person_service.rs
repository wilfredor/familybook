//! Person service — CRUD operations for persons and relationships.
//!
//! `PersonService` wraps the `db::people` and `db::person_detail` modules
//! behind a single struct, making it easy to inject in tests and to swap
//! the underlying storage implementation.

use std::path::Path;

use anyhow::Result;

use crate::db;
use crate::db::people::{PersonLookupRow, PersonRow};
use crate::db::person_detail::PersonDetail;
use crate::domain::model::PersonData;

/// Service for person-related use cases.
///
/// Holds a reference to the database path so it can open short-lived
/// connections on demand (compatible with the current single-connection model).
/// In a future iteration this can be replaced with a connection pool.
pub struct PersonService<'a> {
    db_path: &'a Path,
}

impl<'a> PersonService<'a> {
    pub fn new(db_path: &'a Path) -> Self {
        Self { db_path }
    }

    fn conn(&self) -> Result<rusqlite::Connection> {
        db::open_connection(self.db_path)
    }

    // ── Queries ────────────────────────────────────────────────────────────────

    /// Search persons by name/id, returning up to `limit` rows starting at `offset`.
    pub fn list_people(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>> {
        let conn = self.conn()?;
        db::people::list_people(&conn, query, limit, offset)
    }

    /// Count persons matching `query`.
    pub fn count_people(&self, query: &str) -> Result<i64> {
        let conn = self.conn()?;
        db::people::count_people(&conn, query)
    }

    /// Fetch a single person row by ID.
    pub fn get_person(&self, person_id: &str) -> Result<Option<PersonRow>> {
        let conn = self.conn()?;
        db::people::get_person(&conn, person_id)
    }

    /// Fetch a single person and convert to a domain `PersonData` DTO.
    pub fn get_person_data(&self, person_id: &str) -> Result<Option<PersonData>> {
        Ok(self.get_person(person_id)?.map(PersonData::from))
    }

    /// Full detail view (names, facts, relationships, sources, notes).
    pub fn get_person_detail(&self, person_id: &str) -> Result<Option<PersonDetail>> {
        let conn = self.conn()?;
        db::person_detail::get_person_detail(&conn, person_id)
    }

    /// Lightweight lookup list (id + name) for autocomplete / dropdowns.
    pub fn list_people_lookup(&self) -> Result<Vec<PersonLookupRow>> {
        let conn = self.conn()?;
        db::people::list_people_lookup(&conn)
    }

    /// Check whether a person record exists.
    pub fn person_exists(&self, person_id: &str) -> Result<bool> {
        let conn = self.conn()?;
        Ok(db::people::get_person(&conn, person_id)?.is_some())
    }

    // ── Mutations ──────────────────────────────────────────────────────────────

    /// Delete a person and all associated data (cascade).
    pub fn delete_person(&self, person_id: &str) -> Result<usize> {
        let conn = self.conn()?;
        db::people::delete_person_cascade(&conn, person_id)
    }
}
