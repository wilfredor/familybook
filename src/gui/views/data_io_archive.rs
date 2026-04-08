use std::path::Path;
#[cfg(feature = "backup-7z")]
use std::path::PathBuf;

use anyhow::{Context as AnyhowContext, Result};

pub(crate) fn add_dir_to_zip<W: std::io::Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    root: &Path,
    current: &Path,
    options: zip::write::FileOptions,
) -> Result<()> {
    use std::io::Write as _;

    let entries =
        std::fs::read_dir(current).with_context(|| format!("read_dir {}", current.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            add_dir_to_zip(zip, root, &path, options)?;
            continue;
        }
        if !path.is_file() {
            continue;
        }

        let rel = path
            .strip_prefix(root)
            .with_context(|| format!("path {} outside root {}", path.display(), root.display()))?;
        anyhow::ensure!(
            !rel.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            }),
            "ruta invalida para backup: {}",
            rel.display()
        );
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let zip_name = format!("assets/{rel_str}");

        zip.start_file(zip_name, options)
            .with_context(|| format!("start zip entry {}", path.display()))?;
        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        zip.write_all(&bytes)
            .with_context(|| format!("write zip entry {}", path.display()))?;
    }

    Ok(())
}

#[cfg(feature = "backup-7z")]
pub(crate) fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<()> {
    if !src.exists() {
        return Ok(());
    }

    std::fs::create_dir_all(dest).with_context(|| format!("create {}", dest.display()))?;
    for entry in std::fs::read_dir(src).with_context(|| format!("read {}", src.display()))? {
        let entry = entry?;
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else if path.is_file() {
            std::fs::copy(&path, &target).with_context(|| format!("copy {}", path.display()))?;
        }
    }

    Ok(())
}

#[cfg(feature = "backup-7z")]
pub(crate) fn restore_full_7z_archive(
    archive_path: &Path,
    db_dest: &Path,
    assets_dest: &Path,
) -> Result<()> {
    let temp_root = std::env::temp_dir().join(format!(
        "familybook-restore-7z-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));

    std::fs::create_dir_all(&temp_root)
        .with_context(|| format!("create {}", temp_root.display()))?;

    let restore_result = (|| -> Result<()> {
        sevenz_rust::decompress_file(archive_path, &temp_root)
            .with_context(|| format!("extract {}", archive_path.display()))?;

        let sqlite_path = find_first_file_with_extensions(&temp_root, &["sqlite", "db"])?
            .ok_or_else(|| anyhow!("No .sqlite/.db file found in 7z"))?;

        if let Some(parent) = db_dest.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("mkdir {}", parent.display()))?;
        }
        std::fs::copy(&sqlite_path, db_dest)
            .with_context(|| format!("copy {} -> {}", sqlite_path.display(), db_dest.display()))?;

        let assets_path = temp_root.join("assets");
        if assets_path.is_dir() {
            let tmp_assets = assets_dest.with_extension("restore.tmp.assets");
            if tmp_assets.exists() {
                if let Err(e) = std::fs::remove_dir_all(&tmp_assets) {
                    log::warn!("failed to clean up tmp assets dir: {e:#}");
                }
            }
            copy_dir_recursive(&assets_path, &tmp_assets)?;
            if assets_dest.exists() {
                if let Err(e) = std::fs::remove_dir_all(assets_dest) {
                    log::warn!("failed to remove old assets dir before replace: {e:#}");
                }
            }
            std::fs::rename(&tmp_assets, assets_dest)
                .with_context(|| format!("replace assets {}", assets_dest.display()))?;
        }

        Ok(())
    })();

    if let Err(err) = std::fs::remove_dir_all(&temp_root) {
        eprintln!(
            "cleanup warning: failed to remove temp dir {}: {err}",
            temp_root.display()
        );
    }

    restore_result
}

#[cfg(feature = "backup-7z")]
pub(crate) fn find_first_file_with_extensions(
    root: &Path,
    extensions: &[&str],
) -> Result<Option<PathBuf>> {
    if !root.exists() {
        return Ok(None);
    }

    let normalized_exts: Vec<String> = extensions
        .iter()
        .map(|ext| ext.trim().trim_start_matches('.').to_ascii_lowercase())
        .collect();

    let mut pending = vec![root.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in
            std::fs::read_dir(&current).with_context(|| format!("read {}", current.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|value| value.to_str()) else {
                continue;
            };
            if normalized_exts
                .iter()
                .any(|item| item == &ext.to_ascii_lowercase())
            {
                return Ok(Some(path));
            }
        }
    }

    Ok(None)
}

#[cfg(not(feature = "backup-7z"))]
pub(crate) fn restore_full_7z_archive(
    _archive_path: &Path,
    _db_dest: &Path,
    _assets_dest: &Path,
) -> Result<()> {
    anyhow::bail!("restaurar .7z no disponible en este build (habilita feature backup-7z)")
}
