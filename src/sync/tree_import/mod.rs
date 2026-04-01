use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::db;
use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import_db::insert_import_run;
use crate::sync::tree_import_utils::send_line;
use crate::sync::provider::PersonDataProvider;

// Re-export for callers outside this module.
pub use crate::sync::tree_import_db::persist_person_bundle_for_incremental_sync;

mod bfs;
mod orchestrator;

use orchestrator::{report_import_run_result, run_tree_import_inner};

#[derive(Debug, Clone)]
pub struct TreeImportRequest {
    pub root_person_id: String,
    pub ancestors_generations: u32,
    pub collateral_generations: u32,
    pub descendants_generations: u32,
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ImportSummary {
    pub(crate) imported: u32,
    pub(crate) failed: u32,
    pub(crate) relationships: i64,
    pub(crate) notes: i64,
    pub(crate) sources: i64,
    pub(crate) memories: i64,
    pub(crate) media: i64,
    pub(crate) cancelled: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PersistCounts {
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

    report_import_run_result(&db_path, run_id, &normalized_request, result, &progress_tx).await
}
