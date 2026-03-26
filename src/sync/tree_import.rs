use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use rusqlite::params;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::db;
use crate::sync::familysearch::{MemoryData, NoteData, PersonData, SourceData};
use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;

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
struct PersistMediaItem {
    media_key: String,
    media_role: String,
    title: Option<String>,
    remote_url: Option<String>,
    mime_type: Option<String>,
    status: String,
    raw_json: String,
    memory_key: Option<String>,
    source_key: Option<String>,
}

#[derive(Debug, Clone)]
struct CachedRelations {
    payload: Value,
    index: RelationIndex,
}

#[derive(Debug, Clone, Default)]
struct RelationIndex {
    father: Option<String>,
    mother: Option<String>,
    spouses: Vec<String>,
    children: Vec<String>,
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
        return Err(anyhow!("Person ID raiz obligatorio para importar"));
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
            "Importacion FamilySearch iniciada (run #{run_id}) · raiz={} · ancestros={} · laterales={} · descendientes={}",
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
                    "{} persona(s) con error en importacion",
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
                send_line(&progress_tx, "Importacion cancelada por usuario");
            } else {
                send_line(
                    &progress_tx,
                    format!(
                        "Importacion finalizada: {} importadas, {} con error",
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
        format!("Validando persona raiz {} en FamilySearch...", root_id),
    );

    let root_person = client
        .get_person(&root_id)
        .await
        .with_context(|| format!("No se pudo obtener la persona raiz {root_id} de FamilySearch"))?;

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
            "Persona raiz confirmada: {} · {} · {} · {}",
            actual_root_id, root_name, root_gender, root_lifespan
        ),
    );

    if actual_root_id != root_id {
        send_line(
            progress_tx,
            format!(
                "⚠ ADVERTENCIA: ID solicitado={} difiere del ID real={}. FamilySearch pudo haber redireccionado (persona fusionada). Usando ID real.",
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
                        format!("No se pudieron leer relaciones (ancestros) de {person_id}: {err}"),
                    );
                    continue;
                }
            };

            send_line(
                progress_tx,
                format!(
                    "  [{}/ancestros] {} → padre={}, madre={}, hijos={}, conyuges={}",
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
                            "No se pudieron leer relaciones (descendientes) de {person_id}: {err}"
                        ),
                    );
                    continue;
                }
            };

            send_line(
                progress_tx,
                format!(
                    "  [{}/descendientes] {} → padre={}, madre={}, hijos={}, conyuges={}",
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
                        format!("No se pudieron leer relaciones (laterales) de {person_id}: {err}"),
                    );
                    continue;
                }
            };

            send_line(
                progress_tx,
                format!(
                    "  [{}/laterales] {} → padre={}, madre={}, hijos={}, conyuges={}",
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
        format!("Personas objetivo para importacion: {total}"),
    );
    send_progress(
        progress_tx,
        0,
        total,
        "Preparando descarga de perfiles".to_string(),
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
            format!("Descargando persona {person_id}"),
        );

        let person = match client.get_person(person_id).await {
            Ok(value) => value,
            Err(err) => {
                summary.failed = summary.failed.saturating_add(1);
                send_line(
                    progress_tx,
                    format!("Error descargando persona {person_id}: {err}"),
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
                        "✓ {person_id} · {imported_name} importada (rels={}, notas={}, fuentes={}, recuerdos={}, media={})",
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
                    format!("Error guardando persona {person_id}: {err}"),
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

#[allow(clippy::needless_pass_by_value)]
fn add_discovered_person(
    target_ids: &mut Vec<String>,
    target_set: &mut HashSet<String>,
    person_id: String,
) {
    let normalized = person_id.trim().to_uppercase();
    if normalized.is_empty() {
        return;
    }
    if target_set.insert(normalized.clone()) {
        target_ids.push(normalized);
    }
}

async fn get_or_fetch_relations(
    client: &dyn PersonDataProvider,
    person_id: &str,
    cache: &mut HashMap<String, CachedRelations>,
) -> Result<CachedRelations> {
    if let Some(existing) = cache.get(person_id) {
        return Ok(existing.clone());
    }

    let payload = client.get_person_relationships_payload(person_id).await?;
    let index = parse_relation_index(&payload, person_id);
    let cached = CachedRelations { payload, index };
    cache.insert(person_id.to_string(), cached.clone());
    Ok(cached)
}

fn relation_neighbors(index: &RelationIndex) -> Vec<String> {
    let mut out = Vec::new();
    push_unique_relation(&mut out, index.father.clone());
    push_unique_relation(&mut out, index.mother.clone());
    for spouse in &index.spouses {
        push_unique_relation(&mut out, Some(spouse.clone()));
    }
    for child in &index.children {
        push_unique_relation(&mut out, Some(child.clone()));
    }
    out
}

fn push_unique_relation(target: &mut Vec<String>, value: Option<String>) {
    let Some(value) = value else { return };
    if value.trim().is_empty() {
        return;
    }
    if !target.iter().any(|current| current == &value) {
        target.push(value);
    }
}

fn parse_relation_index(payload: &Value, person_id: &str) -> RelationIndex {
    let mut index = RelationIndex::default();
    let person_id_upper = person_id.trim().to_uppercase();
    let person_id = person_id_upper.as_str();

    if let Some(items) = payload
        .get("childAndParentsRelationships")
        .and_then(Value::as_array)
    {
        for item in items {
            let child_id = resource_id(item, "child");
            let father_id = resource_id(item, "father").or_else(|| resource_id(item, "parent1"));
            let mother_id = resource_id(item, "mother").or_else(|| resource_id(item, "parent2"));

            if child_id.as_deref() == Some(person_id) {
                if let Some(father) = father_id.clone() {
                    index.father = Some(father);
                }
                if let Some(mother) = mother_id.clone() {
                    index.mother = Some(mother);
                }
            }

            if father_id.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.children, child_id.clone());
            }
            if mother_id.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.children, child_id.clone());
            }
        }
    }

    if let Some(items) = payload.get("coupleRelationships").and_then(Value::as_array) {
        for item in items {
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");
            if person1.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.spouses, person2.clone());
            }
            if person2.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.spouses, person1.clone());
            }
        }
    }

    if let Some(items) = payload
        .get("parentChildRelationships")
        .and_then(Value::as_array)
    {
        for item in items {
            let parent = resource_id(item, "parent");
            let child = resource_id(item, "child");

            if parent.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.children, child.clone());
            }
            if child.as_deref() == Some(person_id) {
                assign_parent_candidate(&mut index, parent);
            }
        }
    }

    if let Some(items) = payload.get("relationships").and_then(Value::as_array) {
        for item in items {
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");
            let relation_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase();

            let (Some(person1), Some(person2)) = (person1, person2) else {
                continue;
            };

            if relation_type.ends_with("parentchild") {
                if person1 == person_id {
                    push_unique_relation(&mut index.children, Some(person2.clone()));
                }
                if person2 == person_id {
                    assign_parent_candidate(&mut index, Some(person1.clone()));
                }
                continue;
            }

            if person1 == person_id {
                push_unique_relation(&mut index.spouses, Some(person2.clone()));
            }
            if person2 == person_id {
                push_unique_relation(&mut index.spouses, Some(person1.clone()));
            }
        }
    }

    index
}

fn assign_parent_candidate(index: &mut RelationIndex, parent: Option<String>) {
    let Some(parent_id) = parent else {
        return;
    };
    if parent_id.trim().is_empty() {
        return;
    }
    if index.father.as_deref() == Some(parent_id.as_str())
        || index.mother.as_deref() == Some(parent_id.as_str())
    {
        return;
    }

    if index.father.is_none() {
        index.father = Some(parent_id);
    } else if index.mother.is_none() {
        index.mother = Some(parent_id);
    }
}

fn resource_id(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(|value| value.get("resourceId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|s| s.to_uppercase())
}

fn build_fs_rel_id_lookup(person_id: &str, payload: &Value) -> HashMap<(String, String), String> {
    let mut lookup = HashMap::new();
    let person_id = person_id.trim().to_uppercase();
    let person_id = person_id.as_str();

    if let Some(items) = payload
        .get("childAndParentsRelationships")
        .and_then(Value::as_array)
    {
        for item in items {
            let rel_id = item
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let Some(rel_id) = rel_id else { continue };

            let child_id = resource_id(item, "child");
            let father_id = resource_id(item, "father").or_else(|| resource_id(item, "parent1"));
            let mother_id = resource_id(item, "mother").or_else(|| resource_id(item, "parent2"));

            if child_id.as_deref() == Some(person_id) {
                if let Some(father) = father_id.clone() {
                    lookup.insert((father, "father".to_string()), rel_id.clone());
                }
                if let Some(mother) = mother_id.clone() {
                    lookup.insert((mother, "mother".to_string()), rel_id.clone());
                }
            }

            if father_id.as_deref() == Some(person_id)
                && let Some(child) = child_id.clone()
            {
                lookup.insert((child, "children".to_string()), rel_id.clone());
            }
            if mother_id.as_deref() == Some(person_id)
                && let Some(child) = child_id.clone()
            {
                lookup.insert((child, "children".to_string()), rel_id.clone());
            }
        }
    }

    if let Some(items) = payload.get("coupleRelationships").and_then(Value::as_array) {
        for item in items {
            let rel_id = item
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let Some(rel_id) = rel_id else { continue };
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");

            if person1.as_deref() == Some(person_id)
                && let Some(p2) = person2.clone()
            {
                lookup.insert((p2, "spouses".to_string()), rel_id.clone());
            }
            if person2.as_deref() == Some(person_id)
                && let Some(p1) = person1.clone()
            {
                lookup.insert((p1, "spouses".to_string()), rel_id.clone());
            }
        }
    }

    if let Some(items) = payload.get("relationships").and_then(Value::as_array) {
        for item in items {
            let rel_id = item
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let Some(rel_id) = rel_id else { continue };
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");
            let relation_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase();

            let (Some(person1), Some(person2)) = (person1, person2) else {
                continue;
            };

            if relation_type.ends_with("parentchild") {
                if person1 == person_id {
                    lookup.insert((person2, "children".to_string()), rel_id.clone());
                }
            } else {
                if person1 == person_id {
                    lookup.insert((person2.clone(), "spouses".to_string()), rel_id.clone());
                }
                if person2 == person_id {
                    lookup.insert((person1.clone(), "spouses".to_string()), rel_id.clone());
                }
            }
        }
    }

    lookup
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
        anyhow::bail!("person_id vacío al persistir sync incremental");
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
    // Tablas estructuradas: person_names, person_facts_v2, person_external_ids
    // Este es el camino canónico para FamilySearch.
    // -----------------------------------------------------------------------
    persist_domain_tables(&*tx, &persisted_person_id, &person.raw)?;

    tx.execute(
        "DELETE FROM relationships WHERE person_id = ?1",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete relationships for {person_id}"))?;

    let fs_rel_id_lookup = build_fs_rel_id_lookup(person_id, &relations.payload);
    let value_json =
        serde_json::to_string(&relations.payload).context("serialize relationships payload")?;
    let mut seen_relationships = HashSet::<(String, String)>::new();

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
                &persisted_person_id,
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
        counts.relationships += 1;
    }

    tx.execute(
        "DELETE FROM person_notes WHERE person_id = ?1",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete notes for {person_id}"))?;
    let mut seen_note_keys = HashSet::new();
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
                &persisted_person_id,
                note_key,
                subject,
                text_value,
                raw_json,
                now
            ],
        )
        .with_context(|| format!("insert note for {person_id}"))?;
        counts.notes += 1;
    }

    tx.execute(
        "DELETE FROM person_sources WHERE person_id = ?1",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete sources for {person_id}"))?;
    let mut seen_source_keys = HashSet::new();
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
                &persisted_person_id,
                source_key,
                title,
                citation,
                raw_json,
                now
            ],
        )
        .with_context(|| format!("insert source for {person_id}"))?;
        counts.sources += 1;
    }

    tx.execute(
        "DELETE FROM person_memories WHERE person_id = ?1",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete memories for {person_id}"))?;
    let mut seen_memory_keys = HashSet::new();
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
                &persisted_person_id,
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
        counts.memories += 1;
    }

    let media_items =
        collect_familysearch_media_items(&persisted_person_id, &person.raw, sources, memories)?;
    tx.execute(
        "DELETE FROM media_items WHERE person_id = ?1 AND media_key LIKE 'fs:%' AND (status IS NULL OR status != 'downloaded')",
        params![&persisted_person_id],
    )
    .with_context(|| format!("delete familysearch media for {person_id}"))?;

    let mut has_portrait = false;
    let mut seen_media_keys = HashSet::<String>::new();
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
                &persisted_person_id,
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
        counts.media += 1;
    }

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

#[derive(Debug, Clone)]
struct CollectedMediaLink {
    relation: String,
    href: String,
}

#[allow(clippy::too_many_lines)]
fn collect_familysearch_media_items(
    person_id: &str,
    person_raw: &Value,
    sources: &[SourceData],
    memories: &[MemoryData],
) -> Result<Vec<PersistMediaItem>> {
    let mut items = Vec::<PersistMediaItem>::new();

    if let Some(portrait_url) = person_raw
        .get("links")
        .and_then(|value| value.get("portrait"))
        .and_then(|value| value.get("href"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let media_key = format!("fs:portrait:{person_id}");
        items.push(PersistMediaItem {
            media_key,
            media_role: "portrait".to_string(),
            title: Some("Portrait".to_string()),
            remote_url: Some(portrait_url.to_string()),
            mime_type: infer_mime_type_from_url(portrait_url),
            status: "indexed".to_string(),
            raw_json: serde_json::to_string(&serde_json::json!({
                "source": "familysearch",
                "kind": "portrait",
                "url": portrait_url,
            }))
            .context("serialize portrait media payload")?,
            memory_key: None,
            source_key: None,
        });
    }

    for (idx, source) in sources.iter().enumerate() {
        let source_key = source
            .source_key
            .clone()
            .unwrap_or_else(|| format!("source:{idx}"));
        let source_title = extract_title(&source.raw);

        let mut links = collect_media_links(&source.raw);
        if let Some(description_url) = source
            .raw
            .get("links")
            .and_then(|value| value.get("description"))
            .and_then(|value| value.get("href"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            links.push(CollectedMediaLink {
                relation: "description".to_string(),
                href: description_url.to_string(),
            });
        }
        if let Some(about_url) = source
            .raw
            .get("about")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            links.push(CollectedMediaLink {
                relation: "about".to_string(),
                href: about_url.to_string(),
            });
        }

        for link in links {
            if !is_supported_media_url(&link.href) {
                continue;
            }
            let media_key = format!(
                "fs:source:{person_id}:{}:{}",
                normalized_media_token(&source_key),
                short_hash(&link.href)
            );
            let media_role = infer_familysearch_role("source", &link.relation, &link.href);
            items.push(PersistMediaItem {
                media_key,
                media_role,
                title: source_title.clone(),
                remote_url: Some(link.href.clone()),
                mime_type: infer_mime_type_from_url(&link.href),
                status: "indexed".to_string(),
                raw_json: serde_json::to_string(&serde_json::json!({
                    "source": "familysearch",
                    "kind": "source",
                    "source_key": source_key,
                    "relation": link.relation,
                    "href": link.href,
                    "raw": &source.raw,
                }))
                .context("serialize source media payload")?,
                memory_key: None,
                source_key: Some(source_key.clone()),
            });
        }
    }

    for (idx, memory) in memories.iter().enumerate() {
        let memory_key = memory
            .memory_key
            .clone()
            .unwrap_or_else(|| format!("memory:{idx}"));
        let memory_title = extract_title(&memory.raw).or_else(|| {
            memory
                .raw
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
        });

        let mut links = collect_media_links(&memory.raw);
        if let Some(about_url) = memory
            .raw
            .get("about")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            links.push(CollectedMediaLink {
                relation: "about".to_string(),
                href: about_url.to_string(),
            });
        }

        for link in links {
            if !is_supported_media_url(&link.href) {
                continue;
            }
            let media_key = format!(
                "fs:memory:{person_id}:{}:{}",
                normalized_media_token(&memory_key),
                short_hash(&link.href)
            );
            let media_role = infer_familysearch_role("memory", &link.relation, &link.href);
            items.push(PersistMediaItem {
                media_key,
                media_role,
                title: memory_title.clone(),
                remote_url: Some(link.href.clone()),
                mime_type: infer_mime_type_from_url(&link.href),
                status: "indexed".to_string(),
                raw_json: serde_json::to_string(&serde_json::json!({
                    "source": "familysearch",
                    "kind": "memory",
                    "memory_key": memory_key,
                    "relation": link.relation,
                    "href": link.href,
                    "raw": &memory.raw,
                }))
                .context("serialize memory media payload")?,
                memory_key: Some(memory_key.clone()),
                source_key: None,
            });
        }
    }

    Ok(items)
}

fn collect_media_links(value: &Value) -> Vec<CollectedMediaLink> {
    fn walk(node: &Value, out: &mut Vec<CollectedMediaLink>) {
        match node {
            Value::Object(map) => {
                if let Some(Value::Object(links)) = map.get("links") {
                    for (relation, payload) in links {
                        let Some(href) = payload
                            .get("href")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|value| !value.is_empty())
                        else {
                            continue;
                        };

                        if is_media_relation(relation) || url_looks_like_media(href) {
                            out.push(CollectedMediaLink {
                                relation: relation.to_ascii_lowercase(),
                                href: href.to_string(),
                            });
                        }
                    }
                }
                for child in map.values() {
                    walk(child, out);
                }
            }
            Value::Array(items) => {
                for child in items {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    walk(value, &mut out);
    out
}

fn is_media_relation(relation: &str) -> bool {
    let rel = relation.to_ascii_lowercase();
    [
        "artifact",
        "image",
        "document",
        "download",
        "file",
        "text",
        "image-thumbnail",
        "image-icon",
        "thumbnail",
        "icon",
        "preview",
        "original",
        "audio",
        "video",
        "description",
    ]
    .iter()
    .any(|hint| rel.contains(hint))
}

fn is_supported_media_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

fn infer_familysearch_role(scope: &str, relation: &str, url: &str) -> String {
    let rel = relation.to_ascii_lowercase();
    let url_lower = url.to_ascii_lowercase();

    let kind = if rel.contains("image")
        || rel.contains("thumbnail")
        || rel.contains("icon")
        || has_any_suffix(
            &url_lower,
            &[
                ".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp", ".tif", ".tiff",
            ],
        ) {
        "image"
    } else if rel.contains("audio")
        || has_any_suffix(
            &url_lower,
            &[".mp3", ".wav", ".m4a", ".ogg", ".flac", ".aac"],
        )
    {
        "audio"
    } else if rel.contains("video")
        || has_any_suffix(&url_lower, &[".mp4", ".mov", ".avi", ".mkv", ".webm"])
    {
        "video"
    } else if rel.contains("document")
        || rel.contains("file")
        || rel.contains("download")
        || rel.contains("artifact")
        || rel.contains("description")
        || rel.contains("text")
        || has_any_suffix(
            &url_lower,
            &[
                ".pdf", ".txt", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".html", ".htm",
                ".xml", ".json",
            ],
        )
    {
        "document"
    } else {
        "attachment"
    };

    format!("{scope}_{kind}")
}

fn infer_mime_type_from_url(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if has_any_suffix(&lower, &[".jpg", ".jpeg"]) {
        Some("image/jpeg".to_string())
    } else if has_any_suffix(&lower, &[".png"]) {
        Some("image/png".to_string())
    } else if has_any_suffix(&lower, &[".gif"]) {
        Some("image/gif".to_string())
    } else if has_any_suffix(&lower, &[".webp"]) {
        Some("image/webp".to_string())
    } else if has_any_suffix(&lower, &[".pdf"]) {
        Some("application/pdf".to_string())
    } else if has_any_suffix(&lower, &[".txt"]) {
        Some("text/plain".to_string())
    } else if has_any_suffix(&lower, &[".json"]) {
        Some("application/json".to_string())
    } else if has_any_suffix(&lower, &[".xml"]) {
        Some("application/xml".to_string())
    } else if has_any_suffix(&lower, &[".mp3"]) {
        Some("audio/mpeg".to_string())
    } else if has_any_suffix(&lower, &[".wav"]) {
        Some("audio/wav".to_string())
    } else if has_any_suffix(&lower, &[".ogg"]) {
        Some("audio/ogg".to_string())
    } else if has_any_suffix(&lower, &[".mp4"]) {
        Some("video/mp4".to_string())
    } else if has_any_suffix(&lower, &[".webm"]) {
        Some("video/webm".to_string())
    } else {
        None
    }
}

fn normalized_media_token(value: &str) -> String {
    let mut compact = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            compact.push(ch.to_ascii_lowercase());
        } else {
            compact.push('_');
        }
    }

    let collapsed = compact
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if collapsed.is_empty() {
        short_hash(value)
    } else {
        collapsed
    }
}

fn short_hash(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    let mut out = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn url_looks_like_media(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    has_any_suffix(
        &lower,
        &[
            ".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp", ".tif", ".tiff", ".pdf", ".txt",
            ".json", ".xml", ".mp3", ".wav", ".ogg", ".flac", ".aac", ".mp4", ".mov", ".avi",
            ".mkv", ".webm", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx",
        ],
    )
}

fn has_any_suffix(value: &str, suffixes: &[&str]) -> bool {
    let base = value
        .split('?')
        .next()
        .unwrap_or(value)
        .split('#')
        .next()
        .unwrap_or(value);
    suffixes.iter().any(|suffix| base.ends_with(suffix))
}

fn relation_entries(index: &RelationIndex) -> Vec<(&'static str, String)> {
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

fn extract_title(value: &Value) -> Option<String> {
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

fn extract_citation(value: &Value) -> Option<String> {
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

fn send_line(progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>, line: impl Into<String>) {
    let _ = progress_tx.send(SyncProgressEvent::Line(line.into()));
}

fn send_progress(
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

/// Download all pending image media (portraits + memory images) for the given persons.
/// - Portraits go to `assets_path/portraits/portrait_{person_id}.{ext}`
/// - Memory images go to `assets_path/media/{safe_media_key}.{ext}`
pub async fn download_pending_portraits(
    client: &dyn PersonDataProvider,
    db_path: &Path,
    assets_path: &Path,
    person_ids: &[String],
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: &CancellationToken,
) {
    // Ensure output directories exist
    let portraits_dir = assets_path.join("portraits");
    let media_dir = assets_path.join("media");
    for dir in [&portraits_dir, &media_dir] {
        if let Err(err) = std::fs::create_dir_all(dir) {
            send_line(
                progress_tx,
                format!("No se pudo crear directorio {}: {err}", dir.display()),
            );
            return;
        }
    }

    // Collect media items that need downloading (portraits + image memories)
    let db_path_owned = db_path.to_path_buf();
    let person_ids_owned = person_ids.to_vec();
    let query_result =
        tokio::task::spawn_blocking(move || -> Result<Vec<(String, String, String, String)>> {
            let conn = crate::db::open_connection(&db_path_owned)?;
            let mut all = Vec::new();
            for pid in &person_ids_owned {
                let mut stmt = conn.prepare(
                    "SELECT media_key, person_id, remote_url, media_role FROM media_items
                 WHERE person_id = ?1
                   AND status = 'indexed'
                   AND remote_url IS NOT NULL
                   AND local_path IS NULL",
                )?;
                let rows = stmt.query_map(rusqlite::params![pid], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })?;
                for row in rows {
                    all.push(row?);
                }
            }
            Ok(all)
        })
        .await;

    let items_to_download = match query_result {
        Ok(Ok(items)) => items,
        Ok(Err(err)) => {
            send_line(
                progress_tx,
                format!("Error consultando media pendiente: {err}"),
            );
            return;
        }
        Err(err) => {
            send_line(
                progress_tx,
                format!("Error consultando media pendiente (join): {err}"),
            );
            return;
        }
    };

    if items_to_download.is_empty() {
        return;
    }

    let portrait_count = items_to_download
        .iter()
        .filter(|(_, _, _, role)| role == "portrait")
        .count();
    let other_count = items_to_download.len() - portrait_count;
    send_line(
        progress_tx,
        format!(
            "Descargando media: {} retrato(s), {} archivo(s)...",
            portrait_count, other_count
        ),
    );

    for (media_key, person_id, remote_url, media_role) in &items_to_download {
        if cancellation.is_cancelled() {
            break;
        }

        let (bytes, content_type) = match client.fetch_bytes(remote_url).await {
            Ok(pair) => pair,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Error descargando {media_role} para {person_id}: {err}"),
                );
                let db_path_owned = db_path.to_path_buf();
                let media_key_owned = media_key.clone();
                let now = crate::db::events::utc_now();
                let _ = tokio::task::spawn_blocking(move || -> Result<()> {
                    let conn = crate::db::open_connection(&db_path_owned)?;
                    conn.execute(
                        "UPDATE media_items SET status = 'error', updated_at = ?1 WHERE media_key = ?2",
                        rusqlite::params![now, media_key_owned],
                    )?;
                    Ok(())
                }).await;
                continue;
            }
        };

        // Determine extension: prefer URL, fall back to Content-Type
        let ext = infer_extension_from_url(remote_url)
            .or_else(|| infer_extension_from_content_type(content_type.as_deref()))
            .unwrap_or_else(|| "jpg".to_string());

        let safe_person_id = person_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();

        let (local_path, filename) = if media_role == "portrait" {
            let filename = format!("portrait_{safe_person_id}.{ext}");
            (portraits_dir.join(&filename), filename)
        } else {
            let safe_key = short_hash(media_key);
            let filename = format!("{safe_person_id}_{safe_key}.{ext}");
            (media_dir.join(&filename), filename)
        };

        let local_path_str = local_path.to_string_lossy().to_string();

        if let Err(err) = std::fs::write(&local_path, &bytes) {
            send_line(progress_tx, format!("Error guardando {filename}: {err}"));
            continue;
        }

        let db_path_owned = db_path.to_path_buf();
        let media_key_owned = media_key.clone();
        let now = crate::db::events::utc_now();
        let _ = tokio::task::spawn_blocking(move || -> Result<()> {
            let conn = crate::db::open_connection(&db_path_owned)?;
            conn.execute(
                "UPDATE media_items SET local_path = ?1, status = 'downloaded', updated_at = ?2 WHERE media_key = ?3",
                rusqlite::params![local_path_str, now, media_key_owned],
            )?;
            Ok(())
        }).await;
    }
}

fn infer_extension_from_content_type(content_type: Option<&str>) -> Option<String> {
    let ct = content_type?.to_ascii_lowercase();
    match ct.as_str() {
        ct if ct.contains("jpeg") || ct.contains("jpg") => Some("jpg".to_string()),
        ct if ct.contains("png") => Some("png".to_string()),
        ct if ct.contains("gif") => Some("gif".to_string()),
        ct if ct.contains("webp") => Some("webp".to_string()),
        ct if ct.contains("bmp") => Some("bmp".to_string()),
        ct if ct.contains("tiff") => Some("tif".to_string()),
        ct if ct.contains("pdf") => Some("pdf".to_string()),
        ct if ct.contains("msword") => Some("doc".to_string()),
        ct if ct.contains("officedocument.wordprocessingml") => Some("docx".to_string()),
        ct if ct.contains("officedocument.spreadsheetml") => Some("xlsx".to_string()),
        ct if ct.contains("officedocument.presentationml") => Some("pptx".to_string()),
        ct if ct.contains("excel") => Some("xls".to_string()),
        ct if ct.contains("powerpoint") => Some("ppt".to_string()),
        ct if ct.contains("text/plain") => Some("txt".to_string()),
        ct if ct.contains("json") => Some("json".to_string()),
        ct if ct.contains("xml") => Some("xml".to_string()),
        ct if ct.contains("mpeg") || ct.contains("mp3") => Some("mp3".to_string()),
        ct if ct.contains("wav") => Some("wav".to_string()),
        ct if ct.contains("ogg") => Some("ogg".to_string()),
        ct if ct.contains("aac") => Some("aac".to_string()),
        ct if ct.contains("flac") => Some("flac".to_string()),
        ct if ct.contains("mp4") => Some("mp4".to_string()),
        ct if ct.contains("webm") => Some("webm".to_string()),
        ct if ct.contains("quicktime") => Some("mov".to_string()),
        ct if ct.contains("x-msvideo") => Some("avi".to_string()),
        ct if ct.contains("x-matroska") => Some("mkv".to_string()),
        _ => None,
    }
}

fn infer_extension_from_url(url: &str) -> Option<String> {
    let base = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url);
    let lower = base.to_ascii_lowercase();
    if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Some("jpg".to_string())
    } else if lower.ends_with(".png") {
        Some("png".to_string())
    } else if lower.ends_with(".gif") {
        Some("gif".to_string())
    } else if lower.ends_with(".webp") {
        Some("webp".to_string())
    } else if lower.ends_with(".bmp") {
        Some("bmp".to_string())
    } else if lower.ends_with(".tif") || lower.ends_with(".tiff") {
        Some("tif".to_string())
    } else if lower.ends_with(".pdf") {
        Some("pdf".to_string())
    } else if lower.ends_with(".txt") {
        Some("txt".to_string())
    } else if lower.ends_with(".json") {
        Some("json".to_string())
    } else if lower.ends_with(".xml") {
        Some("xml".to_string())
    } else if lower.ends_with(".doc") {
        Some("doc".to_string())
    } else if lower.ends_with(".docx") {
        Some("docx".to_string())
    } else if lower.ends_with(".xls") {
        Some("xls".to_string())
    } else if lower.ends_with(".xlsx") {
        Some("xlsx".to_string())
    } else if lower.ends_with(".ppt") {
        Some("ppt".to_string())
    } else if lower.ends_with(".pptx") {
        Some("pptx".to_string())
    } else if lower.ends_with(".mp3") {
        Some("mp3".to_string())
    } else if lower.ends_with(".wav") {
        Some("wav".to_string())
    } else if lower.ends_with(".ogg") {
        Some("ogg".to_string())
    } else if lower.ends_with(".aac") {
        Some("aac".to_string())
    } else if lower.ends_with(".flac") {
        Some("flac".to_string())
    } else if lower.ends_with(".mp4") {
        Some("mp4".to_string())
    } else if lower.ends_with(".webm") {
        Some("webm".to_string())
    } else if lower.ends_with(".mov") {
        Some("mov".to_string())
    } else if lower.ends_with(".avi") {
        Some("avi".to_string())
    } else if lower.ends_with(".mkv") {
        Some("mkv".to_string())
    } else {
        None
    }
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
// Persistencia en tablas de dominio v2
// ---------------------------------------------------------------------------

/// Rellena `person_names`, `person_facts_v2` y `person_external_ids` a partir
/// del JSON crudo de FamilySearch. Se llama dentro de `persist_person_bundle`
/// como camino canónico de persistencia estructurada.
///
/// Usa DELETE + re-insert para ser idempotente con resync.
fn persist_domain_tables(tx: &rusqlite::Connection, person_id: &str, raw: &Value) -> Result<()> {
    use crate::db::{external_ids, person_facts_v2, person_names};
    use crate::sync::fs_mapper;

    let draft = fs_mapper::draft_from_fs_json(person_id, raw);

    // --- person_names: borrar y reinsertar ---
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
