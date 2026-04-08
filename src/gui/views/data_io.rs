use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context as AnyhowContext, Result, anyhow};

use super::data_io_archive::add_dir_to_zip;
#[cfg(feature = "backup-7z")]
use super::data_io_archive::{copy_dir_recursive, find_first_file_with_extensions};

use familybook::db;

pub(crate) fn ensure_assets_path(path: &Path) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(path).with_context(|| format!("mkdir {}", path.display()))
}

pub(crate) fn backup_full_zip_archive(
    db_path: &Path,
    assets_path: &Path,
    output_path: &Path,
) -> Result<()> {
    use std::io::Write as _;

    if !db_path.is_file() {
        anyhow::bail!("base de datos no existe: {}", db_path.display());
    }

    let file = std::fs::File::create(output_path)
        .with_context(|| format!("create {}", output_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let db_name = db_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("familybook.sqlite")
        .to_string();
    let db_bytes = std::fs::read(db_path).with_context(|| format!("read {}", db_path.display()))?;
    zip.start_file(db_name, options)
        .context("start db file in zip")?;
    zip.write_all(&db_bytes).context("write db bytes to zip")?;

    if assets_path.exists() {
        add_dir_to_zip(&mut zip, assets_path, assets_path, options)?;
    }

    zip.finish().context("finish zip backup")?;
    Ok(())
}

#[cfg(feature = "backup-7z")]
pub(crate) fn backup_full_7z_archive(
    db_path: &Path,
    assets_path: &Path,
    output_path: &Path,
) -> Result<()> {
    if !db_path.is_file() {
        anyhow::bail!("base de datos no existe: {}", db_path.display());
    }

    let temp_root = std::env::temp_dir().join(format!(
        "familybook-7z-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&temp_root)
        .with_context(|| format!("create {}", temp_root.display()))?;

    let db_target = temp_root.join("familybook.sqlite");
    std::fs::copy(db_path, &db_target).with_context(|| format!("copy {}", db_path.display()))?;

    if assets_path.exists() {
        let assets_target = temp_root.join("assets");
        copy_dir_recursive(assets_path, &assets_target)?;
    }

    sevenz_rust::compress_to_path(&temp_root, output_path)
        .with_context(|| format!("create 7z {}", output_path.display()))?;

    if let Err(err) = std::fs::remove_dir_all(&temp_root) {
        eprintln!(
            "cleanup warning: failed to remove temp dir {}: {err}",
            temp_root.display()
        );
    }
    Ok(())
}

#[cfg(not(feature = "backup-7z"))]
pub(crate) fn backup_full_7z_archive(
    _db_path: &Path,
    _assets_path: &Path,
    _output_path: &Path,
) -> Result<()> {
    anyhow::bail!("backup 7z no disponible en este build (habilita feature backup-7z)")
}

#[derive(Debug, Clone)]
pub(crate) struct AutoBackupEntry {
    pub(crate) path: PathBuf,
    pub(crate) file_name: String,
    pub(crate) bytes: u64,
    pub(crate) modified_epoch: u64,
}

pub(crate) fn list_startup_backups(db_path: &Path) -> Result<Vec<AutoBackupEntry>> {
    let parent = db_path.parent().unwrap_or_else(|| Path::new("."));
    let backup_dir = parent.join("backups");
    if !backup_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    for entry in
        std::fs::read_dir(&backup_dir).with_context(|| format!("read {}", backup_dir.display()))?
    {
        let entry = entry.with_context(|| format!("entry in {}", backup_dir.display()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let file_name = name.to_string();
        if !file_name.starts_with("familybook-auto-") || !file_name.ends_with(".zip") {
            continue;
        }

        let meta = entry
            .metadata()
            .with_context(|| format!("meta {}", path.display()))?;
        let modified_epoch = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        out.push(AutoBackupEntry {
            path,
            file_name,
            bytes: meta.len(),
            modified_epoch,
        });
    }

    out.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch));
    Ok(out)
}

pub(crate) fn restore_full_zip_archive(
    zip_path: &Path,
    db_dest: &Path,
    assets_dest: &Path,
) -> Result<()> {
    use std::io::Read as _;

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
        .ok_or_else(|| anyhow!("No .sqlite/.db file found in ZIP"))?;

    let mut sqlite_buf = Vec::new();
    {
        let mut sqlite_entry = archive
            .by_name(&sqlite_name)
            .with_context(|| format!("extract {sqlite_name}"))?;
        sqlite_entry
            .read_to_end(&mut sqlite_buf)
            .context("read sqlite from zip")?;
    }

    if let Some(parent) = db_dest.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("mkdir {}", parent.display()))?;
    }
    let tmp_db = db_dest.with_extension("restore.tmp.sqlite");
    std::fs::write(&tmp_db, &sqlite_buf)
        .with_context(|| format!("write temp sqlite {}", tmp_db.display()))?;

    let _ = db::open_connection(&tmp_db).context("validate restored sqlite")?;

    if db_dest.exists() {
        std::fs::remove_file(db_dest).with_context(|| format!("remove {}", db_dest.display()))?;
    }
    std::fs::rename(&tmp_db, db_dest)
        .with_context(|| format!("replace db {}", db_dest.display()))?;

    let has_assets = (0..archive.len()).any(|i| {
        archive
            .by_index(i)
            .ok()
            .map(|f| f.name().starts_with("assets/"))
            .unwrap_or(false)
    });

    if has_assets {
        let tmp_assets = assets_dest.with_extension("restore.tmp.assets");
        if tmp_assets.exists() {
            if let Err(e) = std::fs::remove_dir_all(&tmp_assets) {
                log::warn!("failed to clean up tmp assets dir: {e:#}");
            }
        }
        std::fs::create_dir_all(&tmp_assets)
            .with_context(|| format!("mkdir {}", tmp_assets.display()))?;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).context("read zip entry")?;
            let name = entry.name().to_string();
            if !name.starts_with("assets/") {
                continue;
            }
            let rel = name.trim_start_matches("assets/").trim_start_matches('/');
            if rel.is_empty() {
                continue;
            }
            let out_path = safe_join(&tmp_assets, rel)?;
            if entry.is_dir() || name.ends_with('/') {
                std::fs::create_dir_all(&out_path)
                    .with_context(|| format!("mkdir {}", out_path.display()))?;
                continue;
            }
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("mkdir {}", parent.display()))?;
            }
            let mut bytes = Vec::new();
            entry
                .read_to_end(&mut bytes)
                .with_context(|| format!("read asset from zip {}", name))?;
            std::fs::write(&out_path, &bytes)
                .with_context(|| format!("write asset {}", out_path.display()))?;
        }

        if assets_dest.exists() {
            if let Err(e) = std::fs::remove_dir_all(assets_dest) {
                log::warn!("failed to remove old assets dir before replace: {e:#}");
            }
        }
        std::fs::rename(&tmp_assets, assets_dest)
            .with_context(|| format!("replace assets {}", assets_dest.display()))?;
    }

    Ok(())
}

fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                anyhow::bail!("ruta invalida en backup: {rel}")
            }
        }
    }
    Ok(out)
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub(crate) fn format_backup_age(modified_epoch: u64) -> String {
    if modified_epoch == 0 {
        return "fecha desconocida".to_string();
    }
    let now_epoch = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(modified_epoch);
    if now_epoch <= modified_epoch {
        return "justo ahora".to_string();
    }
    let delta = now_epoch - modified_epoch;
    if delta < 60 {
        format!("hace {}s", delta)
    } else if delta < 3600 {
        format!("hace {}m", delta / 60)
    } else if delta < 86_400 {
        format!("hace {}h", delta / 3600)
    } else {
        format!("hace {}d", delta / 86_400)
    }
}
