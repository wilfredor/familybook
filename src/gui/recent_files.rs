//! Persists a list of recently opened .fbook file paths.
//! Stored as a plain text file (one path per line) at `~/.familybook_recent`.

use std::path::{Path, PathBuf};

const MAX_RECENT: usize = 10;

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
    let _ = std::fs::write(recent_file_path(), content);
}
