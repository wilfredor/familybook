use std::path::{Path, PathBuf};

use rusqlite::Connection;

#[derive(Debug, Clone)]
pub(crate) struct StartupRecoveryOffer {
    pub(crate) project_title: String,
    pub(crate) canonical_path: Option<PathBuf>,
    pub(crate) canonical_exists: bool,
    pub(crate) canonical_matches_identity: bool,
    pub(crate) workspace_last_saved_at: Option<String>,
    pub(crate) canonical_last_saved_at: Option<String>,
}

impl StartupRecoveryOffer {
    pub(crate) fn can_open_saved_project(&self) -> bool {
        self.canonical_exists && self.canonical_matches_identity
    }

    pub(crate) fn resume_save_path(&self) -> Option<PathBuf> {
        if self.can_open_saved_project() {
            self.canonical_path.clone()
        } else {
            None
        }
    }
}

#[derive(Debug)]
struct LocalProjectRecoveryState {
    project_title: String,
    project_uuid: Option<String>,
    canonical_path: Option<PathBuf>,
    workspace_last_saved_at: Option<String>,
}

pub(crate) fn detect_startup_recovery_offer(db_path: &Path) -> Option<StartupRecoveryOffer> {
    let conn = familybook::db::open_connection(db_path).ok()?;
    let local = read_local_project_recovery_state(&conn)?;

    let mut canonical_exists = false;
    let mut canonical_matches_identity = false;
    let mut canonical_last_saved_at = None;

    if let Some(path) = local.canonical_path.as_ref().filter(|path| path.exists()) {
        canonical_exists = true;
        if let Ok(manifest) = familybook::fbook::import::peek_fbook_manifest(path) {
            canonical_last_saved_at = manifest.last_saved_at;
            canonical_matches_identity = project_identity_matches(
                local.project_uuid.as_deref(),
                manifest.project_uuid.as_deref(),
                true,
            );
        } else {
            canonical_matches_identity = local
                .project_uuid
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .is_none();
        }
    }

    Some(StartupRecoveryOffer {
        project_title: local.project_title,
        canonical_path: local.canonical_path,
        canonical_exists,
        canonical_matches_identity,
        workspace_last_saved_at: local.workspace_last_saved_at,
        canonical_last_saved_at,
    })
}

fn read_local_project_recovery_state(conn: &Connection) -> Option<LocalProjectRecoveryState> {
    if !metadata_flag(conn, "workspace_project_dirty") {
        return None;
    }

    let canonical_path = metadata_value(conn, "last_open_project_path")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty());
    let project_title = metadata_value(conn, "project_title")
        .or_else(|| {
            canonical_path.as_ref().and_then(|path| {
                path.file_stem()
                    .and_then(|value| value.to_str())
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToOwned::to_owned)
            })
        })
        .unwrap_or_else(|| "Recovered project".to_string());

    if canonical_path.is_none() && project_title == "Recovered project" {
        return None;
    }

    Some(LocalProjectRecoveryState {
        project_title,
        project_uuid: metadata_value(conn, "project_uuid"),
        canonical_path,
        workspace_last_saved_at: metadata_value(conn, "project_last_saved_at"),
    })
}

fn metadata_value(conn: &Connection, key: &str) -> Option<String> {
    familybook::db::metadata::get(conn, key)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn metadata_flag(conn: &Connection, key: &str) -> bool {
    metadata_value(conn, key)
        .map(|value| value == "1")
        .unwrap_or(false)
}

fn project_identity_matches(
    local_uuid: Option<&str>,
    canonical_uuid: Option<&str>,
    fallback_to_path: bool,
) -> bool {
    let local_uuid = local_uuid.map(str::trim).filter(|value| !value.is_empty());
    let canonical_uuid = canonical_uuid
        .map(str::trim)
        .filter(|value| !value.is_empty());

    match (local_uuid, canonical_uuid) {
        (Some(left), Some(right)) => left == right,
        _ => fallback_to_path,
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn detect_recovery_offer_for_matching_saved_project() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("familybook.sqlite");
        let assets_path = dir.path().join("assets");
        std::fs::create_dir_all(&assets_path).expect("assets dir");

        let mut conn = familybook::db::open_connection(&db_path).expect("open db");
        familybook::db::ensure_schema(&mut conn).expect("schema");

        let canonical_path = dir.path().join("project.fbook");
        let manifest =
            familybook::fbook::export::export_fbook(&mut conn, &assets_path, &canonical_path)
                .expect("export fbook");

        familybook::db::metadata::set(&conn, "workspace_project_dirty", "1").expect("set dirty");
        familybook::db::metadata::set(
            &conn,
            "last_open_project_path",
            canonical_path.to_str().expect("canonical path str"),
        )
        .expect("set path");

        let offer = detect_startup_recovery_offer(&db_path).expect("startup recovery offer");
        assert!(offer.can_open_saved_project());
        assert_eq!(offer.canonical_path, Some(canonical_path));
        assert_eq!(offer.workspace_last_saved_at, manifest.last_saved_at);
    }
}
