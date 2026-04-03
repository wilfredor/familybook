//! Export a `.fbook` project file from a FamilyBook SQLite database.
//!
//! Format: ZIP container with Zstandard compression for JSON entries,
//! and `Stored` (no compression) for binary media files.

use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use base64::Engine;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::db;

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct FbookManifest {
    pub format: &'static str,
    pub format_version: u32,
    pub app_version: &'static str,
    pub created_at: String,
    pub root_person_id: Option<String>,
    pub root_person_name: Option<String>,
    pub persons_count: usize,
    pub media_count: usize,
    pub includes_dna: bool,
    pub includes_media: bool,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Export the full project to a `.fbook` file at `out_path`.
pub fn export_fbook(
    conn: &Connection,
    assets_path: &Path,
    out_path: &Path,
) -> Result<FbookManifest> {
    let file = std::fs::File::create(out_path)
        .with_context(|| format!("create {}", out_path.display()))?;
    let mut zip = ZipWriter::new(file);

    let zstd = FileOptions::default().compression_method(CompressionMethod::Zstd);
    let stored = FileOptions::default().compression_method(CompressionMethod::Stored);

    // --- collect all data first, then write manifest before data entries ---

    // core tables
    let persons = query_all(conn, "SELECT * FROM persons ORDER BY person_id")?;
    let relationships = query_all(
        conn,
        "SELECT * FROM relationships ORDER BY person_id, relation_type, related_person_id",
    )?;
    let names = query_all(
        conn,
        "SELECT * FROM person_names ORDER BY person_id, sort_order",
    )?;
    let facts = query_all(
        conn,
        "SELECT * FROM person_facts_v2 ORDER BY person_id, seq",
    )?;
    let rel_facts = query_all(conn, "SELECT * FROM relationship_facts ORDER BY person_id")?;
    let ext_ids = query_all(conn, "SELECT * FROM person_external_ids ORDER BY person_id")?;
    let notes = query_all(conn, "SELECT * FROM person_notes ORDER BY person_id")?;
    let sources = query_all(conn, "SELECT * FROM person_sources ORDER BY person_id")?;
    let memories = query_all(conn, "SELECT * FROM person_memories ORDER BY person_id")?;
    let aliases = query_all(
        conn,
        "SELECT * FROM person_aliases ORDER BY alias_person_id",
    )?;
    let ignored_dupes = query_all(
        conn,
        "SELECT * FROM duplicate_pair_ignored ORDER BY person_id_a",
    )?;
    let sync_state = query_all(conn, "SELECT * FROM person_sync_state ORDER BY person_id")?;

    // dna tables
    let dna_segments = query_all(conn, "SELECT * FROM dna_segments ORDER BY person_id")?;
    let dna_ethnicity = query_all(conn, "SELECT * FROM dna_ethnicity ORDER BY person_id")?;
    let dna_matches = query_all(conn, "SELECT * FROM dna_matches ORDER BY person_id")?;
    let dna_haplogroups = query_all(conn, "SELECT * FROM dna_haplogroups ORDER BY person_id")?;
    let dna_traits = query_all(conn, "SELECT * FROM dna_traits ORDER BY rsid")?;

    // meta
    let historical = query_all(conn, "SELECT * FROM historical_events ORDER BY start_year")?;

    // media index
    let media_index = query_all(
        conn,
        "SELECT * FROM media_items ORDER BY person_id, media_key",
    )?;

    // build manifest before writing anything
    let persons_count = persons.len();
    let includes_dna = !dna_segments.is_empty()
        || !dna_ethnicity.is_empty()
        || !dna_matches.is_empty()
        || !dna_haplogroups.is_empty();

    let root_person_id = db::metadata::get(conn, "root_person_id").ok().flatten();
    let root_person_name = root_person_id.as_deref().and_then(|rid| {
        conn.query_row(
            "SELECT name FROM persons WHERE person_id = ?1",
            [rid],
            |row| row.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten()
    });

    let manifest = FbookManifest {
        format: "fbook",
        format_version: 1,
        app_version: env!("CARGO_PKG_VERSION"),
        created_at: chrono_now(),
        root_person_id,
        root_person_name,
        persons_count,
        media_count: 0, // updated below after counting
        includes_dna,
        includes_media: false, // updated below
    };

    // manifest FIRST so readers can inspect without scanning the full archive
    write_json_entry(&mut zip, "manifest.json", &manifest, zstd)?;

    // data entries
    write_json_entry(&mut zip, "data/persons.json", &persons, zstd)?;
    write_json_entry(&mut zip, "data/relationships.json", &relationships, zstd)?;
    write_json_entry(&mut zip, "data/names.json", &names, zstd)?;
    write_json_entry(&mut zip, "data/facts.json", &facts, zstd)?;
    write_json_entry(&mut zip, "data/relationship_facts.json", &rel_facts, zstd)?;
    write_json_entry(&mut zip, "data/external_ids.json", &ext_ids, zstd)?;
    write_json_entry(&mut zip, "data/notes.json", &notes, zstd)?;
    write_json_entry(&mut zip, "data/sources.json", &sources, zstd)?;
    write_json_entry(&mut zip, "data/memories.json", &memories, zstd)?;
    write_json_entry(&mut zip, "data/aliases.json", &aliases, zstd)?;
    write_json_entry(&mut zip, "data/ignored_dupes.json", &ignored_dupes, zstd)?;
    write_json_entry(&mut zip, "data/sync_state.json", &sync_state, zstd)?;
    write_json_entry(&mut zip, "dna/segments.json", &dna_segments, zstd)?;
    write_json_entry(&mut zip, "dna/ethnicity.json", &dna_ethnicity, zstd)?;
    write_json_entry(&mut zip, "dna/matches.json", &dna_matches, zstd)?;
    write_json_entry(&mut zip, "dna/haplogroups.json", &dna_haplogroups, zstd)?;
    write_json_entry(&mut zip, "dna/traits.json", &dna_traits, zstd)?;
    write_json_entry(&mut zip, "meta/historical_events.json", &historical, zstd)?;
    write_json_entry(&mut zip, "media/index.json", &media_index, zstd)?;

    // media files (Stored – already compressed)
    let media_count = embed_media_files(&mut zip, &media_index, assets_path, stored)?;

    zip.finish().context("finalize zip")?;

    // return manifest with accurate counts
    Ok(FbookManifest {
        media_count,
        includes_media: media_count > 0,
        ..manifest
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Query all rows from a SQL statement and return them as a Vec of JSON objects.
/// Column names are used as keys.
fn query_all(conn: &Connection, sql: &str) -> Result<Vec<Value>> {
    let mut stmt = conn
        .prepare(sql)
        .with_context(|| format!("prepare: {sql}"))?;
    let col_names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let rows = stmt
        .query_map([], |row| {
            let mut map = serde_json::Map::new();
            for (i, col) in col_names.iter().enumerate() {
                let v: rusqlite::types::Value = row.get(i)?;
                map.insert(col.clone(), rusqlite_value_to_json(v));
            }
            Ok(Value::Object(map))
        })
        .with_context(|| format!("query: {sql}"))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .with_context(|| format!("collect: {sql}"))?;
    Ok(rows)
}

fn rusqlite_value_to_json(v: rusqlite::types::Value) -> Value {
    match v {
        rusqlite::types::Value::Null => Value::Null,
        rusqlite::types::Value::Integer(i) => Value::Number(i.into()),
        rusqlite::types::Value::Real(f) => serde_json::Number::from_f64(f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        rusqlite::types::Value::Text(s) => Value::String(s),
        rusqlite::types::Value::Blob(b) => {
            // Prefix with sentinel so the importer can reconstruct the BLOB type
            Value::String(format!(
                "__blob__:{}",
                base64::engine::general_purpose::STANDARD.encode(b)
            ))
        }
    }
}

fn write_json_entry<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    name: &str,
    data: &impl Serialize,
    options: FileOptions,
) -> Result<()> {
    zip.start_file(name, options)
        .with_context(|| format!("zip start_file {name}"))?;
    let json = serde_json::to_vec(data).with_context(|| format!("serialize {name}"))?;
    zip.write_all(&json)
        .with_context(|| format!("write {name}"))?;
    Ok(())
}

/// Embed media files from the assets directory into the ZIP.
/// Returns the number of files successfully embedded.
fn embed_media_files<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    media_index: &[Value],
    assets_path: &Path,
    stored: FileOptions,
) -> Result<usize> {
    let mut count = 0usize;
    for item in media_index {
        let local_path = match item.get("local_path").and_then(Value::as_str) {
            Some(p) if !p.is_empty() => p.to_string(),
            _ => continue,
        };
        let media_key = match item.get("media_key").and_then(Value::as_str) {
            Some(k) => k.to_string(),
            None => continue,
        };

        // local_path is stored relative to assets_path or as absolute
        let full_path = if std::path::Path::new(&local_path).is_absolute() {
            std::path::PathBuf::from(&local_path)
        } else {
            assets_path.join(&local_path)
        };

        if !full_path.exists() {
            continue;
        }

        let ext = full_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("bin");
        let entry_name = format!("media/files/{media_key}.{ext}");

        let data = match std::fs::read(&full_path) {
            Ok(d) => d,
            Err(_) => continue,
        };

        if zip.start_file(&entry_name, stored).is_ok() {
            let _ = zip.write_all(&data);
            count += 1;
        }
    }
    Ok(count)
}

fn chrono_now() -> String {
    // Use SystemTime since we don't have chrono
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Format as ISO 8601 UTC (simplified)
    let (y, mo, d, h, mi, s) = epoch_to_ymd_hms(secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

fn epoch_to_ymd_hms(secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let s = secs % 60;
    let total_min = secs / 60;
    let mi = total_min % 60;
    let total_h = total_min / 60;
    let h = total_h % 24;
    let total_days = total_h / 24;
    // Gregorian calendar approximation
    let (y, mo, d) = days_to_ymd(total_days);
    (y, mo, d, h, mi, s)
}

/// Public wrapper for use by GUI callers that need date formatting.
pub fn days_to_ymd_pub(days: u64) -> (u64, u64, u64) {
    days_to_ymd(days)
}

fn days_to_ymd(days: u64) -> (u64, u64, u64) {
    // Days since 1970-01-01
    let mut y = 1970u64;
    let mut remaining = days;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        y += 1;
    }
    let leap = is_leap(y);
    let month_days: [u64; 12] = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut mo = 1u64;
    for &md in &month_days {
        if remaining < md {
            break;
        }
        remaining -= md;
        mo += 1;
    }
    (y, mo, remaining + 1)
}

fn is_leap(y: u64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
