use std::collections::HashSet;

use anyhow::{Context, Result, anyhow};
use rusqlite::params;
use serde_json::Value;

use crate::sync::familysearch::{MemoryData, NoteData, SourceData};
use crate::sync::tree_import::{
    CachedRelations, RelationIndex, extract_citation, extract_title, relation_entries, send_line,
};
use crate::sync::tree_import_helpers::build_fs_rel_id_lookup;
use crate::sync::tree_import_media::collect_familysearch_media_items;

// ---------------------------------------------------------------------------
// persist_* helpers extracted from persist_person_bundle
// ---------------------------------------------------------------------------

pub(crate) fn persist_relationships(
    tx: &rusqlite::Connection,
    person_id: &str,
    persisted_person_id: &str,
    relations: &CachedRelations,
    now: &str,
) -> Result<i64> {
    tx.execute(
        "DELETE FROM relationships WHERE person_id = ?1",
        params![persisted_person_id],
    )
    .with_context(|| format!("delete relationships for {person_id}"))?;

    let fs_rel_id_lookup = build_fs_rel_id_lookup(person_id, &relations.payload);
    let value_json =
        serde_json::to_string(&relations.payload).context("serialize relationships payload")?;
    let mut seen_relationships = HashSet::<(String, String)>::new();
    let mut count: i64 = 0;

    for (relation_type, related_person_id) in relation_entries(&relations.index) {
        if related_person_id == persisted_person_id {
            continue;
        }
        if !seen_relationships.insert((relation_type.to_string(), related_person_id.clone())) {
            continue;
        }

        let fs_relationship_id = fs_rel_id_lookup
            .get(&(related_person_id.clone(), relation_type.to_string()))
            .cloned();

        tx.execute(
            "
            INSERT INTO relationships(
                person_id, relation_type, related_person_id, value_json, fs_relationship_id, updated_at
            )
            VALUES(?1, ?2, ?3, ?4, ?5, ?6)
            ",
            params![
                persisted_person_id,
                relation_type,
                related_person_id,
                value_json,
                fs_relationship_id,
                now
            ],
        )
        .with_context(|| {
            format!(
                "insert relationship {person_id} -> {relation_type} -> {related_person_id}"
            )
        })?;
        count += 1;
    }

    Ok(count)
}

pub(crate) fn persist_notes(
    tx: &rusqlite::Connection,
    person_id: &str,
    persisted_person_id: &str,
    notes: &[NoteData],
    now: &str,
) -> Result<i64> {
    tx.execute(
        "DELETE FROM person_notes WHERE person_id = ?1",
        params![persisted_person_id],
    )
    .with_context(|| format!("delete notes for {person_id}"))?;

    let mut seen_note_keys = HashSet::new();
    let mut count: i64 = 0;

    for (idx, note) in notes.iter().enumerate() {
        let note_key = note
            .note_key
            .clone()
            .unwrap_or_else(|| format!("note:{idx}"));
        if !seen_note_keys.insert(note_key.clone()) {
            continue;
        }
        let subject = note
            .raw
            .get("subject")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let text_value = note
            .raw
            .get("text")
            .or_else(|| note.raw.get("value"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let raw_json = serde_json::to_string(&note.raw).context("serialize note.raw")?;

        tx.execute(
            "
            INSERT INTO person_notes(person_id, note_key, subject, text_value, raw_json, updated_at)
            VALUES(?1, ?2, ?3, ?4, ?5, ?6)
            ",
            params![
                persisted_person_id,
                note_key,
                subject,
                text_value,
                raw_json,
                now
            ],
        )
        .with_context(|| format!("insert note for {person_id}"))?;
        count += 1;
    }

    Ok(count)
}

pub(crate) fn persist_sources(
    tx: &rusqlite::Connection,
    person_id: &str,
    persisted_person_id: &str,
    sources: &[SourceData],
    now: &str,
) -> Result<i64> {
    tx.execute(
        "DELETE FROM person_sources WHERE person_id = ?1",
        params![persisted_person_id],
    )
    .with_context(|| format!("delete sources for {person_id}"))?;

    let mut seen_source_keys = HashSet::new();
    let mut count: i64 = 0;

    for (idx, source) in sources.iter().enumerate() {
        let source_key = source
            .source_key
            .clone()
            .unwrap_or_else(|| format!("source:{idx}"));
        if !seen_source_keys.insert(source_key.clone()) {
            continue;
        }
        let title = extract_title(&source.raw);
        let citation = extract_citation(&source.raw);
        let raw_json = serde_json::to_string(&source.raw).context("serialize source.raw")?;

        tx.execute(
            "
            INSERT INTO person_sources(person_id, source_key, title, citation, raw_json, updated_at)
            VALUES(?1, ?2, ?3, ?4, ?5, ?6)
            ",
            params![
                persisted_person_id,
                source_key,
                title,
                citation,
                raw_json,
                now
            ],
        )
        .with_context(|| format!("insert source for {person_id}"))?;
        count += 1;
    }

    Ok(count)
}

pub(crate) fn persist_memories(
    tx: &rusqlite::Connection,
    person_id: &str,
    persisted_person_id: &str,
    memories: &[MemoryData],
    now: &str,
) -> Result<i64> {
    tx.execute(
        "DELETE FROM person_memories WHERE person_id = ?1",
        params![persisted_person_id],
    )
    .with_context(|| format!("delete memories for {person_id}"))?;

    let mut seen_memory_keys = HashSet::new();
    let mut count: i64 = 0;

    for (idx, memory) in memories.iter().enumerate() {
        let memory_key = memory
            .memory_key
            .clone()
            .unwrap_or_else(|| format!("memory:{idx}"));
        if !seen_memory_keys.insert(memory_key.clone()) {
            continue;
        }
        let memory_type = memory
            .raw
            .get("type")
            .or_else(|| memory.raw.get("memoryType"))
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .or_else(|| {
                if memory.raw.get("about").is_some() {
                    Some("sourceDescription".to_string())
                } else {
                    None
                }
            });
        let title = extract_title(&memory.raw).or_else(|| {
            memory
                .raw
                .get("title")
                .and_then(Value::as_str)
                .map(ToString::to_string)
        });
        let description = memory
            .raw
            .get("description")
            .or_else(|| memory.raw.get("about"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let text_value = memory
            .raw
            .get("text")
            .or_else(|| memory.raw.get("value"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let raw_json = serde_json::to_string(&memory.raw).context("serialize memory.raw")?;

        tx.execute(
            "
            INSERT INTO person_memories(
                person_id, memory_key, memory_type, title, description, text_value, raw_json, updated_at
            )
            VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ",
            params![
                persisted_person_id,
                memory_key,
                memory_type,
                title,
                description,
                text_value,
                raw_json,
                now
            ],
        )
        .with_context(|| format!("insert memory for {person_id}"))?;
        count += 1;
    }

    Ok(count)
}

pub(crate) fn persist_media_items(
    tx: &rusqlite::Connection,
    person_id: &str,
    persisted_person_id: &str,
    person_raw: &Value,
    sources: &[SourceData],
    memories: &[MemoryData],
    now: &str,
) -> Result<(i64, bool)> {
    let media_items =
        collect_familysearch_media_items(persisted_person_id, person_raw, sources, memories)?;
    tx.execute(
        "DELETE FROM media_items WHERE person_id = ?1 AND media_key LIKE 'fs:%' AND (status IS NULL OR status != 'downloaded')",
        params![persisted_person_id],
    )
    .with_context(|| format!("delete familysearch media for {person_id}"))?;

    let mut has_portrait = false;
    let mut seen_media_keys = HashSet::<String>::new();
    let mut count: i64 = 0;

    for media in media_items {
        if !seen_media_keys.insert(media.media_key.clone()) {
            continue;
        }
        if media.media_role == "portrait" {
            has_portrait = true;
        }

        tx.execute(
            "
            INSERT INTO media_items(
                media_key, person_id, media_role, title, remote_url, local_path,
                mime_type, bytes_size, sha256, status, raw_json, memory_key, source_key, updated_at
            )
            VALUES(?1, ?2, ?3, ?4, ?5, NULL, ?6, NULL, NULL, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(media_key) DO UPDATE SET
                person_id = excluded.person_id,
                media_role = excluded.media_role,
                title = excluded.title,
                remote_url = excluded.remote_url,
                local_path = CASE WHEN media_items.status = 'downloaded' AND media_items.local_path IS NOT NULL THEN media_items.local_path ELSE excluded.local_path END,
                mime_type = excluded.mime_type,
                bytes_size = excluded.bytes_size,
                sha256 = excluded.sha256,
                status = CASE WHEN media_items.status = 'downloaded' AND media_items.local_path IS NOT NULL THEN 'downloaded' ELSE excluded.status END,
                raw_json = excluded.raw_json,
                memory_key = excluded.memory_key,
                source_key = excluded.source_key,
                updated_at = excluded.updated_at
            ",
            params![
                media.media_key,
                persisted_person_id,
                media.media_role,
                media.title,
                media.remote_url,
                media.mime_type,
                media.status,
                media.raw_json,
                media.memory_key,
                media.source_key,
                now
            ],
        )
        .with_context(|| format!("insert media for {person_id}"))?;
        count += 1;
    }

    Ok((count, has_portrait))
}
