use std::sync::Arc;

use anyhow::Result;
use rusqlite::Connection;

use crate::db::media::{MediaItemRow, PersonMemoryRow, PersonNoteRow};
use crate::db::media_blobs::MediaBlobRow;
use crate::db::person_detail::PersonDetail;
use crate::db::sources::RichPersonSourceRow;
use crate::db::timeline::TimelineEntry;

/// All data loaded for a single person, consolidated from multiple DB queries.
pub struct PersonSnapshot {
    pub detail: Option<Arc<PersonDetail>>,
    pub media: Vec<MediaItemRow>,
    pub media_blobs: Vec<MediaBlobRow>,
    pub profile_blob_id: Option<i64>,
    pub notes: Vec<PersonNoteRow>,
    pub sources: Vec<RichPersonSourceRow>,
    pub memories: Vec<PersonMemoryRow>,
    pub timeline: Vec<TimelineEntry>,
}

/// Load all data for a person in one place.
/// This consolidates the scattered db:: calls from person_ops.rs.
pub fn load(conn: &Connection, person_id: &str) -> Result<PersonSnapshot> {
    let detail = crate::db::person_detail::get_person_detail(conn, person_id)
        .map_err(|err| anyhow::anyhow!("get person detail: {err:#}"))?
        .map(Arc::new);

    let media = match crate::db::media::list_person_media(conn, person_id) {
        Ok(items) => items,
        Err(err) => {
            eprintln!("list_person_media failed for {person_id}: {err:#}");
            Vec::new()
        }
    };

    let media_blobs = match crate::db::media_blobs::list_person_media_blobs(conn, person_id) {
        Ok(items) => items,
        Err(err) => {
            eprintln!("list_person_media_blobs failed for {person_id}: {err:#}");
            Vec::new()
        }
    };

    let profile_blob_id = match crate::db::media_blobs::get_portrait_blob_id(conn, person_id) {
        Ok(id) => id,
        Err(err) => {
            eprintln!("get_portrait_blob_id failed for {person_id}: {err:#}");
            None
        }
    };

    let notes = match crate::db::media::list_person_notes(conn, person_id) {
        Ok(items) => items,
        Err(err) => {
            eprintln!("list_person_notes failed for {person_id}: {err:#}");
            Vec::new()
        }
    };

    let sources = match crate::db::sources::list_sources(conn, person_id) {
        Ok(items) => items,
        Err(err) => {
            eprintln!("list_sources failed for {person_id}: {err:#}");
            Vec::new()
        }
    };

    let memories = match crate::db::media::list_person_memories(conn, person_id) {
        Ok(items) => items,
        Err(err) => {
            eprintln!("list_person_memories failed for {person_id}: {err:#}");
            Vec::new()
        }
    };

    let timeline = match crate::db::timeline::get_person_timeline(conn, person_id) {
        Ok(Some(items)) => items,
        Ok(None) => Vec::new(),
        Err(err) => {
            eprintln!("get_person_timeline failed for {person_id}: {err:#}");
            Vec::new()
        }
    };

    Ok(PersonSnapshot {
        detail,
        media,
        media_blobs,
        profile_blob_id,
        notes,
        sources,
        memories,
        timeline,
    })
}
