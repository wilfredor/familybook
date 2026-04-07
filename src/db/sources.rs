//! Database operations for person-source links.
//!
//! Extracted from `use_cases::attach_source` to honour the **Single
//! Responsibility Principle**: SQL stays in the `db` layer, business rules
//! stay in `use_cases`.

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::events::utc_now;

/// Return `true` if the person already has the given source linked.
pub fn is_source_attached(conn: &Connection, person_id: &str, source_key: &str) -> Result<bool> {
    conn.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM person_sources
            WHERE person_id = ?1 AND source_key = ?2
         )",
        [person_id, source_key],
        |row| row.get(0),
    )
    .context("check existing person_source link")
}

/// Insert a bare person-source link (title/citation left NULL).
pub fn insert_source_link(conn: &Connection, person_id: &str, source_key: &str) -> Result<()> {
    let now = utc_now();
    conn.execute(
        "INSERT INTO person_sources (person_id, source_key, title, citation, raw_json, updated_at)
         VALUES (?1, ?2, NULL, NULL, '{}', ?3)",
        params![person_id, source_key, now],
    )
    .context("insert person_source link")?;
    Ok(())
}

// ── Fase 17 — Rich source CRUD + library ─────────────────────────────────────

/// Form data collected from the source editor.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SourceFormData {
    pub title: String,
    pub source_type: String,
    pub author: String,
    pub publisher: String,
    pub year_published: Option<i64>,
    pub url: String,
    pub page_reference: String,
    pub repository: String,
    pub date_accessed: String,
    pub confidence: String,
    pub notes: String,
    pub citation: String,
}

/// Full source row returned by `list_sources`.
#[derive(Debug, Clone, Serialize)]
pub struct RichPersonSourceRow {
    pub source_key: String,
    pub title: String,
    pub citation: Option<String>,
    pub url: Option<String>,
    pub source_type: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub year_published: Option<i64>,
    pub page_reference: Option<String>,
    pub repository: Option<String>,
    pub date_accessed: Option<String>,
    pub confidence: String,
    pub notes: Option<String>,
    pub updated_at: String,
    pub linked_fact_count: usize,
}

/// Row in the global source library.
#[derive(Debug, Clone, Serialize)]
pub struct SourceLibraryRow {
    pub id: i64,
    pub library_key: String,
    pub title: String,
    pub source_type: Option<String>,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub year_published: Option<i64>,
    pub url: Option<String>,
    pub repository: Option<String>,
}

/// A link between a source and a person-fact.
#[derive(Debug, Clone, Serialize)]
pub struct SourceFactLink {
    pub id: i64,
    pub source_key: String,
    pub fact_type: Option<String>,
    pub fact_id: Option<String>,
}

// ── Person source CRUD ────────────────────────────────────────────────────────

/// Upsert a rich person source record.
pub fn upsert_source(
    conn: &Connection,
    person_id: &str,
    source_key: &str,
    form: &SourceFormData,
) -> Result<()> {
    let now = utc_now();
    conn.execute(
        "INSERT INTO person_sources
            (person_id, source_key, title, citation, raw_json, updated_at,
             url, source_type, author, publisher, year_published,
             page_reference, repository, date_accessed, confidence, notes)
         VALUES (?1,?2,?3,?4,'{}',?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
         ON CONFLICT(person_id, source_key) DO UPDATE SET
             title          = excluded.title,
             citation       = excluded.citation,
             updated_at     = excluded.updated_at,
             url            = excluded.url,
             source_type    = excluded.source_type,
             author         = excluded.author,
             publisher      = excluded.publisher,
             year_published = excluded.year_published,
             page_reference = excluded.page_reference,
             repository     = excluded.repository,
             date_accessed  = excluded.date_accessed,
             confidence     = excluded.confidence,
             notes          = excluded.notes",
        params![
            person_id,
            source_key,
            &form.title,
            if form.citation.is_empty() {
                None
            } else {
                Some(&form.citation)
            },
            now,
            if form.url.is_empty() {
                None
            } else {
                Some(&form.url)
            },
            if form.source_type.is_empty() {
                "unknown"
            } else {
                &form.source_type
            },
            if form.author.is_empty() {
                None
            } else {
                Some(&form.author)
            },
            if form.publisher.is_empty() {
                None
            } else {
                Some(&form.publisher)
            },
            form.year_published,
            if form.page_reference.is_empty() {
                None
            } else {
                Some(&form.page_reference)
            },
            if form.repository.is_empty() {
                None
            } else {
                Some(&form.repository)
            },
            if form.date_accessed.is_empty() {
                None
            } else {
                Some(&form.date_accessed)
            },
            if form.confidence.is_empty() {
                "medium"
            } else {
                &form.confidence
            },
            if form.notes.is_empty() {
                None
            } else {
                Some(&form.notes)
            },
        ],
    )
    .context("upsert_source")?;
    Ok(())
}

/// Delete a source and its fact links.
pub fn delete_source(conn: &Connection, person_id: &str, source_key: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM source_fact_links WHERE person_id=?1 AND source_key=?2",
        params![person_id, source_key],
    )
    .context("delete source fact links")?;
    conn.execute(
        "DELETE FROM person_sources WHERE person_id=?1 AND source_key=?2",
        params![person_id, source_key],
    )
    .context("delete_source")?;
    Ok(())
}

/// List all sources for a person with linked-fact count.
pub fn list_sources(conn: &Connection, person_id: &str) -> Result<Vec<RichPersonSourceRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT ps.source_key,
                    COALESCE(ps.title,'') AS title,
                    ps.citation, ps.url,
                    COALESCE(ps.source_type,'unknown') AS source_type,
                    ps.author, ps.publisher, ps.year_published,
                    ps.page_reference, ps.repository, ps.date_accessed,
                    COALESCE(ps.confidence,'medium') AS confidence,
                    ps.notes, ps.updated_at,
                    COUNT(sfl.id) AS linked_count
             FROM person_sources ps
             LEFT JOIN source_fact_links sfl
                ON sfl.person_id = ps.person_id AND sfl.source_key = ps.source_key
             WHERE ps.person_id = ?1
             GROUP BY ps.source_key
             ORDER BY ps.title, ps.source_key",
        )
        .context("prepare list_sources")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(RichPersonSourceRow {
                source_key: row.get(0)?,
                title: row.get(1)?,
                citation: row.get(2)?,
                url: row.get(3)?,
                source_type: row.get(4)?,
                author: row.get(5)?,
                publisher: row.get(6)?,
                year_published: row.get(7)?,
                page_reference: row.get(8)?,
                repository: row.get(9)?,
                date_accessed: row.get(10)?,
                confidence: row.get(11)?,
                notes: row.get(12)?,
                updated_at: row.get(13)?,
                linked_fact_count: row.get::<_, i64>(14)? as usize,
            })
        })
        .context("query list_sources")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_sources")
}

// ── Fact links ────────────────────────────────────────────────────────────────

/// Link source to a person-fact (idempotent).
pub fn link_source_to_fact(
    conn: &Connection,
    person_id: &str,
    source_key: &str,
    fact_type: &str,
    fact_id: Option<&str>,
) -> Result<()> {
    let now = utc_now();
    conn.execute(
        "INSERT OR IGNORE INTO source_fact_links (person_id, source_key, fact_type, fact_id, created_at)
         VALUES (?1,?2,?3,?4,?5)",
        params![person_id, source_key, fact_type, fact_id, now],
    )
    .context("link_source_to_fact")?;
    Ok(())
}

/// Remove a fact link.
pub fn unlink_source_from_fact(
    conn: &Connection,
    person_id: &str,
    source_key: &str,
    fact_type: &str,
) -> Result<()> {
    conn.execute(
        "DELETE FROM source_fact_links WHERE person_id=?1 AND source_key=?2 AND fact_type=?3",
        params![person_id, source_key, fact_type],
    )
    .context("unlink_source_from_fact")?;
    Ok(())
}

/// Get fact links for a given source of a person.
pub fn get_fact_links(
    conn: &Connection,
    person_id: &str,
    source_key: &str,
) -> Result<Vec<SourceFactLink>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, source_key, fact_type, fact_id
             FROM source_fact_links WHERE person_id=?1 AND source_key=?2",
        )
        .context("prepare get_fact_links")?;

    let rows = stmt
        .query_map(params![person_id, source_key], |row| {
            Ok(SourceFactLink {
                id: row.get(0)?,
                source_key: row.get(1)?,
                fact_type: row.get(2)?,
                fact_id: row.get(3)?,
            })
        })
        .context("query get_fact_links")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_fact_links")
}

// ── Source library ────────────────────────────────────────────────────────────

/// Search source library by title or author.
pub fn search_source_library(conn: &Connection, query: &str) -> Result<Vec<SourceLibraryRow>> {
    let pattern = format!("%{query}%");
    let mut stmt = conn
        .prepare(
            "SELECT id, library_key, title, source_type, author, publisher, year_published, url, repository
             FROM source_library
             WHERE title LIKE ?1 OR COALESCE(author,'') LIKE ?1
             ORDER BY title LIMIT 50",
        )
        .context("prepare search_source_library")?;

    let rows = stmt
        .query_map(params![pattern], |row| {
            Ok(SourceLibraryRow {
                id: row.get(0)?,
                library_key: row.get(1)?,
                title: row.get(2)?,
                source_type: row.get(3)?,
                author: row.get(4)?,
                publisher: row.get(5)?,
                year_published: row.get(6)?,
                url: row.get(7)?,
                repository: row.get(8)?,
            })
        })
        .context("query search_source_library")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect search_source_library")
}

/// Save or update an entry in the global source library.
pub fn save_to_library(conn: &Connection, library_key: &str, form: &SourceFormData) -> Result<()> {
    let now = utc_now();
    conn.execute(
        "INSERT INTO source_library
            (library_key, title, source_type, author, publisher, year_published, url, repository, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)
         ON CONFLICT(library_key) DO UPDATE SET
             title=excluded.title, source_type=excluded.source_type,
             author=excluded.author, publisher=excluded.publisher,
             year_published=excluded.year_published, url=excluded.url,
             repository=excluded.repository, updated_at=excluded.updated_at",
        params![
            library_key,
            &form.title,
            if form.source_type.is_empty() { None } else { Some(&form.source_type) },
            if form.author.is_empty() { None } else { Some(&form.author) },
            if form.publisher.is_empty() { None } else { Some(&form.publisher) },
            form.year_published,
            if form.url.is_empty() { None } else { Some(&form.url) },
            if form.repository.is_empty() { None } else { Some(&form.repository) },
            now,
        ],
    )
    .context("save_to_library")?;
    Ok(())
}

/// Load a library entry by key to prefill the source form.
pub fn load_library_entry(conn: &Connection, library_key: &str) -> Result<Option<SourceFormData>> {
    conn.query_row(
        "SELECT title, COALESCE(source_type,'unknown'), COALESCE(author,''),
                COALESCE(publisher,''), year_published, COALESCE(url,''), COALESCE(repository,'')
         FROM source_library WHERE library_key=?1",
        params![library_key],
        |row| {
            Ok(SourceFormData {
                title: row.get(0)?,
                source_type: row.get(1)?,
                author: row.get(2)?,
                publisher: row.get(3)?,
                year_published: row.get(4)?,
                url: row.get(5)?,
                repository: row.get(6)?,
                ..Default::default()
            })
        },
    )
    .optional()
    .context("load_library_entry")
}
