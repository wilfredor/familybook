use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::Value;

// ---------------------------------------------------------------------------
// Media items
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct MediaItemRow {
    pub media_key: String,
    pub person_id: String,
    pub media_role: Option<String>,
    pub title: Option<String>,
    pub remote_url: Option<String>,
    pub local_path: Option<String>,
    pub mime_type: Option<String>,
    pub bytes_size: Option<i64>,
    pub status: Option<String>,
    pub memory_key: Option<String>,
    pub source_key: Option<String>,
    pub updated_at: String,
}

pub fn list_person_media(conn: &Connection, person_id: &str) -> Result<Vec<MediaItemRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT media_key, person_id, media_role, title, remote_url, local_path,
                   mime_type, bytes_size, status, memory_key, source_key, updated_at
            FROM media_items
            WHERE person_id = ?1
              AND (media_role IS NULL OR media_role != 'portrait')
            ORDER BY updated_at DESC
            ",
        )
        .context("prepare list_person_media")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(MediaItemRow {
                media_key: row.get(0)?,
                person_id: row.get(1)?,
                media_role: row.get(2)?,
                title: row.get(3)?,
                remote_url: row.get(4)?,
                local_path: row.get(5)?,
                mime_type: row.get(6)?,
                bytes_size: row.get(7)?,
                status: row.get(8)?,
                memory_key: row.get(9)?,
                source_key: row.get(10)?,
                updated_at: row.get(11)?,
            })
        })
        .context("query list_person_media")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_person_media")
}

// ---------------------------------------------------------------------------
// Sources (source_url derived from raw_json, not a column)
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct PersonSourceRow {
    pub source_key: String,
    pub title: Option<String>,
    pub citation: Option<String>,
    pub source_url: Option<String>,
    pub updated_at: String,
}

pub fn list_person_sources(conn: &Connection, person_id: &str) -> Result<Vec<PersonSourceRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT source_key, title, citation, raw_json, updated_at
            FROM person_sources WHERE person_id = ?1
            ORDER BY title, source_key
            LIMIT 200
            ",
        )
        .context("prepare list_person_sources")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .context("query list_person_sources")?;

    let mut out = Vec::new();
    for row in rows {
        let (source_key, title, citation, raw_json, updated_at) =
            row.context("decode list_person_sources row")?;

        let source_url = extract_source_url(raw_json.as_deref());
        out.push(PersonSourceRow {
            source_key,
            title,
            citation,
            source_url,
            updated_at,
        });
    }
    Ok(out)
}

/// Mirrors Python logic:
/// links = raw.get("links") or {}
/// `source_url` = links.get("description", {}).get("href") or raw.get("about") or None
fn extract_source_url(raw_json: Option<&str>) -> Option<String> {
    let raw: Value = serde_json::from_str(raw_json.unwrap_or("{}")).ok()?;
    if let Some(links) = raw.get("links").and_then(|v| v.as_object())
        && let Some(href) = links
            .get("description")
            .and_then(|d| d.get("href"))
            .and_then(|h| h.as_str())
    {
        let trimmed = href.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    raw.get("about")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct PersonNoteRow {
    pub note_key: String,
    pub subject: Option<String>,
    pub text_value: Option<String>,
    pub updated_at: String,
}

pub fn list_person_notes(conn: &Connection, person_id: &str) -> Result<Vec<PersonNoteRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT note_key, subject, text_value, updated_at
            FROM person_notes WHERE person_id = ?1
            ORDER BY updated_at DESC LIMIT 200
            ",
        )
        .context("prepare list_person_notes")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(PersonNoteRow {
                note_key: row.get(0)?,
                subject: row.get(1)?,
                text_value: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })
        .context("query list_person_notes")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_person_notes")
}

// ---------------------------------------------------------------------------
// Memories
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct PersonMemoryRow {
    pub memory_key: String,
    pub memory_type: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub text_value: Option<String>,
    pub local_path: Option<String>,
    pub source_url: Option<String>,
    pub updated_at: String,
}

pub fn list_person_memories(conn: &Connection, person_id: &str) -> Result<Vec<PersonMemoryRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT pm.memory_key,
                   pm.memory_type,
                   pm.title,
                   pm.description,
                   pm.text_value,
                   pm.raw_json,
                   pm.updated_at,
                   (
                       SELECT mi.local_path
                       FROM media_items mi
                       WHERE mi.person_id = pm.person_id
                         AND mi.memory_key = pm.memory_key
                         AND mi.local_path IS NOT NULL
                       ORDER BY mi.updated_at DESC
                       LIMIT 1
                   ) AS local_path,
                   (
                       SELECT mi.remote_url
                       FROM media_items mi
                       WHERE mi.person_id = pm.person_id
                         AND mi.memory_key = pm.memory_key
                         AND mi.remote_url IS NOT NULL
                       ORDER BY mi.updated_at DESC
                       LIMIT 1
                   ) AS media_url
            FROM person_memories pm
            WHERE pm.person_id = ?1
            ORDER BY pm.updated_at DESC
            LIMIT 200
            ",
        )
        .context("prepare list_person_memories")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })
        .context("query list_person_memories")?;

    let mut out = Vec::new();
    for row in rows {
        let (
            memory_key,
            memory_type,
            title,
            description,
            text_value,
            raw_json,
            updated_at,
            local_path,
            media_url,
        ) = row.context("decode list_person_memories row")?;

        let source_url = extract_memory_source_url(raw_json.as_deref()).or_else(|| {
            media_url
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
        });

        out.push(PersonMemoryRow {
            memory_key,
            memory_type,
            title,
            description,
            text_value,
            local_path,
            source_url,
            updated_at,
        });
    }
    Ok(out)
}

fn extract_memory_source_url(raw_json: Option<&str>) -> Option<String> {
    let raw: Value = serde_json::from_str(raw_json.unwrap_or("{}")).ok()?;

    if let Some(links) = raw.get("links").and_then(Value::as_object) {
        for key in [
            "description",
            "about",
            "memory",
            "artifact",
            "image",
            "file",
            "download",
            "original",
        ] {
            if let Some(href) = links
                .get(key)
                .and_then(|item| item.get("href"))
                .and_then(Value::as_str)
            {
                let trimmed = href.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }

        for item in links.values() {
            if let Some(href) = item.get("href").and_then(Value::as_str) {
                let trimmed = href.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }

    raw.get("about")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
}
