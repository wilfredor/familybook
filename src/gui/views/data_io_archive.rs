use std::path::Path;
#[cfg(feature = "backup-7z")]
use std::path::PathBuf;

use anyhow::{Context as AnyhowContext, Result, anyhow};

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

pub(crate) fn import_sqlite_from_zip(zip_path: &Path, dest: &Path) -> Result<()> {
    use std::io::Read;
    let file = std::fs::File::open(zip_path)
        .with_context(|| format!("open zip {}", zip_path.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).with_context(|| format!("parse zip {}", zip_path.display()))?;

    let sqlite_name = (0..archive.len())
        .find_map(|i| {
            let file = archive.by_index(i).ok()?;
            let name = file.name().to_string();
            if name.ends_with(".sqlite") || name.ends_with(".db") {
                Some(name)
            } else {
                None
            }
        })
        .ok_or_else(|| anyhow!("No .sqlite file found in ZIP"))?;

    let mut zip_file = archive
        .by_name(&sqlite_name)
        .with_context(|| format!("extract {sqlite_name}"))?;
    let mut buf = Vec::new();
    zip_file
        .read_to_end(&mut buf)
        .context("read sqlite from zip")?;

    std::fs::write(dest, &buf).with_context(|| format!("write sqlite to {}", dest.display()))?;

    Ok(())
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

#[cfg(feature = "backup-7z")]
pub(crate) fn import_sqlite_from_7z(archive_path: &Path, dest: &Path) -> Result<()> {
    let temp_root = std::env::temp_dir().join(format!(
        "familybook-import-7z-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));

    std::fs::create_dir_all(&temp_root)
        .with_context(|| format!("create {}", temp_root.display()))?;

    let import_result = (|| -> Result<()> {
        sevenz_rust::decompress_file(archive_path, &temp_root)
            .with_context(|| format!("extract {}", archive_path.display()))?;

        let sqlite_path = find_first_file_with_extensions(&temp_root, &["sqlite", "db"])?
            .ok_or_else(|| anyhow!("No .sqlite/.db file found in 7z"))?;

        std::fs::copy(&sqlite_path, dest)
            .with_context(|| format!("copy {} -> {}", sqlite_path.display(), dest.display()))?;
        Ok(())
    })();

    if let Err(err) = std::fs::remove_dir_all(&temp_root) {
        eprintln!(
            "cleanup warning: failed to remove temp dir {}: {err}",
            temp_root.display()
        );
    }
    import_result
}

#[cfg(not(feature = "backup-7z"))]
pub(crate) fn import_sqlite_from_7z(_archive_path: &Path, _dest: &Path) -> Result<()> {
    anyhow::bail!("importar .7z no disponible en este build (habilita feature backup-7z)")
}
