use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use rusqlite::params;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::db;
use crate::sync::familysearch::{MemoryData, NoteData, PersonData, SourceData};
use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import_media::{collect_familysearch_media_items, download_pending_portraits};
use crate::sync::tree_import_persist::{persist_relationships, persist_notes, persist_sources, persist_memories, persist_media_items};
use crate::sync::tree_import_helpers::{
    add_discovered_person, build_fs_rel_id_lookup, get_or_fetch_relations,
    parse_relation_index, relation_neighbors,
};

#[derive(Debug, Clone)]
pub struct TreeImportRequest {
    pub root_person_id: String,
    pub ancestors_generations: u32,
    pub collateral_generations: u32,
    pub descendants_generations: u32,
}

#[derive(Debug, Default, Clone, Copy)]
struct ImportSummary {
    imported: u32,
    failed: u32,
    relationships: i64,
    notes: i64,
    sources: i64,
    memories: i64,
    media: i64,
    cancelled: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct PersistCounts {
    relationships: i64,
    notes: i64,
    sources: i64,
    memories: i64,
    media: i64,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PersistBundleStats {
    pub relationships: i64,
    pub notes: i64,
    pub sources: i64,
    pub memories: i64,
    pub media: i64,
}

#[derive(Debug, Clone)]
pub(crate) struct PersistMediaItem {
    pub(crate) media_key: String,
    pub(crate) media_role: String,
    pub(crate) title: Option<String>,
    pub(crate) remote_url: Option<String>,
    pub(crate) mime_type: Option<String>,
    pub(crate) status: String,
    pub(crate) raw_json: String,
    pub(crate) memory_key: Option<String>,
    pub(crate) source_key: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct CachedRelations {
    pub(crate) payload: Value,
    pub(crate) index: RelationIndex,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RelationIndex {
    pub(crate) father: Option<String>,
    pub(crate) mother: Option<String>,
    pub(crate) spouses: Vec<String>,
    pub(crate) children: Vec<String>,
}

#[allow(clippy::too_many_lines)]
pub async fn run_tree_import_worker(
    db_path: PathBuf,
    provider: std::sync::Arc<dyn PersonDataProvider>,
    assets_path: PathBuf,
    request: TreeImportRequest,
    progress_tx: mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: CancellationToken,
) -> Result<u32> {
    let normalized_request = TreeImportRequest {
        root_person_id: request.root_person_id.trim().to_uppercase(),
        ancestors_generations: request.ancestors_generations.clamp(0, 12),
        collateral_generations: request.collateral_generations.clamp(0, 12),
        descendants_generations: request.descendants_generations.clamp(0, 12),
    };

    if normalized_request.root_person_id.is_empty() {
        return Err(anyhow!("Root Person ID is required for import"));
    }

    let started_at = db::events::utc_now();
    let db_path_for_run = db_path.clone();
    let request_for_run = normalized_request.clone();
    let run_id = tokio::task::spawn_blocking(move || -> Result<i64> {
        insert_import_run(&db_path_for_run, &started_at, &request_for_run, "")
    })
    .await
    .context("join insert_import_run")??;

    send_line(
        &progress_tx,
        format!(
            "FamilySearch import started (run #{run_id}) · root={} · ancestors={} · collateral={} · descendants={}",
            normalized_request.root_person_id,
            normalized_request.ancestors_generations,
            normalized_request.collateral_generations,
            normalized_request.descendants_generations
        ),
    );

    let result = run_tree_import_inner(
        provider.as_ref(),
        db_path.clone(),
        &assets_path,
        run_id,
        &normalized_request,
        &progress_tx,
        cancellation,
    )
    .await;

    match result {
        Ok(summary) => {
            let status = if summary.cancelled {
                "cancelled"
            } else {
                "done"
            };
            let last_error = if summary.failed > 0 {
                Some(format!(
                    "{} person(s) with import errors",
                    summary.failed
                ))
            } else {
                None
            };

            let db_path_for_finish = db_path.clone();
            let request_for_finish = normalized_request.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                finalize_import_run(
                    &db_path_for_finish,
                    run_id,
                    &request_for_finish,
                    status,
                    &summary,
                    last_error.as_deref(),
                )
            })
            .await
            .context("join finalize_import_run success")??;

            if summary.cancelled {
                send_line(&progress_tx, "Import canceled by user");
            } else {
                send_line(
                    &progress_tx,
                    format!(
                        "Import finished: {} imported, {} errors",
                        summary.imported, summary.failed
                    ),
                );
            }

            let _ = progress_tx.send(SyncProgressEvent::Done(summary.imported));
            Ok(summary.imported)
        }
        Err(err) => {
            let err_text = err.to_string();
            let db_path_for_fail = db_path.clone();
            let request_for_fail = normalized_request.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                finalize_import_run(
                    &db_path_for_fail,
                    run_id,
                    &request_for_fail,
                    "failed",
                    &ImportSummary::default(),
                    Some(&err_text),
                )
            })
            .await
            .context("join finalize_import_run failed")??;
            Err(err)
        }
    }
}

#[allow(clippy::too_many_lines)]
async fn run_tree_import_inner(
    client: &dyn PersonDataProvider,
    db_path: PathBuf,
    assets_path: &Path,
    run_id: i64,
    request: &TreeImportRequest,
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: CancellationToken,
) -> Result<ImportSummary> {
    let root_id = request.root_person_id.clone();
    let mut relation_cache: HashMap<String, CachedRelations> = HashMap::new();
    let mut target_ids: Vec<String> = Vec::new();
    let mut target_set: HashSet<String> = HashSet::new();
    add_discovered_person(&mut target_ids, &mut target_set, root_id.clone());

    // ── Step 0: Validate root person ────────────────────────────────────
    send_line(
        progress_tx,
        format!("Validating root person {} in FamilySearch...", root_id),
    );

    let root_person = client
        .get_person(&root_id)
        .await
        .with_context(|| format!("Could not fetch root person {root_id} from FamilySearch"))?;

    let actual_root_id = root_person
        .raw
        .get("id")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_uppercase())
        .unwrap_or_else(|| root_id.clone());

    let root_name = root_person
        .raw
        .get("display")
        .and_then(|d| d.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("(sin nombre)")
        .to_string();

    let root_gender = root_person
        .raw
        .get("display")
        .and_then(|d| d.get("gender"))
        .and_then(Value::as_str)
        .unwrap_or("?");

    let root_lifespan = root_person
        .raw
        .get("display")
        .and_then(|d| d.get("lifespan"))
        .and_then(Value::as_str)
        .unwrap_or("");

    send_line(
        progress_tx,
        format!(
            "Root person confirmed: {} · {} · {} · {}",
            actual_root_id, root_name, root_gender, root_lifespan
        ),
    );

    if actual_root_id != root_id {
        send_line(
            progress_tx,
            format!(
                "⚠ WARNING: requested ID={} differs from actual ID={}. FamilySearch may have redirected (merged person). Using actual ID.",
                root_id, actual_root_id
            ),
        );
        // Update the root_id to use the actual one
        target_ids.clear();
        target_set.clear();
        add_discovered_person(&mut target_ids, &mut target_set, actual_root_id.clone());
    }

    let root_id = actual_root_id;

    let mut cancelled = false;

    if request.ancestors_generations > 0 {
        send_line(
            progress_tx,
            format!(
                "Descubriendo ancestros hasta {} generaciones",
                request.ancestors_generations
            ),
        );
        let mut queue = VecDeque::from([(root_id.clone(), 0_u32)]);
        let mut visited = HashSet::from([root_id.clone()]);

        while let Some((person_id, depth)) = queue.pop_front() {
            if cancellation.is_cancelled() {
                cancelled = true;
                break;
            }
            if depth >= request.ancestors_generations {
                continue;
            }

            let relations = match get_or_fetch_relations(client, &person_id, &mut relation_cache)
                .await
            {
                Ok(value) => value,
                Err(err) => {
                    send_line(
                        progress_tx,
                        format!("Could not read relationships (ancestors) for {person_id}: {err}"),
                    );
                    continue;
                }
            };

            send_line(
                progress_tx,
                format!(
                    "  [{}/ancestors] {} → father={}, mother={}, children={}, spouses={}",
                    depth + 1,
                    person_id,
                    relations.index.father.as_deref().unwrap_or("-"),
                    relations.index.mother.as_deref().unwrap_or("-"),
                    relations.index.children.len(),
                    relations.index.spouses.len(),
                ),
            );

            for parent in [
                relations.index.father.clone(),
                relations.index.mother.clone(),
            ]
            .into_iter()
            .flatten()
            {
                if visited.insert(parent.clone()) {
                    add_discovered_person(&mut target_ids, &mut target_set, parent.clone());
                    queue.push_back((parent, depth + 1));
                }
            }
        }
    }

    if !cancelled && request.descendants_generations > 0 {
        send_line(
            progress_tx,
            format!(
                "Descubriendo descendientes hasta {} generaciones",
                request.descendants_generations
            ),
        );
        let mut queue = VecDeque::from([(root_id.clone(), 0_u32)]);
        let mut visited = HashSet::from([root_id.clone()]);

        while let Some((person_id, depth)) = queue.pop_front() {
            if cancellation.is_cancelled() {
                cancelled = true;
                break;
            }
            if depth >= request.descendants_generations {
                continue;
            }

            let relations = match get_or_fetch_relations(client, &person_id, &mut relation_cache)
                .await
            {
                Ok(value) => value,
                Err(err) => {
                    send_line(
                        progress_tx,
                        format!(
                            "Could not read relationships (descendants) for {person_id}: {err}"
                        ),
                    );
                    continue;
                }
            };

            send_line(
                progress_tx,
                format!(
                    "  [{}/descendants] {} → father={}, mother={}, children={}, spouses={}",
                    depth + 1,
                    person_id,
                    relations.index.father.as_deref().unwrap_or("-"),
                    relations.index.mother.as_deref().unwrap_or("-"),
                    relations.index.children.len(),
                    relations.index.spouses.len(),
                ),
            );

            for child in relations.index.children.clone() {
                if visited.insert(child.clone()) {
                    add_discovered_person(&mut target_ids, &mut target_set, child.clone());
                    queue.push_back((child, depth + 1));
                }
            }
        }
    }

    if !cancelled && request.collateral_generations > 0 {
        send_line(
            progress_tx,
            format!(
                "Descubriendo ramas laterales hasta {} generaciones",
                request.collateral_generations
            ),
        );
        let mut queue = VecDeque::from([(root_id.clone(), 0_u32)]);
        let mut visited = HashSet::from([root_id.clone()]);

        while let Some((person_id, depth)) = queue.pop_front() {
            if cancellation.is_cancelled() {
                cancelled = true;
                break;
            }
            if depth >= request.collateral_generations {
                continue;
            }

            let relations = match get_or_fetch_relations(client, &person_id, &mut relation_cache)
                .await
            {
                Ok(value) => value,
                Err(err) => {
                    send_line(
                        progress_tx,
                        format!("Could not read relationships (collateral) for {person_id}: {err}"),
                    );
                    continue;
                }
            };

            send_line(
                progress_tx,
                format!(
                    "  [{}/collateral] {} → father={}, mother={}, children={}, spouses={}",
                    depth + 1,
                    person_id,
                    relations.index.father.as_deref().unwrap_or("-"),
                    relations.index.mother.as_deref().unwrap_or("-"),
                    relations.index.children.len(),
                    relations.index.spouses.len(),
                ),
            );

            for neighbor in relation_neighbors(&relations.index) {
                if visited.insert(neighbor.clone()) {
                    add_discovered_person(&mut target_ids, &mut target_set, neighbor.clone());
                    queue.push_back((neighbor, depth + 1));
                }
            }
        }
    }

    if cancelled {
        return Ok(ImportSummary {
            cancelled: true,
            ..ImportSummary::default()
        });
    }

    #[allow(clippy::cast_possible_truncation)]
    let total = target_ids.len() as u32;
    send_line(
        progress_tx,
        format!("Target people for import: {total}"),
    );
    send_progress(
        progress_tx,
        0,
        total,
        "Preparing profile download".to_string(),
    );

    let mut summary = ImportSummary::default();

    for (idx, person_id) in target_ids.iter().enumerate() {
        if cancellation.is_cancelled() {
            summary.cancelled = true;
            break;
        }

        #[allow(clippy::cast_possible_truncation)]
        let current = idx as u32;
        send_progress(
            progress_tx,
            current,
            total,
            format!("Downloading person {person_id}"),
        );

        let person = match client.get_person(person_id).await {
            Ok(value) => value,
            Err(err) => {
                summary.failed = summary.failed.saturating_add(1);
                send_line(
                    progress_tx,
                    format!("Error downloading person {person_id}: {err}"),
                );
                send_progress(
                    progress_tx,
                    current.saturating_add(1),
                    total,
                    format!("Error en {person_id}"),
                );
                continue;
            }
        };

        let relations = match get_or_fetch_relations(client, person_id, &mut relation_cache).await {
            Ok(value) => value,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Relaciones no disponibles para {person_id}: {err}"),
                );
                CachedRelations {
                    payload: serde_json::json!({}),
                    index: RelationIndex::default(),
                }
            }
        };

        let notes = match client.get_person_notes(person_id).await {
            Ok(value) => value,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Notas no disponibles para {person_id}: {err}"),
                );
                Vec::new()
            }
        };

        let sources = match client.get_person_sources(person_id).await {
            Ok(value) => value,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Fuentes no disponibles para {person_id}: {err}"),
                );
                Vec::new()
            }
        };

        let memories = match client.get_person_memories(person_id).await {
            Ok(value) => value,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Recuerdos no disponibles para {person_id}: {err}"),
                );
                Vec::new()
            }
        };

        let db_path_for_write = db_path.clone();
        let person_id_for_write = person_id.clone();
        let person_for_write = person.clone();
        let relations_for_write = relations.clone();
        let notes_for_write = notes.clone();
        let sources_for_write = sources.clone();
        let memories_for_write = memories.clone();
        let counts = tokio::task::spawn_blocking(move || -> Result<PersistCounts> {
            persist_person_bundle(
                &db_path_for_write,
                run_id,
                &person_id_for_write,
                &person_for_write,
                &relations_for_write,
                &notes_for_write,
                &sources_for_write,
                &memories_for_write,
            )
        })
        .await
        .context("join persist_person_bundle")?;

        match counts {
            Ok(counts) => {
                summary.imported = summary.imported.saturating_add(1);
                summary.relationships += counts.relationships;
                summary.notes += counts.notes;
                summary.sources += counts.sources;
                summary.memories += counts.memories;
                summary.media += counts.media;
                let imported_name = read_string(&person.raw, "/display/name")
                    .unwrap_or_else(|| "(sin nombre)".to_string());
                send_line(
                    progress_tx,
                    format!(
                        "✓ {person_id} · {imported_name} imported (rels={}, notes={}, sources={}, memories={}, media={})",
                        counts.relationships,
                        counts.notes,
                        counts.sources,
                        counts.memories,
                        counts.media
                    ),
                );
                send_progress(
                    progress_tx,
                    current.saturating_add(1),
                    total,
                    format!("Importada {person_id}"),
                );
            }
            Err(err) => {
                summary.failed = summary.failed.saturating_add(1);
                send_line(
                    progress_tx,
                    format!("Error saving person {person_id}: {err}"),
                );
                send_progress(
                    progress_tx,
                    current.saturating_add(1),
                    total,
                    format!("Error en {person_id}"),
                );
            }
        }
    }

    // Download portrait images for all imported persons
    if !summary.cancelled {
        download_pending_portraits(
            client,
            &db_path,
            assets_path,
            &target_ids,
            progress_tx,
            &cancellation,
        )
        .await;
    }

    Ok(summary)
}

fn insert_import_run(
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

fn finalize_import_run(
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
) -> Result<PersistBundleStats> {
    let normalized_person_id = person_id.trim().to_uppercase();
    if normalized_person_id.is_empty() {
        anyhow::bail!("empty person_id while persisting incremental sync");
    }

    let relations = CachedRelations {
        payload: relationships_payload.clone(),
        index: parse_relation_index(relationships_payload, &normalized_person_id),
    };
    let counts = persist_person_bundle(
        db_path,
        run_id,
        &normalized_person_id,
        person,
        &relations,
        notes,
        sources,
        memories,
    )?;

    Ok(PersistBundleStats {
        relationships: counts.relationships,
        notes: counts.notes,
        sources: counts.sources,
        memories: counts.memories,
        media: counts.media,
    })
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_lines)]
fn persist_person_bundle(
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
    let name = read_string(&person.raw, "/display/name");
    let gender = read_string(&person.raw, "/display/gender");
    let lifespan = read_string(&person.raw, "/display/lifespan");
    let birth_date = read_string(&person.raw, "/display/birthDate");
    let birth_place = read_string(&person.raw, "/display/birthPlace");
    let death_date = read_string(&person.raw, "/display/deathDate");
    let death_place = read_string(&person.raw, "/display/deathPlace");

    tx.execute(
        "
        INSERT INTO persons(
            person_id, name, gender, lifespan, birth_date, birth_place,
            death_date, death_place, raw_json, updated_at
        )
        VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(person_id) DO UPDATE SET
            name = excluded.name,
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

    tx.execute(
        "DELETE FROM person_facts WHERE person_id = ?1",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete legacy person_facts for {person_id}"))?;

    // -----------------------------------------------------------------------
    // Structured tables: person_names, person_facts_v2, person_external_ids
    // This is the canonical path for FamilySearch.
    // -----------------------------------------------------------------------
    persist_domain_tables(&*tx, &persisted_person_id, &person.raw)?;

    counts.relationships =
        persist_relationships(&*tx, person_id, &persisted_person_id, relations, &now)?;

    counts.notes = persist_notes(&*tx, person_id, &persisted_person_id, notes, &now)?;

    counts.sources = persist_sources(&*tx, person_id, &persisted_person_id, sources, &now)?;

    counts.memories = persist_memories(&*tx, person_id, &persisted_person_id, memories, &now)?;

    let (media_count, has_portrait) =
        persist_media_items(&*tx, person_id, &persisted_person_id, &person.raw, sources, memories, &now)?;
    counts.media = media_count;

    tx.execute(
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

    tx.execute(
        "
        INSERT INTO metadata(key, value)
        VALUES('last_sync_at', ?1)
        ON CONFLICT(key) DO UPDATE SET value = excluded.value
        ",
        params![db::events::utc_now()],
    )
    .context("upsert metadata.last_sync_at")?;

    tx.commit().context("commit import transaction")?;
    Ok(counts)
}


pub(crate) fn relation_entries(index: &RelationIndex) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if let Some(father) = index.father.clone() {
        out.push(("father", father));
    }
    if let Some(mother) = index.mother.clone() {
        out.push(("mother", mother));
    }
    for spouse in &index.spouses {
        out.push(("spouses", spouse.clone()));
    }
    for child in &index.children {
        out.push(("children", child.clone()));
    }
    out
}

pub(crate) fn extract_title(value: &Value) -> Option<String> {
    value
        .get("titles")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|title| title.get("value"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn extract_citation(value: &Value) -> Option<String> {
    value
        .get("citations")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|citation| citation.get("value"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

fn read_string(value: &Value, pointer: &str) -> Option<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn send_line(progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>, line: impl Into<String>) {
    let _ = progress_tx.send(SyncProgressEvent::Line(line.into()));
}

pub(crate) fn send_progress(
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    completed: u32,
    total: u32,
    detail: String,
) {
    let _ = progress_tx.send(SyncProgressEvent::Progress {
        completed,
        total,
        detail,
    });
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_familysearch_media_items_extracts_portrait_sources_and_memories() -> Result<()> {
        let person_raw = serde_json::json!({
            "id": "P-001",
            "links": {
                "portrait": {
                    "href": "https://example.org/portrait.jpg"
                }
            }
        });
        let sources = vec![SourceData {
            source_key: Some("S-001".to_string()),
            raw: serde_json::json!({
                "id": "S-001",
                "titles": [{ "value": "Source Doc" }],
                "links": {
                    "description": { "href": "https://example.org/source.pdf" }
                }
            }),
        }];
        let memories = vec![MemoryData {
            memory_key: Some("M-001".to_string()),
            raw: serde_json::json!({
                "id": "M-001",
                "title": "Memory Image",
                "links": {
                    "image": { "href": "https://example.org/memory.png" }
                }
            }),
        }];

        let media = collect_familysearch_media_items("P-001", &person_raw, &sources, &memories)?;
        assert!(
            media.iter().any(|item| item.media_role == "portrait"),
            "expected portrait media entry"
        );
        assert!(
            media
                .iter()
                .any(|item| item.media_role == "source_document"),
            "expected source document media entry"
        );
        assert!(
            media.iter().any(|item| item.media_role == "memory_image"),
            "expected memory image media entry"
        );

        Ok(())
    }

    #[test]
    fn persist_person_bundle_writes_fs_media_without_deleting_non_fs_media() -> Result<()> {
        let temp = tempfile::tempdir().context("create temp dir")?;
        let db_path = temp.path().join("familybook.sqlite");
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;

        let now = db::events::utc_now();
        conn.execute(
            "
            INSERT INTO sync_runs(started_at, status, root_person_id, generations, base_url)
            VALUES(?1, 'running', 'P-001', 0, 'https://api.familysearch.org')
            ",
            params![now],
        )
        .context("insert sync run for test")?;
        let run_id = conn.last_insert_rowid();

        conn.execute(
            "
            INSERT INTO persons(person_id, raw_json, updated_at)
            VALUES('P-001', '{}', ?1)
            ",
            params![db::events::utc_now()],
        )
        .context("insert stub person for test media")?;
        conn.execute(
            "
            INSERT INTO media_items(
                media_key, person_id, media_role, title, remote_url, local_path,
                mime_type, bytes_size, sha256, status, raw_json, memory_key, source_key, updated_at
            )
            VALUES(
                'gedcom:P-001:legacy', 'P-001', 'image', 'Legacy', NULL, '/tmp/legacy.jpg',
                'image/jpeg', NULL, NULL, 'indexed', '{}', NULL, NULL, ?1
            )
            ",
            params![db::events::utc_now()],
        )
        .context("insert pre-existing non-fs media")?;
        drop(conn);

        let person = PersonData {
            person_id: "P-001".to_string(),
            raw: serde_json::json!({
                "id": "P-001",
                "display": {
                    "name": "Test Person"
                },
                "links": {
                    "portrait": {
                        "href": "https://example.org/portrait.jpg"
                    }
                }
            }),
        };
        let relations = CachedRelations {
            payload: serde_json::json!({}),
            index: RelationIndex::default(),
        };
        let sources = vec![SourceData {
            source_key: Some("S-1".to_string()),
            raw: serde_json::json!({
                "id": "S-1",
                "titles": [{ "value": "Source PDF" }],
                "links": {
                    "description": { "href": "https://example.org/source.pdf" }
                }
            }),
        }];
        let memories = vec![MemoryData {
            memory_key: Some("M-1".to_string()),
            raw: serde_json::json!({
                "id": "M-1",
                "title": "Memory Image",
                "links": {
                    "image": { "href": "https://example.org/memory.jpg" }
                }
            }),
        }];

        let counts = persist_person_bundle(
            &db_path,
            run_id,
            "P-001",
            &person,
            &relations,
            &[],
            &sources,
            &memories,
        )?;
        assert!(
            counts.media >= 3,
            "expected portrait + source + memory media"
        );

        let conn = db::open_connection(&db_path)?;
        let fs_media_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM media_items WHERE person_id = 'P-001' AND media_key LIKE 'fs:%'",
            [],
            |row| row.get(0),
        )?;
        assert!(fs_media_count >= 3, "expected familysearch media rows");

        let legacy_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM media_items WHERE media_key = 'gedcom:P-001:legacy'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(legacy_exists, 1, "non-fs media should remain untouched");

        let portrait_sync_value: Option<String> = conn.query_row(
            "SELECT last_portrait_at FROM person_sync_state WHERE person_id = 'P-001'",
            [],
            |row| row.get(0),
        )?;
        assert!(
            portrait_sync_value
                .as_deref()
                .map(str::trim)
                .is_some_and(|value| !value.is_empty()),
            "last_portrait_at should be set when portrait media is present"
        );

        Ok(())
    }

    #[test]
    fn persist_person_bundle_writes_structured_facts_and_clears_legacy_ones() -> Result<()> {
        let temp = tempfile::tempdir().context("create temp dir")?;
        let db_path = temp.path().join("familybook.sqlite");
        let mut conn = db::open_connection(&db_path)?;
        db::ensure_schema(&mut conn)?;

        let now = db::events::utc_now();
        conn.execute(
            "
            INSERT INTO sync_runs(started_at, status, root_person_id, generations, base_url)
            VALUES(?1, 'running', 'P-001', 0, 'https://api.familysearch.org')
            ",
            params![now],
        )
        .context("insert sync run for structured facts test")?;
        let run_id = conn.last_insert_rowid();

        conn.execute(
            "
            INSERT INTO persons(person_id, raw_json, updated_at)
            VALUES('P-001', '{}', ?1)
            ",
            params![db::events::utc_now()],
        )
        .context("insert stub person for structured facts test")?;
        conn.execute(
            "
            INSERT INTO person_facts(person_id, seq, fact_type, date_original, place_original, value_json, updated_at)
            VALUES('P-001', 0, 'Birth', '1900', 'Legacy Place', '{}', ?1)
            ",
            params![db::events::utc_now()],
        )
        .context("insert legacy person fact for structured facts test")?;
        drop(conn);

        let person = PersonData {
            person_id: "P-001".to_string(),
            raw: serde_json::json!({
                "id": "P-001",
                "display": {
                    "name": "Test Person",
                    "birthDate": "1900",
                    "birthPlace": "Structured Place"
                },
                "gender": {
                    "type": "http://gedcomx.org/Male"
                },
                "names": [{
                    "preferred": true,
                    "nameForms": [{
                        "fullText": "Test Person",
                        "parts": [
                            { "type": "http://gedcomx.org/Given", "value": "Test" },
                            { "type": "http://gedcomx.org/Surname", "value": "Person" }
                        ]
                    }]
                }],
                "facts": [{
                    "type": "http://gedcomx.org/Birth",
                    "date": { "original": "1900" },
                    "place": { "original": "Structured Place" }
                }]
            }),
        };
        let relations = CachedRelations {
            payload: serde_json::json!({}),
            index: RelationIndex::default(),
        };

        persist_person_bundle(
            &db_path,
            run_id,
            "P-001",
            &person,
            &relations,
            &[],
            &[],
            &[],
        )?;

        let conn = db::open_connection(&db_path)?;
        let legacy_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM person_facts WHERE person_id = 'P-001'",
            [],
            |row| row.get(0),
        )?;
        let structured_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM person_facts_v2 WHERE person_id = 'P-001'",
            [],
            |row| row.get(0),
        )?;
        let structured_place: Option<String> = conn.query_row(
            "SELECT place_original FROM person_facts_v2 WHERE person_id = 'P-001' AND fact_type = 'birth' LIMIT 1",
            [],
            |row| row.get(0),
        )?;

        assert_eq!(
            legacy_count, 0,
            "legacy facts should be cleared on FS import"
        );
        assert_eq!(structured_count, 1, "structured facts should be written");
        assert_eq!(structured_place.as_deref(), Some("Structured Place"));

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Persistence in v2 domain tables
// ---------------------------------------------------------------------------

/// Populates `person_names`, `person_facts_v2`, and `person_external_ids` from
/// raw FamilySearch JSON. Called inside `persist_person_bundle`
/// as the canonical path for structured persistence.
///
/// Uses DELETE + re-insert to be idempotent during resync.
fn persist_domain_tables(tx: &rusqlite::Connection, person_id: &str, raw: &Value) -> Result<()> {
    use crate::db::{external_ids, person_facts_v2, person_names};
    use crate::sync::fs_mapper;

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
