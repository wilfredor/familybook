use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use serde_json::json;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::db;
use crate::sync::familysearch::{MemoryData, NoteData, PersonData, SourceData};
use crate::sync::provider::PersonDataProvider;

#[derive(Debug, Clone)]
struct SyncFetchBundle {
    snapshot: serde_json::Value,
    person: PersonData,
    relationships_payload: serde_json::Value,
    notes: Vec<NoteData>,
    sources: Vec<SourceData>,
    memories: Vec<MemoryData>,
}

const SYNC_QUEUE_BATCH_LIMIT: usize = 200;

#[derive(Debug, Clone)]
pub enum SyncProgressEvent {
    Line(String),
    Progress {
        completed: u32,
        total: u32,
        detail: String,
    },
    Done(u32),
    Failed(String),
}

trait SyncRepository: Send + Sync {
    fn start_sync_run(&self, started_at: &str) -> Result<i64>;
    fn reset_failed_entries(&self) -> Result<usize>;
    fn list_pending_person_ids(&self, limit: usize) -> Result<Vec<String>>;
    fn mark_queue_in_progress(&self, run_id: i64, person_id: &str) -> Result<()>;
    fn mark_queue_failed(&self, run_id: i64, person_id: &str, error: &str) -> Result<()>;
    fn mark_queue_cancelled_in_progress(&self, run_id: i64, person_id: &str) -> Result<()>;
    fn persist_bundle_and_snapshot(
        &self,
        run_id: i64,
        person_id: &str,
        bundle: SyncFetchBundle,
    ) -> Result<crate::db::import::PersistCounts>;
    fn finalize_sync_run(&self, run_id: i64, status: &str, synced_count: u32) -> Result<()>;
}

struct SqliteSyncRepository {
    db_path: PathBuf,
}

impl SqliteSyncRepository {
    fn new(db_path: PathBuf) -> Self {
        Self { db_path }
    }
}

impl SyncRepository for SqliteSyncRepository {
    fn start_sync_run(&self, started_at: &str) -> Result<i64> {
        let conn = db::open_connection(&self.db_path)?;
        db::sync::insert_sync_run(&conn, started_at, "running")
    }

    fn reset_failed_entries(&self) -> Result<usize> {
        let conn = db::open_connection(&self.db_path)?;
        db::sync::reset_failed_queue_entries(&conn)
    }

    fn list_pending_person_ids(&self, limit: usize) -> Result<Vec<String>> {
        let conn = db::open_connection(&self.db_path)?;
        db::sync::list_sync_queue(&conn, limit)
    }

    fn mark_queue_in_progress(&self, run_id: i64, person_id: &str) -> Result<()> {
        mark_queue_in_progress(&self.db_path, run_id, person_id)
    }

    fn mark_queue_failed(&self, run_id: i64, person_id: &str, error: &str) -> Result<()> {
        mark_queue_failed(&self.db_path, run_id, person_id, error)
    }

    fn mark_queue_cancelled_in_progress(&self, run_id: i64, person_id: &str) -> Result<()> {
        mark_queue_cancelled_in_progress(&self.db_path, run_id, person_id)
    }

    fn persist_bundle_and_snapshot(
        &self,
        run_id: i64,
        person_id: &str,
        bundle: SyncFetchBundle,
    ) -> Result<crate::db::import::PersistCounts> {
        let normalized_person_id = person_id.trim().to_uppercase();
        if normalized_person_id.is_empty() {
            anyhow::bail!("empty person_id in persist_bundle_and_snapshot");
        }

        use crate::sync::tree_import_helpers::parse_relation_index;
        let relations = crate::sync::tree_import::CachedRelations {
            payload: bundle.relationships_payload.clone(),
            index: parse_relation_index(&bundle.relationships_payload, &normalized_person_id),
        };

        let mut conn = db::open_connection(&self.db_path)?;
        // A single IMMEDIATE transaction covers person data + snapshot + queue status,
        // so the DB is never left in a half-persisted state if any step fails.
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .context("open atomic sync transaction")?;

        let stats = crate::db::import::persist_person_bundle_in_tx(
            &tx,
            run_id,
            &normalized_person_id,
            &bundle.person,
            &relations,
            &bundle.notes,
            &bundle.sources,
            &bundle.memories,
        )?;

        // Store snapshot payload and mark queue entry done inside the same transaction.
        let payload_json =
            serde_json::to_string(&bundle.snapshot).context("serialize sync snapshot")?;
        tx.execute(
            "UPDATE sync_queue SET payload_json = ?1, last_error = NULL
             WHERE run_id = ?2 AND person_id = ?3",
            rusqlite::params![payload_json, run_id, person_id],
        )
        .with_context(|| format!("update queue payload for person {person_id}"))?;

        let now = db::events::utc_now();
        tx.execute(
            "UPDATE sync_queue SET status = 'done', completed_at = ?1, last_error = NULL
             WHERE person_id = ?2 AND status IN ('pending', 'in_progress')",
            rusqlite::params![now, person_id],
        )
        .with_context(|| format!("mark sync_queue done for person {person_id}"))?;

        tx.commit().context("commit atomic sync transaction")?;
        Ok(stats)
    }

    fn finalize_sync_run(&self, run_id: i64, status: &str, synced_count: u32) -> Result<()> {
        let conn = db::open_connection(&self.db_path)?;
        let finished_at = db::events::utc_now();
        db::sync::update_sync_run(&conn, run_id, &finished_at, status, i64::from(synced_count))
    }
}

async fn run_repository_op<T, F>(
    repository: Arc<dyn SyncRepository>,
    context: &'static str,
    op: F,
) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&dyn SyncRepository) -> Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || op(repository.as_ref()))
        .await
        .with_context(|| format!("join {context}"))?
}

async fn fetch_sync_bundle(
    provider: &dyn PersonDataProvider,
    person_id: &str,
) -> Result<SyncFetchBundle> {
    // Person identity and relationships are required — fail hard if unavailable.
    let person = provider.get_person(person_id).await?;
    let relationships_payload = provider.get_person_relationships_payload(person_id).await?;

    // Notes, sources and memories are supplementary. Some API environments (e.g. beta) return
    // malformed or non-JSON responses for these endpoints. Treat failures as empty so the core
    // person data (name, relationships) is always persisted even when these calls fail.
    let notes = provider
        .get_person_notes(person_id)
        .await
        .unwrap_or_default();
    let sources = provider
        .get_person_sources(person_id)
        .await
        .unwrap_or_default();
    let memories = provider
        .get_person_memories(person_id)
        .await
        .unwrap_or_default();

    let snapshot = json!({
        "person": person,
        "relationships": relationships_payload,
        "notes": notes,
        "sources": sources,
        "memories": memories,
    });

    Ok(SyncFetchBundle {
        snapshot,
        person,
        relationships_payload,
        notes,
        sources,
        memories,
    })
}

pub async fn run_sync_worker(
    db_path: PathBuf,
    provider: Arc<dyn PersonDataProvider>,
    assets_path: std::path::PathBuf,
    progress_tx: mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: CancellationToken,
) -> Result<u32> {
    let db_path_for_download = db_path.clone();
    let repository: Arc<dyn SyncRepository> = Arc::new(SqliteSyncRepository::new(db_path));
    let started_at = db::events::utc_now();
    let run_id = run_repository_op(repository.clone(), "start sync run", move |repo| {
        repo.start_sync_run(&started_at)
    })
    .await?;

    send_progress(&progress_tx, format!("Sync run #{run_id} started"));

    // Reset any previously-failed entries so they are retried in this run.
    let reset_count = run_repository_op(repository.clone(), "reset failed entries", move |repo| {
        repo.reset_failed_entries()
    })
    .await
    .unwrap_or(0);
    if reset_count > 0 {
        send_progress(
            &progress_tx,
            format!("{reset_count} entradas fallidas reestablecidas"),
        );
    }

    let person_ids = run_repository_op(repository.clone(), "list pending people", move |repo| {
        repo.list_pending_person_ids(SYNC_QUEUE_BATCH_LIMIT)
    })
    .await?;

    if person_ids.is_empty() {
        run_repository_op(repository.clone(), "finalize empty sync run", move |repo| {
            repo.finalize_sync_run(run_id, "done", 0)
        })
        .await?;

        send_progress(&progress_tx, "No pending people in sync_queue");
        let _ = progress_tx.send(SyncProgressEvent::Done(0));
        return Ok(0);
    }

    send_progress(
        &progress_tx,
        format!("Pending people for sync: {}", person_ids.len()),
    );
    #[allow(clippy::cast_possible_truncation)]
    let total_people = person_ids.len() as u32;
    let _ = progress_tx.send(SyncProgressEvent::Progress {
        completed: 0,
        total: total_people,
        detail: "Preparing sync".to_string(),
    });

    let mut synced_count: u32 = 0;
    let mut processed_count: u32 = 0;
    let mut cancelled = false;
    let mut synced_person_ids: Vec<String> = Vec::new();

    for person_id in person_ids {
        if cancellation.is_cancelled() {
            cancelled = true;
            send_progress(&progress_tx, "Sync canceled by user");
            break;
        }

        let outcome = process_sync_person(
            &repository,
            provider.as_ref(),
            run_id,
            &person_id,
            processed_count,
            total_people,
            &progress_tx,
            &cancellation,
        )
        .await?;

        match outcome {
            PersonSyncOutcome::Cancelled => {
                cancelled = true;
                break;
            }
            PersonSyncOutcome::Synced(stats) => {
                synced_count = synced_count.saturating_add(1);
                processed_count = processed_count.saturating_add(1);
                synced_person_ids.push(person_id.clone());
                let _ = progress_tx.send(SyncProgressEvent::Progress {
                    completed: processed_count,
                    total: total_people,
                    detail: format!("Person {person_id} synced and persisted"),
                });
                send_progress(
                    &progress_tx,
                    format!(
                        "Person {person_id} synced ({synced_count} completed) · rel={} notes={} sources={} memories={} media={}",
                        stats.relationships,
                        stats.notes,
                        stats.sources,
                        stats.memories,
                        stats.media
                    ),
                );
            }
            PersonSyncOutcome::Failed(error_text) => {
                processed_count = processed_count.saturating_add(1);
                let _ = progress_tx.send(SyncProgressEvent::Progress {
                    completed: processed_count,
                    total: total_people,
                    detail: format!("Error syncing {person_id}"),
                });
                send_progress(
                    &progress_tx,
                    format!("Error on person {person_id}: {error_text}"),
                );
            }
        }
    }

    let final_status = if cancelled { "cancelled" } else { "done" };
    run_repository_op(repository, "finalize sync run", move |repo| {
        repo.finalize_sync_run(run_id, final_status, synced_count)
    })
    .await?;

    if cancelled {
        send_progress(&progress_tx, "Sync ended by cancellation");
    } else {
        send_progress(
            &progress_tx,
            format!("Sync finished: {synced_count} people"),
        );
    }

    // Download portrait and memory images for all successfully synced persons
    if !synced_person_ids.is_empty() && !cancellation.is_cancelled() {
        crate::sync::tree_import_media::download_pending_portraits(
            provider.as_ref(),
            &db_path_for_download,
            &assets_path,
            &synced_person_ids,
            &progress_tx,
            &cancellation,
        )
        .await;
    }

    let _ = progress_tx.send(SyncProgressEvent::Done(synced_count));
    Ok(synced_count)
}

enum PersonSyncOutcome {
    Cancelled,
    Synced(crate::db::import::PersistCounts),
    Failed(String),
}

#[allow(clippy::too_many_arguments)]
async fn process_sync_person(
    repository: &Arc<dyn SyncRepository>,
    provider: &dyn PersonDataProvider,
    run_id: i64,
    person_id: &str,
    processed_count: u32,
    total_people: u32,
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: &CancellationToken,
) -> Result<PersonSyncOutcome> {
    let person_id_for_claim = person_id.to_string();
    run_repository_op(repository.clone(), "mark queue in_progress", move |repo| {
        repo.mark_queue_in_progress(run_id, &person_id_for_claim)
    })
    .await?;

    send_progress(progress_tx, format!("Downloading person {person_id}..."));
    let _ = progress_tx.send(SyncProgressEvent::Progress {
        completed: processed_count,
        total: total_people,
        detail: format!("Downloading {person_id}..."),
    });

    let fetch_result = fetch_sync_bundle(provider, person_id).await;

    match fetch_result {
        Ok(bundle) => {
            if cancellation.is_cancelled() {
                send_progress(
                    progress_tx,
                    format!(
                        "Cancelacion solicitada durante descarga de {person_id}; reintentable en proxima ejecucion."
                    ),
                );
                let person_id_for_cancel = person_id.to_string();
                run_repository_op(repository.clone(), "mark queue cancelled", move |repo| {
                    repo.mark_queue_cancelled_in_progress(run_id, &person_id_for_cancel)
                })
                .await?;
                return Ok(PersonSyncOutcome::Cancelled);
            }

            let person_id_for_persist = person_id.to_string();
            let persist_stats =
                run_repository_op(repository.clone(), "persist bundle", move |repo| {
                    repo.persist_bundle_and_snapshot(run_id, &person_id_for_persist, bundle)
                })
                .await?;

            Ok(PersonSyncOutcome::Synced(persist_stats))
        }
        Err(err) => {
            let error_text = err.to_string();
            let person_id_for_failure = person_id.to_string();
            let error_for_failure = error_text.clone();
            run_repository_op(repository.clone(), "mark queue failed", move |repo| {
                repo.mark_queue_failed(run_id, &person_id_for_failure, &error_for_failure)
            })
            .await?;
            Ok(PersonSyncOutcome::Failed(error_text))
        }
    }
}

fn send_progress(progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>, line: impl Into<String>) {
    let _ = progress_tx.send(SyncProgressEvent::Line(line.into()));
}

fn mark_queue_in_progress(db_path: &Path, run_id: i64, person_id: &str) -> Result<()> {
    let conn = db::open_connection(db_path)?;
    let now = db::events::utc_now();
    conn.execute(
        "
        UPDATE sync_queue
        SET status = 'in_progress',
            run_id = ?2,
            claimed_at = ?1,
            attempts = attempts + 1
        WHERE id = (
            SELECT id FROM sync_queue
            WHERE person_id = ?3
              AND status = 'pending'
            ORDER BY priority ASC, id ASC
            LIMIT 1
        )
        ",
        rusqlite::params![now, run_id, person_id],
    )
    .with_context(|| format!("mark queue in_progress for person {person_id}"))?;

    Ok(())
}

fn mark_queue_cancelled_in_progress(db_path: &Path, run_id: i64, person_id: &str) -> Result<()> {
    let conn = db::open_connection(db_path)?;
    conn.execute(
        "
        UPDATE sync_queue
        SET status = 'pending',
            completed_at = NULL,
            last_error = 'cancelled by user'
        WHERE run_id = ?1
          AND person_id = ?2
          AND status = 'in_progress'
        ",
        rusqlite::params![run_id, person_id],
    )
    .with_context(|| format!("mark queue pending (cancelled) for person {person_id}"))?;

    Ok(())
}

fn mark_queue_failed(db_path: &Path, run_id: i64, person_id: &str, error: &str) -> Result<()> {
    let conn = db::open_connection(db_path)?;
    let now = db::events::utc_now();
    conn.execute(
        "
        UPDATE sync_queue
        SET status = 'failed',
            completed_at = ?1,
            last_error = ?2
        WHERE run_id = ?3
          AND person_id = ?4
          AND status = 'in_progress'
        ",
        rusqlite::params![now, error, run_id, person_id],
    )
    .with_context(|| format!("mark queue failed for person {person_id}"))?;

    Ok(())
}

