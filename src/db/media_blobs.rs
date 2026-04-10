use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct MediaBlobRow {
    pub id: i64,
    pub person_id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub created_at: String,
    /// Optional link to a `person_facts_v2.id` row.
    pub fact_id: Option<i64>,
    /// User-provided title (e.g. "Wedding photo").
    pub title: Option<String>,
    /// User-provided description / caption.
    pub description: Option<String>,
    /// Date the photo/document was created/captured (free-form text).
    pub capture_date: Option<String>,
}

impl MediaBlobRow {
    pub fn is_image(&self) -> bool {
        self.mime_type.starts_with("image/")
    }
    pub fn is_audio(&self) -> bool {
        self.mime_type.starts_with("audio/")
    }
    pub fn is_video(&self) -> bool {
        self.mime_type.starts_with("video/")
    }
    pub fn is_pdf(&self) -> bool {
        self.mime_type == "application/pdf"
    }
    /// Short extension hint for display (e.g. "JPG", "MP3", "PDF").
    pub fn ext_hint(&self) -> String {
        std::path::Path::new(&self.filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// CRUD
// ---------------------------------------------------------------------------

pub fn insert_media_blob(
    conn: &Connection,
    person_id: &str,
    filename: &str,
    mime_type: &str,
    data: &[u8],
) -> Result<i64> {
    let now = crate::db::events::utc_now();
    conn.execute(
        "INSERT INTO media_blobs (person_id, filename, mime_type, size_bytes, data, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![person_id, filename, mime_type, data.len() as i64, data, now],
    )
    .context("insert media_blob")?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_media_blob(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM media_blobs WHERE id = ?1", params![id])
        .context("delete media_blob")?;
    Ok(())
}

pub fn list_person_media_blobs(conn: &Connection, person_id: &str) -> Result<Vec<MediaBlobRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, person_id, filename, mime_type, size_bytes, created_at, fact_id,
                    title, description, capture_date
             FROM media_blobs WHERE person_id = ?1
             ORDER BY created_at DESC",
        )
        .context("prepare list_person_media_blobs")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(MediaBlobRow {
                id: row.get(0)?,
                person_id: row.get(1)?,
                filename: row.get(2)?,
                mime_type: row.get(3)?,
                size_bytes: row.get(4)?,
                created_at: row.get(5)?,
                fact_id: row.get(6)?,
                title: row.get(7)?,
                description: row.get(8)?,
                capture_date: row.get(9)?,
            })
        })
        .context("query list_person_media_blobs")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_person_media_blobs")
}

/// Update metadata (title, description, capture_date) for a blob.
pub fn update_media_blob_meta(
    conn: &Connection,
    blob_id: i64,
    title: Option<&str>,
    description: Option<&str>,
    capture_date: Option<&str>,
) -> Result<()> {
    conn.execute(
        "UPDATE media_blobs SET title = ?1, description = ?2, capture_date = ?3 WHERE id = ?4",
        params![title, description, capture_date, blob_id],
    )
    .context("update_media_blob_meta")?;
    Ok(())
}

/// Attach (or detach, if `fact_id` is None) a media blob to a fact.
pub fn set_blob_fact(conn: &Connection, blob_id: i64, fact_id: Option<i64>) -> Result<()> {
    conn.execute(
        "UPDATE media_blobs SET fact_id = ?1 WHERE id = ?2",
        params![fact_id, blob_id],
    )
    .context("set_blob_fact")?;
    Ok(())
}

pub fn get_blob_data(conn: &Connection, id: i64) -> Result<Vec<u8>> {
    conn.query_row(
        "SELECT data FROM media_blobs WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )
    .context("get_blob_data")
}

// ---------------------------------------------------------------------------
// Portrait
// ---------------------------------------------------------------------------

pub fn set_portrait_blob(conn: &Connection, person_id: &str, blob_id: Option<i64>) -> Result<()> {
    conn.execute(
        "UPDATE persons SET portrait_blob_id = ?1 WHERE person_id = ?2",
        params![blob_id, person_id],
    )
    .context("set_portrait_blob")?;
    Ok(())
}

pub fn get_portrait_blob_id(conn: &Connection, person_id: &str) -> Result<Option<i64>> {
    conn.query_row(
        "SELECT portrait_blob_id FROM persons WHERE person_id = ?1",
        params![person_id],
        |row| row.get(0),
    )
    .context("get_portrait_blob_id")
}

// ---------------------------------------------------------------------------
// Temp file extraction
// ---------------------------------------------------------------------------

/// Extract a blob to a temp file. Returns the temp file path.
/// Uses `<temp_dir>/familybook_media/<db_stem>_<id>.<ext>` so different
/// projects don't collide and repeated calls reuse the same file.
pub fn extract_blob_to_temp(
    conn: &Connection,
    id: i64,
    filename: &str,
    db_path: &std::path::Path,
) -> Result<std::path::PathBuf> {
    let ext = std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");

    let db_stem = db_path.file_stem().and_then(|s| s.to_str()).unwrap_or("fb");

    let temp_dir = std::env::temp_dir().join("familybook_media");
    std::fs::create_dir_all(&temp_dir).context("create temp media dir")?;

    let out_path = temp_dir.join(format!("{db_stem}_{id}.{ext}"));

    // Skip extraction if already done (same content, immutable blob)
    if out_path.exists() {
        return Ok(out_path);
    }

    let data = get_blob_data(conn, id)?;
    std::fs::write(&out_path, &data).context("write temp media file")?;
    Ok(out_path)
}
