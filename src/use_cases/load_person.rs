use std::sync::Arc;

use anyhow::Result;
use rusqlite::Connection;

use crate::db::media::{MediaItemRow, PersonMemoryRow, PersonNoteRow};
use crate::db::person_detail::PersonDetail;
use crate::db::sources::RichPersonSourceRow;
use crate::db::timeline::TimelineEntry;

/// All data loaded for a single person, consolidated from multiple DB queries.
pub struct PersonSnapshot {
    pub detail: Option<Arc<PersonDetail>>,
    pub media: Vec<MediaItemRow>,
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
        notes,
        sources,
        memories,
        timeline,
    })
}
