use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::db::external_payloads;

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
    // Use a window function to pick one row per unique remote_url (preferring
    // downloaded items), then fall back to media_key uniqueness for items
    // without a remote_url.  This eliminates DB-level duplicates that arise
    // when the same asset is referenced from both a memory and a source.
    let mut stmt = conn
        .prepare(
            "
            SELECT media_key, person_id, media_role, title, remote_url, local_path,
                   mime_type, bytes_size, status, memory_key, source_key, updated_at
            FROM (
                SELECT *,
                       ROW_NUMBER() OVER (
                           PARTITION BY COALESCE(NULLIF(TRIM(remote_url), ''), media_key)
                           ORDER BY
                               CASE WHEN local_path IS NOT NULL AND local_path != '' THEN 0 ELSE 1 END,
                               updated_at DESC
                       ) AS rn
                FROM media_items
                WHERE person_id = ?1
                  AND (media_role IS NULL OR media_role != 'portrait')
                  AND media_role != 'source_attachment'
            )
            WHERE rn = 1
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

        let source_url = external_payloads::extract_source_url(raw_json.as_deref());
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

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct PersonNoteRow {
    pub note_key: String,
    pub subject: Option<String>,
    pub text_value: Option<String>,
    pub updated_at: String,
    pub note_type: String,
}

pub fn list_person_notes(conn: &Connection, person_id: &str) -> Result<Vec<PersonNoteRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT note_key, subject, text_value, updated_at,
                    COALESCE(note_type, 'general') AS note_type
             FROM person_notes WHERE person_id = ?1
             ORDER BY sort_order ASC, updated_at DESC LIMIT 200",
        )
        .context("prepare list_person_notes")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(PersonNoteRow {
                note_key: row.get(0)?,
                subject: row.get(1)?,
                text_value: row.get(2)?,
                updated_at: row.get(3)?,
                note_type: row
                    .get::<_, Option<String>>(4)?
                    .unwrap_or_else(|| "general".to_string()),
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

        let source_url =
            external_payloads::extract_memory_source_url(raw_json.as_deref()).or_else(|| {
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

// ---------------------------------------------------------------------------
// Local media import
// ---------------------------------------------------------------------------

/// Insert a locally imported media file for a person.
/// `media_role` is typically "image", "document", "audio", or "video".
/// Returns the generated `media_key`.
pub fn insert_local_media_item(
    conn: &Connection,
    person_id: &str,
    local_path: &str,
    title: Option<&str>,
    mime_type: Option<&str>,
    media_role: &str,
) -> Result<String> {
    let now = crate::db::events::utc_now();
    let media_key = format!(
        "local-media-{}-{}",
        person_id,
        now.replace([':', '-', 'T', 'Z', '.'], "")
    );
    conn.execute(
        "INSERT OR REPLACE INTO media_items
            (media_key, person_id, media_role, title, local_path, mime_type, status, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'local', ?7)",
        params![
            media_key, person_id, media_role, title, local_path, mime_type, now
        ],
    )
    .context("insert local media item")?;
    Ok(media_key)
}

/// Remove a locally added media item.
pub fn delete_local_media_item(conn: &Connection, media_key: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM media_items WHERE media_key = ?1 AND status = 'local'",
        params![media_key],
    )
    .context("delete local media item")?;
    Ok(())
}
