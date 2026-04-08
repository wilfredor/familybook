//! Persists a list of recently opened .fbook file paths.
//! Stored as a plain text file (one path per line) at `~/.familybook_recent`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

const MAX_RECENT: usize = 10;
const MAX_PREVIEW_CACHE: usize = 32;

#[derive(Debug, Clone)]
pub(crate) struct RecentProjectPreview {
    pub(crate) project_uuid: Option<String>,
    pub(crate) project_title: Option<String>,
    pub(crate) root_person_name: Option<String>,
    pub(crate) persons_count: usize,
    pub(crate) media_count: usize,
    pub(crate) includes_dna: bool,
    pub(crate) created_at: String,
    pub(crate) last_saved_at: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct RecentProjectEntry {
    pub(crate) path: PathBuf,
    pub(crate) file_name: String,
    pub(crate) dir: String,
    pub(crate) preview: Option<RecentProjectPreview>,
}

#[derive(Debug, Clone)]
struct CachedPreview {
    modified_epoch_secs: u64,
    file_len: u64,
    preview: Option<RecentProjectPreview>,
}

fn recent_file_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".familybook_recent")
}

pub(crate) fn load_recent() -> Vec<PathBuf> {
    let path = recent_file_path();
    let Ok(data) = std::fs::read_to_string(&path) else {
        return vec![];
    };
    data.lines()
        .filter(|l| !l.trim().is_empty())
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect()
}

pub(crate) fn load_recent_entries() -> Vec<RecentProjectEntry> {
    let mut entries = Vec::new();
    let mut seen_project_ids = HashSet::new();

    for path in load_recent() {
        let entry = RecentProjectEntry {
            file_name: path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("proyecto.fbook")
                .to_string(),
            dir: path
                .parent()
                .and_then(|parent| parent.to_str())
                .unwrap_or("")
                .to_string(),
            preview: peek_fbook_preview(&path),
            path,
        };

        if let Some(project_uuid) = entry
            .preview
            .as_ref()
            .and_then(|preview| preview.project_uuid.as_deref())
            .filter(|value| !value.trim().is_empty())
            && !seen_project_ids.insert(project_uuid.to_string())
        {
            continue;
        }

        entries.push(entry);
    }

    entries
}

pub(crate) fn add_recent(fbook_path: &Path) {
    let mut recents = load_recent();
    recents.retain(|p| p != fbook_path);
    recents.insert(0, fbook_path.to_path_buf());
    recents.truncate(MAX_RECENT);
    let content = recents
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    if let Err(e) = std::fs::write(recent_file_path(), content) {
        log::warn!("failed to write recent files list: {e:#}");
    }
}

fn peek_fbook_preview(path: &Path) -> Option<RecentProjectPreview> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified_epoch_secs = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let file_len = metadata.len();

    if let Ok(cache) = preview_cache().lock()
        && let Some(cached) = cache.get(path)
        && cached.modified_epoch_secs == modified_epoch_secs
        && cached.file_len == file_len
    {
        return cached.preview.clone();
    }

    let preview = read_fbook_preview(path);

    if let Ok(mut cache) = preview_cache().lock() {
        cache.insert(
            path.to_path_buf(),
            CachedPreview {
                modified_epoch_secs,
                file_len,
                preview: preview.clone(),
            },
        );
        if cache.len() > MAX_PREVIEW_CACHE {
            let overflow = cache.len() - MAX_PREVIEW_CACHE;
            let keys_to_remove: Vec<PathBuf> = cache.keys().take(overflow).cloned().collect();
            for key in keys_to_remove {
                cache.remove(&key);
            }
        }
    }

    preview
}

fn read_fbook_preview(path: &Path) -> Option<RecentProjectPreview> {
    let manifest = familybook::fbook::import::peek_fbook_manifest(path).ok()?;

    Some(RecentProjectPreview {
        project_uuid: manifest
            .project_uuid
            .filter(|value| !value.trim().is_empty()),
        project_title: manifest
            .project_title
            .filter(|value| !value.trim().is_empty()),
        root_person_name: manifest
            .root_person_name
            .filter(|name| !name.trim().is_empty()),
        persons_count: manifest.persons_count,
        media_count: manifest.media_count,
        includes_dna: manifest.includes_dna,
        created_at: manifest.created_at,
        last_saved_at: manifest
            .last_saved_at
            .filter(|value| !value.trim().is_empty()),
    })
}

fn preview_cache() -> &'static Mutex<HashMap<PathBuf, CachedPreview>> {
    static PREVIEW_CACHE: OnceLock<Mutex<HashMap<PathBuf, CachedPreview>>> = OnceLock::new();
    PREVIEW_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}
