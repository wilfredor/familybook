use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::person_detail::PersonDetail;
use familybook::db::tree::{FamilyTree, PedigreeTree};

/// Snapshot returned by the async people-lookup background task.
#[derive(Debug, Clone)]
pub(crate) struct PeopleLookupSnapshot {
    pub(crate) people: Vec<PersonLookupRow>,
    pub(crate) root_person_id: Option<String>,
}

/// Snapshot returned by the async tree-load background task.
#[derive(Debug)]
pub(crate) struct TreeLoadSnapshot {
    pub(crate) root_person_id: String,
    pub(crate) family_tree: Option<Arc<FamilyTree>>,
    pub(crate) pedigree: Option<Arc<PedigreeTree>>,
}

/// Snapshot returned by the async sync-data background task.
#[derive(Debug)]
pub(crate) struct SyncSnapshot {
    pub(crate) runs: Vec<familybook::db::sync::SyncRun>,
    pub(crate) queue_count: usize,
    pub(crate) stub_count: i64,
    pub(crate) fs_connected: bool,
    pub(crate) fs_username: Option<String>,
}

/// Snapshot returned by the async person-detail background task.
#[derive(Debug)]
pub(crate) struct PersonDetailSnapshot {
    pub(crate) detail: Option<Arc<PersonDetail>>,
    pub(crate) media: Vec<familybook::db::media::MediaItemRow>,
    pub(crate) media_blobs: Vec<familybook::db::media_blobs::MediaBlobRow>,
    pub(crate) profile_blob_id: Option<i64>,
    pub(crate) notes: Vec<familybook::db::media::PersonNoteRow>,
    pub(crate) sources: Vec<familybook::db::sources::RichPersonSourceRow>,
    pub(crate) memories: Vec<familybook::db::media::PersonMemoryRow>,
    pub(crate) timeline: Vec<familybook::db::timeline::TimelineEntry>,
    pub(crate) siblings: Vec<familybook::db::tree::PersonSummary>,
}

/// Snapshot returned by the async FamilySearch-session background task.
#[derive(Debug)]
pub(crate) struct FsSessionSnapshot {
    pub(crate) token: Option<String>,
    pub(crate) username: Option<String>,
}

impl FsSessionSnapshot {
    pub(crate) fn is_connected(&self) -> bool {
        self.token
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| !value.is_empty())
    }
}
