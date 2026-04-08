use super::*;

pub(super) fn import_fbook_file(
    fbook_path: &std::path::Path,
    db_path: &std::path::Path,
    assets_path: &std::path::Path,
) -> Result<()> {
    let mut conn = db::open_connection(db_path)?;
    let report = familybook::fbook::import::import_fbook(&mut conn, assets_path, fbook_path)
        .context("import .fbook")?;
    if !report.errors.is_empty() {
        for e in &report.errors {
            log::warn!("fbook import warning: {e}");
        }
    }
    log::info!(
        "fbook import: {} personas, {} relaciones, {} archivos media",
        report.persons_inserted,
        report.relationships_inserted,
        report.media_extracted
    );
    Ok(())
}

pub(super) fn prepare_empty_project_storage(
    db_path: &std::path::Path,
    assets_path: &std::path::Path,
) -> Result<()> {
    move_path_for_async_cleanup(db_path)
        .with_context(|| format!("reset db {}", db_path.display()))?;
    move_path_for_async_cleanup(assets_path)
        .with_context(|| format!("reset assets {}", assets_path.display()))?;

    if let Some(parent) = db_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("crear directorio {}", parent.display()))?;
    }

    let mut conn =
        db::open_connection(db_path).with_context(|| "abrir nueva base de datos vacía")?;
    db::ensure_schema(&mut conn).with_context(|| "crear esquema vacío")?;
    ensure_assets_path(assets_path)?;
    Ok(())
}

fn move_path_for_async_cleanup(path: &std::path::Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }

    let stash_path = cleanup_stash_path(path);
    match std::fs::rename(path, &stash_path) {
        Ok(()) => {
            spawn_stale_path_cleanup(stash_path);
            Ok(())
        }
        Err(rename_err) => {
            log::warn!(
                "rename for fast cleanup failed (falling back to direct delete): {} -> {} ({rename_err:#})",
                path.display(),
                stash_path.display(),
            );
            if path.is_dir() {
                std::fs::remove_dir_all(path)
                    .with_context(|| format!("borrar directorio {}", path.display()))?;
            } else {
                std::fs::remove_file(path)
                    .with_context(|| format!("borrar archivo {}", path.display()))?;
            }
            Ok(())
        }
    }
}

fn cleanup_stash_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::time::{SystemTime, UNIX_EPOCH};

    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let stem = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "familybook".to_string());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);

    parent.join(format!(".{stem}.reset-{}-{stamp}", std::process::id()))
}

fn spawn_stale_path_cleanup(path: std::path::PathBuf) {
    std::thread::spawn(move || {
        let result = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };

        if let Err(err) = result {
            log::warn!("cleanup stale project data {}: {err:#}", path.display());
        }
    });
}

/// Create a ZIP backup of the current DB + assets before a .fbook import.
/// Stored in the same backups/ directory as auto-backups.
pub(super) fn backup_before_fbook_import(
    db_path: &std::path::Path,
    assets_path: &std::path::Path,
) -> Result<std::path::PathBuf> {
    use std::time::{SystemTime, UNIX_EPOCH};

    let backup_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("backups");
    std::fs::create_dir_all(&backup_dir)
        .with_context(|| format!("mkdir {}", backup_dir.display()))?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let backup_path = backup_dir.join(format!("pre-fbook-import-{ts}.zip"));

    backup_full_zip_archive(db_path, assets_path, &backup_path)
        .with_context(|| format!("write pre-import backup {}", backup_path.display()))?;

    log::info!("pre-fbook-import backup: {}", backup_path.display());
    Ok(backup_path)
}
