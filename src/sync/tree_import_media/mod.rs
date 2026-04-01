mod classify;
mod collect;
mod download;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;

// ---------------------------------------------------------------------------
// Collected media link (shared type used by collect and classify sub-modules)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct CollectedMediaLink {
    pub(crate) relation: String,
    pub(crate) href: String,
}

// ---------------------------------------------------------------------------
// Public re-exports
// ---------------------------------------------------------------------------

pub(crate) use collect::collect_familysearch_media_items;

pub async fn download_pending_portraits(
    client: &dyn PersonDataProvider,
    db_path: &std::path::Path,
    assets_path: &std::path::Path,
    person_ids: &[String],
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: &CancellationToken,
) {
    download::download_pending_portraits(
        client,
        db_path,
        assets_path,
        person_ids,
        progress_tx,
        cancellation,
    )
    .await
}
