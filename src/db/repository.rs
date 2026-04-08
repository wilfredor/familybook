/// SQLite implementation of repository traits.
///
/// This adapter bridges the concrete SQLite operations (in `src/db/*.rs`)
/// with the abstract repository traits (in `src/domain/repositories.rs`).
///
/// Note: SQLite connections are not thread-safe, so we store a reference
/// that's valid for the scope of use (typically within spawn_blocking tasks).
use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::db::events::HistoricalEvent;
use crate::db::people::{PersonLookupRow, PersonProfileUpdate, PersonRow};
use crate::db::person_detail::PersonDetail;
use crate::db::relationships::RelationshipRow;
use crate::domain::person::{ExternalPersonId, PersonDraft};
use crate::domain::relationship::RelationshipDraft;
use crate::domain::repositories::*;

// ============================================================================
// Sqlite Person Repository
// ============================================================================

/// SQLite-backed implementation of person repository.
///
/// Stores a reference to the connection. Safe to use within spawn_blocking
/// where the connection is guaranteed to be on a dedicated thread.
pub struct SqlitePersonRepository<'conn> {
    conn: &'conn Connection,
}

impl<'conn> SqlitePersonRepository<'conn> {
    pub fn new(conn: &'conn Connection) -> Self {
        Self { conn }
    }
}

impl<'conn> PersonQueries for SqlitePersonRepository<'conn> {
    fn list_people(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>> {
        crate::db::people::list_people(self.conn, query, limit, offset)
    }

    fn count_people(&self, query: &str) -> Result<i64> {
        crate::db::people::count_people(self.conn, query)
    }

    fn get_person(&self, person_id: &str) -> Result<Option<PersonRow>> {
        crate::db::people::get_person(self.conn, person_id)
    }

    fn get_person_detail(&self, person_id: &str) -> Result<Option<PersonDetail>> {
        crate::db::person_detail::get_person_detail(self.conn, person_id)
    }

    fn list_people_lookup(&self) -> Result<Vec<PersonLookupRow>> {
        crate::db::people::list_people_lookup(self.conn)
    }

    fn find_name_candidates(
        &self,
        given_name: Option<&str>,
        surname: Option<&str>,
        limit: u32,
    ) -> Result<Vec<CandidateRow>> {
        crate::db::people::find_name_candidates(self.conn, given_name, surname, limit)
    }

    fn person_exists(&self, person_id: &str) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM persons WHERE person_id = ?1)",
                [person_id],
                |row| row.get(0),
            )
            .context("check person existence")
    }
}

impl<'conn> PersonCommands for SqlitePersonRepository<'conn> {
    fn create_person(&self, draft: &PersonDraft) -> Result<String> {
        crate::db::people::create_person_full(self.conn, draft)
    }

    fn update_person_profile(&self, person_id: &str, update: &PersonProfileUpdate) -> Result<()> {
        crate::db::people::update_person_profile(self.conn, person_id, *update)
    }

    fn delete_person(&self, person_id: &str) -> Result<()> {
        crate::db::people::delete_person(self.conn, person_id)
    }
}

// ============================================================================
// Sqlite Relationship Repository
// ============================================================================

/// SQLite-backed implementation of relationship repository.
pub struct SqliteRelationshipRepository<'conn> {
    conn: &'conn Connection,
}

impl<'conn> SqliteRelationshipRepository<'conn> {
    pub fn new(conn: &'conn Connection) -> Self {
        Self { conn }
    }
}

impl<'conn> RelationshipQueries for SqliteRelationshipRepository<'conn> {
    fn list_relationships(&self, person_id: &str) -> Result<Vec<RelationshipRow>> {
        crate::db::relationships::list_relationships(self.conn, person_id)
    }

    fn get_relationship(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<Option<RelationshipRow>> {
        crate::db::relationships::get_relationship(self.conn, person1_id, relation_type, person2_id)
    }

    fn relationship_exists(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<bool> {
        crate::db::relationships::relationship_exists(
            self.conn,
            person1_id,
            relation_type,
            person2_id,
        )
    }
}

impl<'conn> RelationshipCommands for SqliteRelationshipRepository<'conn> {
    fn create_relationship(&self, draft: &RelationshipDraft) -> Result<()> {
        crate::db::relationships::create_relationship_typed(self.conn, draft)
    }

    fn delete_relationship(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<()> {
        crate::db::relationships::delete_relationship(
            self.conn,
            person1_id,
            relation_type,
            person2_id,
        )
    }
}

// ============================================================================
// Sqlite Event Repository
// ============================================================================

/// SQLite-backed implementation of event repository.
pub struct SqliteEventRepository<'conn> {
    conn: &'conn Connection,
}

impl<'conn> SqliteEventRepository<'conn> {
    pub fn new(conn: &'conn Connection) -> Self {
        Self { conn }
    }
}

impl<'conn> EventQueries for SqliteEventRepository<'conn> {
    fn list_historical_events(
        &self,
        start_year: Option<i64>,
        end_year: Option<i64>,
        scope: Option<&str>,
        place_query: Option<&str>,
        lang: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<HistoricalEvent>> {
        crate::db::events::list_historical_events(
            self.conn,
            start_year,
            end_year,
            scope,
            place_query,
            lang,
            offset,
            limit,
        )
    }

    fn count_historical_events(
        &self,
        start_year: Option<i64>,
        end_year: Option<i64>,
        scope: Option<&str>,
        place_query: Option<&str>,
        lang: Option<&str>,
    ) -> Result<usize> {
        crate::db::events::count_historical_events(
            self.conn,
            start_year,
            end_year,
            scope,
            place_query,
            lang,
        )
    }
}

impl<'conn> EventCommands for SqliteEventRepository<'conn> {
    fn insert_event(
        &self,
        event_key: &str,
        scope: &str,
        title: &str,
        description: Option<&str>,
        start_year: i64,
        end_year: i64,
        source_url: Option<&str>,
    ) -> Result<()> {
        crate::db::events::insert_event(
            self.conn,
            event_key,
            scope,
            title,
            description,
            start_year,
            end_year,
            source_url,
        )
    }

    fn delete_event(&self, event_key: &str) -> Result<()> {
        crate::db::events::delete_event(self.conn, event_key)
    }
}

// ============================================================================
// Direct Connection implementations (for GUI callers that pass Connection)
// ============================================================================

impl PersonQueries for Connection {
    fn list_people(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>> {
        crate::db::people::list_people(self, query, limit, offset)
    }

    fn count_people(&self, query: &str) -> Result<i64> {
        crate::db::people::count_people(self, query)
    }

    fn get_person(&self, person_id: &str) -> Result<Option<PersonRow>> {
        crate::db::people::get_person(self, person_id)
    }

    fn get_person_detail(&self, person_id: &str) -> Result<Option<PersonDetail>> {
        crate::db::person_detail::get_person_detail(self, person_id)
    }

    fn list_people_lookup(&self) -> Result<Vec<PersonLookupRow>> {
        crate::db::people::list_people_lookup(self)
    }

    fn find_name_candidates(
        &self,
        given_name: Option<&str>,
        surname: Option<&str>,
        limit: u32,
    ) -> Result<Vec<CandidateRow>> {
        crate::db::people::find_name_candidates(self, given_name, surname, limit)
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

impl PersonCommands for Connection {
    fn create_person(&self, draft: &PersonDraft) -> Result<String> {
        crate::db::people::create_person_full(self, draft)
    }

    fn update_person_profile(&self, person_id: &str, update: &PersonProfileUpdate) -> Result<()> {
        crate::db::people::update_person_profile(self, person_id, *update)
    }

    fn delete_person(&self, person_id: &str) -> Result<()> {
        crate::db::people::delete_person(self, person_id)
    }
}

impl RelationshipQueries for Connection {
    fn list_relationships(&self, person_id: &str) -> Result<Vec<RelationshipRow>> {
        crate::db::relationships::list_relationships(self, person_id)
    }

    fn get_relationship(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<Option<RelationshipRow>> {
        crate::db::relationships::get_relationship(self, person1_id, relation_type, person2_id)
    }

    fn relationship_exists(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<bool> {
        crate::db::relationships::relationship_exists(self, person1_id, relation_type, person2_id)
    }
}

impl RelationshipCommands for Connection {
    fn create_relationship(&self, draft: &RelationshipDraft) -> Result<()> {
        crate::db::relationships::create_relationship_typed(self, draft)
    }

    fn delete_relationship(
        &self,
        person1_id: &str,
        relation_type: &str,
        person2_id: &str,
    ) -> Result<()> {
        crate::db::relationships::delete_relationship(self, person1_id, relation_type, person2_id)
    }
}

impl ExternalIdRepository for Connection {
    fn upsert_external_id(&self, person_id: &str, ext: &ExternalPersonId) -> Result<()> {
        crate::db::external_ids::upsert_external_id(self, person_id, ext)
    }
}

impl SourceRepository for Connection {
    fn is_source_attached(&self, person_id: &str, source_key: &str) -> Result<bool> {
        crate::db::sources::is_source_attached(self, person_id, source_key)
    }

    fn insert_source_link(&self, person_id: &str, source_key: &str) -> Result<()> {
        crate::db::sources::insert_source_link(self, person_id, source_key)
    }
}

// ============================================================================
// Sqlite ExternalId Repository
// ============================================================================

/// SQLite-backed implementation of external ID repository.
pub struct SqliteExternalIdRepository<'conn> {
    conn: &'conn Connection,
}

impl<'conn> SqliteExternalIdRepository<'conn> {
    pub fn new(conn: &'conn Connection) -> Self {
        Self { conn }
    }
}

impl<'conn> ExternalIdRepository for SqliteExternalIdRepository<'conn> {
    fn upsert_external_id(&self, person_id: &str, ext: &ExternalPersonId) -> Result<()> {
        crate::db::external_ids::upsert_external_id(self.conn, person_id, ext)
    }
}

// ============================================================================
// Sqlite Source Repository
// ============================================================================

/// SQLite-backed implementation of source repository.
pub struct SqliteSourceRepository<'conn> {
    conn: &'conn Connection,
}

impl<'conn> SqliteSourceRepository<'conn> {
    pub fn new(conn: &'conn Connection) -> Self {
        Self { conn }
    }
}

impl<'conn> SourceRepository for SqliteSourceRepository<'conn> {
    fn is_source_attached(&self, person_id: &str, source_key: &str) -> Result<bool> {
        crate::db::sources::is_source_attached(self.conn, person_id, source_key)
    }

    fn insert_source_link(&self, person_id: &str, source_key: &str) -> Result<()> {
        crate::db::sources::insert_source_link(self.conn, person_id, source_key)
    }
}
