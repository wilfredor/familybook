//! Places geopolitical database — Fase 24.
//!
//! Stores a hierarchical place registry (country → state/province → city →
//! locality) with optional temporal validity (valid_from/valid_to years).
//! Used for autocomplete in the person edit form for birth/death places.

use anyhow::{Context, Result};
use rusqlite::{Connection, params};

// ── Row type ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct PlaceRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    /// Comma-separated alternate names / historical names.
    pub alt_names: String,
    /// "country" | "state" | "province" | "city" | "locality"
    pub place_type: String,
    pub parent_id: Option<i64>,
    pub country_code: Option<String>,
    pub valid_from: Option<i32>,
    pub valid_to: Option<i32>,
    /// Computed full path: "City, State, Country"
    pub display_path: String,
}

// ── Queries ───────────────────────────────────────────────────────────────────

/// Search places by partial name match (case-insensitive).
/// Returns up to 8 results ordered by specificity (cities before countries).
pub fn search_places(conn: &Connection, query: &str) -> Result<Vec<PlaceRow>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let pattern = format!("%{}%", query.trim());
    let mut stmt = conn.prepare(
        "SELECT id, slug, name, alt_names, place_type, parent_id, country_code, valid_from, valid_to
         FROM places
         WHERE name LIKE ?1 OR alt_names LIKE ?1
         ORDER BY
           CASE place_type
             WHEN 'city'     THEN 0
             WHEN 'locality' THEN 1
             WHEN 'state'    THEN 2
             WHEN 'province' THEN 3
             WHEN 'country'  THEN 4
             ELSE 5
           END,
           name
         LIMIT 8",
    )
    .context("prepare search_places")?;

    let rows: Vec<(
        i64,
        String,
        String,
        String,
        String,
        Option<i64>,
        Option<String>,
        Option<i32>,
        Option<i32>,
    )> = stmt
        .query_map([&pattern], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
            ))
        })
        .context("query search_places")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect search_places")?;

    let mut places = Vec::with_capacity(rows.len());
    for (id, slug, name, alt_names, place_type, parent_id, country_code, valid_from, valid_to) in
        rows
    {
        let display_path = build_display_path(conn, &name, parent_id);
        places.push(PlaceRow {
            id,
            slug,
            name,
            alt_names,
            place_type,
            parent_id,
            country_code,
            valid_from,
            valid_to,
            display_path,
        });
    }
    Ok(places)
}

/// Build a "City, State, Country" string by walking the parent chain.
fn build_display_path(conn: &Connection, name: &str, parent_id: Option<i64>) -> String {
    let mut parts = vec![name.to_string()];
    let mut current = parent_id;
    for _ in 0..5 {
        let Some(pid) = current else { break };
        let result: rusqlite::Result<(String, Option<i64>)> = conn.query_row(
            "SELECT name, parent_id FROM places WHERE id = ?1",
            [pid],
            |row| Ok((row.get(0)?, row.get(1)?)),
        );
        match result {
            Ok((pname, pp)) => {
                parts.push(pname);
                current = pp;
            }
            Err(_) => break,
        }
    }
    parts.join(", ")
}

// ── Seeding ───────────────────────────────────────────────────────────────────

/// Seed the places table with global data if it is currently empty.
/// Safe to call on every startup — only runs work when the table is empty.
pub fn seed_if_empty(conn: &Connection) -> Result<()> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM places", [], |r| r.get(0))
        .context("count places")?;
    if count > 0 {
        return Ok(());
    }
    crate::db::places_seed::seed(conn)
}

// ── Insert helpers (for user-added places) ────────────────────────────────────

pub fn insert_place(
    conn: &Connection,
    slug: &str,
    name: &str,
    alt_names: &str,
    place_type: &str,
    parent_id: Option<i64>,
    country_code: Option<&str>,
    valid_from: Option<i32>,
    valid_to: Option<i32>,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO places(slug, name, alt_names, place_type, parent_id, country_code, valid_from, valid_to)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![slug, name, alt_names, place_type, parent_id, country_code, valid_from, valid_to],
    )
    .context("insert place")?;
    Ok(conn.last_insert_rowid())
}
