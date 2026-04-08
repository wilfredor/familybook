use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::params;
use serde_json::Value;

use crate::db;
use crate::db::{external_ids, person_facts_v2, person_names};
use crate::sync::familysearch::{MemoryData, NoteData, PersonData, SourceData};
use crate::sync::fs_mapper;
use crate::sync::tree_import::{CachedRelations, ImportSummary, TreeImportRequest};
pub use crate::sync::tree_import::PersistCounts;
use crate::sync::tree_import_helpers::parse_relation_index;
use crate::sync::tree_import_persist::{
    persist_media_items, persist_memories, persist_notes, persist_relationships, persist_sources,
};
use crate::sync::tree_import_utils::read_string;

pub(crate) fn insert_import_run(
    db_path: &Path,
    started_at: &str,
    request: &TreeImportRequest,
    api_base_url: &str,
) -> Result<i64> {
    let conn = db::open_connection(db_path)?;
    let generations = i64::from(
        request
            .ancestors_generations
            .max(request.collateral_generations)
            .max(request.descendants_generations),
    );

    conn.execute(
        "
        INSERT INTO sync_runs(started_at, status, root_person_id, generations, base_url)
        VALUES(?1, 'running', ?2, ?3, ?4)
        ",
        params![
            started_at,
            request.root_person_id,
            generations,
            api_base_url
        ],
    )
    .context("insert import sync_run")?;

    Ok(conn.last_insert_rowid())
}

pub(crate) fn finalize_import_run(
    db_path: &Path,
    run_id: i64,
    request: &TreeImportRequest,
    status: &str,
    summary: &ImportSummary,
    last_error: Option<&str>,
) -> Result<()> {
    let conn = db::open_connection(db_path)?;
    let finished_at = db::events::utc_now();

    conn.execute(
        "
        UPDATE sync_runs
        SET finished_at = ?1,
            status = ?2,
            jobs_done = ?3,
            jobs_failed = ?4,
            persons_count = ?5,
            relationships_count = ?6,
            notes_count = ?7,
            sources_count = ?8,
            memories_count = ?9,
            media_count = ?10,
            last_error = ?11
        WHERE id = ?12
        ",
        params![
            finished_at,
            status,
            i64::from(summary.imported),
            i64::from(summary.failed),
            i64::from(summary.imported),
            summary.relationships,
            summary.notes,
            summary.sources,
            summary.memories,
            summary.media,
            last_error,
            run_id
        ],
    )
    .with_context(|| format!("finalize import run id={run_id}"))?;

    if summary.imported > 0 {
        conn.execute(
            "
            INSERT INTO metadata(key, value) VALUES('default_root_person_id', ?1)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value
            ",
            params![request.root_person_id],
        )
        .context("upsert metadata.default_root_person_id")?;

        conn.execute(
            "
            INSERT INTO metadata(key, value) VALUES('last_sync_at', ?1)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value
            ",
            params![db::events::utc_now()],
        )
        .context("upsert metadata.last_sync_at")?;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn persist_person_bundle_for_incremental_sync(
    db_path: &Path,
    run_id: i64,
    person_id: &str,
    person: &PersonData,
    relationships_payload: &Value,
    notes: &[NoteData],
    sources: &[SourceData],
    memories: &[MemoryData],
) -> Result<PersistCounts> {
    let normalized_person_id = person_id.trim().to_uppercase();
    if normalized_person_id.is_empty() {
        anyhow::bail!("empty person_id while persisting incremental sync");
    }

    let relations = CachedRelations {
        payload: relationships_payload.clone(),
        index: parse_relation_index(relationships_payload, &normalized_person_id),
    };
    persist_person_bundle(
        db_path,
        run_id,
        &normalized_person_id,
        person,
        &relations,
        notes,
        sources,
        memories,
    )
}

/// Core bundle persistence logic operating on an already-open connection.
///
/// This does NOT open a transaction — the caller is responsible for wrapping
/// the call in a transaction or savepoint so it can be composed atomically
/// with other operations (e.g. snapshot persistence and queue status update).
#[allow(clippy::too_many_arguments)]
pub(crate) fn persist_person_bundle_in_tx(
    conn: &rusqlite::Connection,
    run_id: i64,
    person_id: &str,
    person: &PersonData,
    relations: &CachedRelations,
    notes: &[NoteData],
    sources: &[SourceData],
    memories: &[MemoryData],
) -> Result<PersistCounts> {
    let now = db::events::utc_now();
    let mut counts = PersistCounts::default();

    let persisted_person_id = person
        .raw
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map_or_else(|| person_id.to_string(), ToString::to_string);

    let raw_json = serde_json::to_string(&person.raw).context("serialize person.raw")?;
    let name = fs_mapper::preferred_display_name_from_fs_json(&person.raw);
    let gender = read_string(&person.raw, "/display/gender");
    let lifespan = read_string(&person.raw, "/display/lifespan");
    let birth_date = read_string(&person.raw, "/display/birthDate");
    let birth_place = read_string(&person.raw, "/display/birthPlace");
    let death_date = read_string(&person.raw, "/display/deathDate");
    let death_place = read_string(&person.raw, "/display/deathPlace");

    conn.execute(
        "
        INSERT INTO persons(
            person_id, name, gender, lifespan, birth_date, birth_place,
            death_date, death_place, raw_json, updated_at
        )
        VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(person_id) DO UPDATE SET
            name = COALESCE(excluded.name, persons.name),
            gender = excluded.gender,
            lifespan = excluded.lifespan,
            birth_date = excluded.birth_date,
            birth_place = excluded.birth_place,
            death_date = excluded.death_date,
            death_place = excluded.death_place,
            raw_json = excluded.raw_json,
            updated_at = excluded.updated_at
        ",
        params![
            &persisted_person_id,
            name,
            gender,
            lifespan,
            birth_date,
            birth_place,
            death_date,
            death_place,
            raw_json,
            now
        ],
    )
    .with_context(|| format!("upsert person {person_id}"))?;

    conn.execute(
        "DELETE FROM person_facts WHERE person_id = ?1",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete legacy person_facts for {person_id}"))?;

    // -----------------------------------------------------------------------
    // Structured tables: person_names, person_facts_v2, person_external_ids
    // This is the canonical path for FamilySearch.
    // -----------------------------------------------------------------------
    persist_domain_tables(conn, &persisted_person_id, &person.raw)?;

    counts.relationships =
        persist_relationships(conn, person_id, &persisted_person_id, relations, &now)?;

    counts.notes = persist_notes(conn, person_id, &persisted_person_id, notes, &now)?;

    counts.sources = persist_sources(conn, person_id, &persisted_person_id, sources, &now)?;

    counts.memories = persist_memories(conn, person_id, &persisted_person_id, memories, &now)?;

    let (media_count, has_portrait) = persist_media_items(
        conn,
        person_id,
        &persisted_person_id,
        &person.raw,
        sources,
        memories,
        &now,
    )?;
    counts.media = media_count;

    conn.execute(
        "
        INSERT INTO person_sync_state(
            person_id,
            last_fetched_at,
            last_notes_at,
            last_sources_at,
            last_memories_at,
            last_portrait_at,
            last_relationships_at,
            last_run_id
        )
        VALUES(?1, ?2, ?2, ?2, ?2, ?3, ?2, ?4)
        ON CONFLICT(person_id) DO UPDATE SET
            last_fetched_at = excluded.last_fetched_at,
            last_notes_at = excluded.last_notes_at,
            last_sources_at = excluded.last_sources_at,
            last_memories_at = excluded.last_memories_at,
            last_portrait_at = COALESCE(excluded.last_portrait_at, person_sync_state.last_portrait_at),
            last_relationships_at = excluded.last_relationships_at,
            last_run_id = excluded.last_run_id
        ",
        params![
            &persisted_person_id,
            now,
            if has_portrait { Some(now.as_str()) } else { None },
            run_id
        ],
    )
    .with_context(|| format!("upsert person_sync_state for {person_id}"))?;

    conn.execute(
        "
        INSERT INTO metadata(key, value)
        VALUES('last_sync_at', ?1)
        ON CONFLICT(key) DO UPDATE SET value = excluded.value
        ",
        params![db::events::utc_now()],
    )
    .context("upsert metadata.last_sync_at")?;

    Ok(counts)
}

/// Convenience wrapper that opens its own connection, wraps in a transaction,
/// and commits. Use [`persist_person_bundle_in_tx`] when composing multiple
/// operations atomically.
#[allow(clippy::too_many_arguments)]
pub(crate) fn persist_person_bundle(
    db_path: &Path,
    run_id: i64,
    person_id: &str,
    person: &PersonData,
    relations: &CachedRelations,
    notes: &[NoteData],
    sources: &[SourceData],
    memories: &[MemoryData],
) -> Result<PersistCounts> {
    let mut conn = db::open_connection(db_path)?;
    let tx = conn.transaction().context("open import transaction")?;
    let counts =
        persist_person_bundle_in_tx(&tx, run_id, person_id, person, relations, notes, sources, memories)?;
    tx.commit().context("commit import transaction")?;
    Ok(counts)
}

fn persist_domain_tables(tx: &rusqlite::Connection, person_id: &str, raw: &Value) -> Result<()> {
    let draft = fs_mapper::draft_from_fs_json(person_id, raw);

    // --- person_names: delete and reinsert ---
    tx.execute(
        "DELETE FROM person_names WHERE person_id = ?1",
        params![person_id],
    )
    .with_context(|| format!("delete person_names for {person_id}"))?;

    for name in &draft.names {
        person_names::insert_person_name(tx, person_id, name)
            .with_context(|| format!("insert person_name for {person_id}"))?;
    }

    // --- person_facts_v2: borrar y reinsertar ---
    tx.execute(
        "DELETE FROM person_facts_v2 WHERE person_id = ?1",
        params![person_id],
    )
    .with_context(|| format!("delete person_facts_v2 for {person_id}"))?;

    for (i, fact) in draft.facts.iter().enumerate() {
        person_facts_v2::insert_person_fact(tx, person_id, fact, i as i64)
            .with_context(|| format!("insert person_fact_v2 for {person_id}"))?;
    }

    // --- person_external_ids: upsert con el FS person ID ---
    if let Some(ext) = &draft.external_id {
        external_ids::upsert_external_id(tx, person_id, ext)
            .with_context(|| format!("upsert external_id for {person_id}"))?;
    }

    Ok(())
}
