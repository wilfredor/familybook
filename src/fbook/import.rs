//! Import a `.fbook` project file into a FamilyBook SQLite database.

use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use base64::Engine;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::Value;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct FbookManifest {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub created_at: String,
    pub last_saved_at: Option<String>,
    pub project_uuid: Option<String>,
    pub project_title: Option<String>,
    pub source_kind: Option<String>,
    pub source_label: Option<String>,
    pub sync_base_url: Option<String>,
    pub root_person_id: Option<String>,
    pub root_person_name: Option<String>,
    pub persons_count: usize,
    pub media_count: usize,
    pub includes_dna: bool,
    pub includes_media: bool,
}

#[derive(Debug, Default)]
pub struct ImportReport {
    pub manifest: Option<FbookManifest>,
    pub persons_inserted: usize,
    pub relationships_inserted: usize,
    pub media_extracted: usize,
    pub errors: Vec<String>,
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Read only the `manifest.json` from a `.fbook` file without importing any data.
/// Cheap — opens the zip, reads ~1 KB of JSON, and closes the file.
pub fn peek_fbook_manifest(path: &Path) -> Result<FbookManifest> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file).context("read fbook zip")?;
    read_json_entry(&mut archive, "manifest.json").context("read manifest.json")
}

/// Import a `.fbook` file into the given SQLite database.
/// Existing data is replaced for matching records (INSERT OR REPLACE).
pub fn import_fbook(
    conn: &mut Connection,
    assets_path: &Path,
    fbook_path: &Path,
) -> Result<ImportReport> {
    let file = std::fs::File::open(fbook_path)
        .with_context(|| format!("open {}", fbook_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).context("read fbook zip archive")?;

    let mut report = ImportReport::default();

    // Read manifest first
    let manifest: FbookManifest =
        read_json_entry(&mut archive, "manifest.json").context("read manifest.json")?;

    if manifest.format != "fbook" {
        anyhow::bail!("not a .fbook file (format = '{}')", manifest.format);
    }
    if manifest.format_version > 1 {
        anyhow::bail!(
            "unsupported .fbook version {} (max supported: 1)",
            manifest.format_version
        );
    }

    report.manifest = Some(manifest);

    let tx = conn.transaction().context("begin import transaction")?;

    // Import core data tables
    let persons: Vec<Value> =
        read_json_entry(&mut archive, "data/persons.json").unwrap_or_default();
    report.persons_inserted = insert_rows(&tx, "persons", &persons, &mut report.errors);

    let names: Vec<Value> = read_json_entry(&mut archive, "data/names.json").unwrap_or_default();
    insert_rows(&tx, "person_names", &names, &mut report.errors);

    let facts: Vec<Value> = read_json_entry(&mut archive, "data/facts.json").unwrap_or_default();
    insert_rows(&tx, "person_facts_v2", &facts, &mut report.errors);

    let rels: Vec<Value> =
        read_json_entry(&mut archive, "data/relationships.json").unwrap_or_default();
    report.relationships_inserted = insert_rows(&tx, "relationships", &rels, &mut report.errors);

    let rel_facts: Vec<Value> =
        read_json_entry(&mut archive, "data/relationship_facts.json").unwrap_or_default();
    insert_rows(&tx, "relationship_facts", &rel_facts, &mut report.errors);

    let ext_ids: Vec<Value> =
        read_json_entry(&mut archive, "data/external_ids.json").unwrap_or_default();
    insert_rows(&tx, "person_external_ids", &ext_ids, &mut report.errors);

    let notes: Vec<Value> = read_json_entry(&mut archive, "data/notes.json").unwrap_or_default();
    insert_rows(&tx, "person_notes", &notes, &mut report.errors);

    let sources: Vec<Value> =
        read_json_entry(&mut archive, "data/sources.json").unwrap_or_default();
    insert_rows(&tx, "person_sources", &sources, &mut report.errors);

    let memories: Vec<Value> =
        read_json_entry(&mut archive, "data/memories.json").unwrap_or_default();
    insert_rows(&tx, "person_memories", &memories, &mut report.errors);

    // Import DNA
    let dna_segs: Vec<Value> =
        read_json_entry(&mut archive, "dna/segments.json").unwrap_or_default();
    insert_rows(&tx, "dna_segments", &dna_segs, &mut report.errors);

    let dna_eth: Vec<Value> =
        read_json_entry(&mut archive, "dna/ethnicity.json").unwrap_or_default();
    insert_rows(&tx, "dna_ethnicity", &dna_eth, &mut report.errors);

    let dna_matches: Vec<Value> =
        read_json_entry(&mut archive, "dna/matches.json").unwrap_or_default();
    insert_rows(&tx, "dna_matches", &dna_matches, &mut report.errors);

    let dna_hap: Vec<Value> =
        read_json_entry(&mut archive, "dna/haplogroups.json").unwrap_or_default();
    insert_rows(&tx, "dna_haplogroups", &dna_hap, &mut report.errors);

    let dna_traits: Vec<Value> =
        read_json_entry(&mut archive, "dna/traits.json").unwrap_or_default();
    insert_rows(&tx, "dna_traits", &dna_traits, &mut report.errors);

    // Import historical events
    let historical: Vec<Value> =
        read_json_entry(&mut archive, "meta/historical_events.json").unwrap_or_default();
    insert_rows(&tx, "historical_events", &historical, &mut report.errors);

    // Import deduplication decisions and aliases
    let aliases: Vec<Value> =
        read_json_entry(&mut archive, "data/aliases.json").unwrap_or_default();
    insert_rows(&tx, "person_aliases", &aliases, &mut report.errors);

    let ignored_dupes: Vec<Value> =
        read_json_entry(&mut archive, "data/ignored_dupes.json").unwrap_or_default();
    insert_rows(
        &tx,
        "duplicate_pair_ignored",
        &ignored_dupes,
        &mut report.errors,
    );

    // Import sync state (preserves FamilySearch fetch timestamps)
    let sync_state: Vec<Value> =
        read_json_entry(&mut archive, "data/sync_state.json").unwrap_or_default();
    insert_rows(&tx, "person_sync_state", &sync_state, &mut report.errors);

    tx.commit().context("commit import transaction")?;

    // Restore root_person_id in metadata
    if let Some(ref mf) = report.manifest {
        restore_project_metadata_from_manifest(conn, mf);
        if let Some(ref rid) = mf.root_person_id {
            let _ = crate::db::metadata::set(conn, "root_person_id", rid);
        }
    }

    // Extract media files
    report.media_extracted = extract_media_files(&mut archive, assets_path, &mut report.errors);

    Ok(report)
}

fn restore_project_metadata_from_manifest(conn: &Connection, manifest: &FbookManifest) {
    set_optional_metadata(conn, "project_uuid", manifest.project_uuid.as_deref());
    set_optional_metadata(conn, "project_title", manifest.project_title.as_deref());
    set_optional_metadata(conn, "project_created_at", Some(manifest.created_at.as_str()));
    set_optional_metadata(
        conn,
        "project_last_saved_at",
        manifest.last_saved_at.as_deref(),
    );
    set_optional_metadata(
        conn,
        "project_source_kind",
        manifest.source_kind.as_deref(),
    );
    set_optional_metadata(
        conn,
        "project_source_label",
        manifest.source_label.as_deref(),
    );
    set_optional_metadata(conn, "fs_api_base_url", manifest.sync_base_url.as_deref());
}

fn set_optional_metadata(conn: &Connection, key: &str, value: Option<&str>) {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return;
    };
    if let Err(err) = crate::db::metadata::set(conn, key, value) {
        log::warn!("failed to restore metadata key '{key}' from manifest: {err:#}");
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn read_json_entry<R: Read + std::io::Seek, T: serde::de::DeserializeOwned>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<T> {
    let mut entry = archive
        .by_name(name)
        .with_context(|| format!("find entry {name} in archive"))?;
    let mut bytes = Vec::new();
    entry
        .read_to_end(&mut bytes)
        .with_context(|| format!("read entry {name}"))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse JSON from {name}"))
}

/// Insert rows into a table using INSERT OR REPLACE generated dynamically
/// from the column names in the first row. Skips rows with errors.
fn insert_rows(conn: &Connection, table: &str, rows: &[Value], errors: &mut Vec<String>) -> usize {
    if rows.is_empty() {
        return 0;
    }
    let Some(first) = rows.first().and_then(Value::as_object) else {
        return 0;
    };
    let cols: Vec<String> = first.keys().cloned().collect();
    let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
    let col_list = cols.join(", ");
    let val_list = placeholders.join(", ");
    let sql = format!("INSERT OR REPLACE INTO {table} ({col_list}) VALUES ({val_list})");

    let mut stmt = match conn.prepare(&sql) {
        Ok(s) => s,
        Err(e) => {
            errors.push(format!("{table}: prepare failed: {e}"));
            return 0;
        }
    };

    let mut count = 0usize;
    for row in rows {
        let Some(obj) = row.as_object() else { continue };
        let params: Vec<rusqlite::types::Value> = cols
            .iter()
            .map(|col| json_value_to_rusqlite(obj.get(col).unwrap_or(&Value::Null)))
            .collect();

        match stmt.execute(rusqlite::params_from_iter(params.iter())) {
            Ok(_) => count += 1,
            Err(e) => errors.push(format!("{table}: {e}")),
        }
    }
    count
}

fn json_value_to_rusqlite(v: &Value) -> rusqlite::types::Value {
    match v {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(if *b { 1 } else { 0 }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                rusqlite::types::Value::Integer(i)
            } else if let Some(f) = n.as_f64() {
                rusqlite::types::Value::Real(f)
            } else {
                rusqlite::types::Value::Null
            }
        }
        Value::String(s) => {
            if let Some(b64) = s.strip_prefix("__blob__:") {
                match base64::engine::general_purpose::STANDARD.decode(b64) {
                    Ok(bytes) => rusqlite::types::Value::Blob(bytes),
                    Err(_) => rusqlite::types::Value::Text(s.clone()),
                }
            } else {
                rusqlite::types::Value::Text(s.clone())
            }
        }
        Value::Array(_) | Value::Object(_) => rusqlite::types::Value::Text(v.to_string()),
    }
}

fn extract_media_files<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    assets_path: &Path,
    errors: &mut Vec<String>,
) -> usize {
    // Collect (index, file_name) for all media/files/* entries in one pass.
    let media_entries: Vec<(usize, String)> = (0..archive.len())
        .filter_map(|i| {
            let entry = archive.by_index(i).ok()?;
            let name = entry.name();
            let file_name = name.strip_prefix("media/files/")?.to_string();
            Some((i, file_name))
        })
        .collect();

    let mut count = 0usize;
    for (idx, file_name) in &media_entries {
        let dest = assets_path.join(file_name);
        if let Some(parent) = dest.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        let Ok(mut entry) = archive.by_index(*idx) else {
            continue;
        };
        let mut data = Vec::new();
        if entry.read_to_end(&mut data).is_err() {
            errors.push(format!(
                "failed to read media entry media/files/{file_name}"
            ));
            continue;
        }
        match std::fs::write(&dest, &data) {
            Ok(_) => count += 1,
            Err(e) => errors.push(format!("write {}: {e}", dest.display())),
        }
    }
    count
}
