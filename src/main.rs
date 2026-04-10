#![cfg_attr(not(test), deny(clippy::expect_used, clippy::unwrap_used))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use clap::Parser;
use zip::write::FileOptions;

mod gui;
mod tree_export;

const STARTUP_BACKUP_DELAY_SECS: u64 = 20;
const STARTUP_BACKUP_MIN_INTERVAL_SECS: u64 = 6 * 60 * 60;

#[derive(Debug, Parser)]
#[command(name = "familybook")]
#[command(about = "FamilyBook – Native desktop app")]
struct Cli {
    #[arg(long, default_value = "output/familybook.sqlite")]
    db_path: PathBuf,

    #[arg(long, default_value = "output/familybook_assets")]
    assets_path: PathBuf,
}

fn main() -> Result<()> {
    // Inicializar logger. Por defecto solo muestra warn+error.
    // For more detail: RUST_LOG=familybook=debug cargo run
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Warn)
        .parse_default_env()
        .init();

    let cli = Cli::parse();

    // Backup stays off the launch critical path and is throttled so opening
    // the app does not immediately compete with compression + file I/O.
    {
        let backup_db = cli.db_path.clone();
        let backup_assets = cli.assets_path.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(STARTUP_BACKUP_DELAY_SECS));
            if let Err(err) = create_startup_backup(&backup_db, &backup_assets) {
                log::warn!("startup backup failed (non-fatal): {err:#}");
            }
        });
    }

    match prepare_database(&cli.db_path) {
        Ok(()) => gui::run(cli.db_path, cli.assets_path),
        Err(err) => {
            eprintln!("failed to initialize database: {err:#}");
            match restore_latest_backup(&cli.db_path, &cli.assets_path) {
                Ok(Some(backup_path)) => match prepare_database(&cli.db_path) {
                    Ok(()) => gui::run_with_error(
                        cli.db_path,
                        cli.assets_path,
                        format!(
                            "Se recupero automaticamente desde backup: {}. Causa original: {err:#}",
                            backup_path.display()
                        ),
                    ),
                    Err(retry_err) => gui::run_with_error(
                        cli.db_path,
                        cli.assets_path,
                        format!(
                            "Fallo inicial de DB: {err:#}. Se restauro backup {} pero el reintento fallo: {retry_err:#}",
                            backup_path.display()
                        ),
                    ),
                },
                Ok(None) => gui::run_with_error(
                    cli.db_path,
                    cli.assets_path,
                    format!(
                        "Initial DB failure: {err:#}. No valid automatic backup found to restore."
                    ),
                ),
                Err(restore_err) => gui::run_with_error(
                    cli.db_path,
                    cli.assets_path,
                    format!(
                        "Fallo inicial de DB: {err:#}. La restauracion automatica tambien fallo: {restore_err:#}"
                    ),
                ),
            }
        }
    }
}

fn prepare_database(db_path: &Path) -> Result<()> {
    let mut conn = familybook::db::open_connection(db_path)?;
    familybook::db::ensure_schema(&mut conn)?;
    Ok(())
}

fn backups_dir_for(db_path: &Path) -> PathBuf {
    let parent = db_path.parent().unwrap_or_else(|| Path::new("."));
    parent.join("backups")
}

fn startup_backup_name() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("familybook-auto-{ts}.zip")
}

fn create_startup_backup(db_path: &Path, assets_path: &Path) -> Result<()> {
    if !db_path.exists() {
        return Ok(());
    }

    let backup_dir = backups_dir_for(db_path);
    fs::create_dir_all(&backup_dir)
        .with_context(|| format!("create backup dir {}", backup_dir.display()))?;
    if has_recent_startup_backup(
        &backup_dir,
        std::time::Duration::from_secs(STARTUP_BACKUP_MIN_INTERVAL_SECS),
    )? {
        return Ok(());
    }
    let backup_path = backup_dir.join(startup_backup_name());

    write_backup_archive(db_path, assets_path, &backup_path)?;
    validate_backup_archive(&backup_path, db_path)?;
    prune_old_backups(&backup_dir, 30)?;

    Ok(())
}

fn has_recent_startup_backup(backup_dir: &Path, max_age: std::time::Duration) -> Result<bool> {
    let now = SystemTime::now();
    for entry in
        fs::read_dir(backup_dir).with_context(|| format!("read {}", backup_dir.display()))?
    {
        let entry = entry.with_context(|| format!("entry in {}", backup_dir.display()))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("zip") || !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.starts_with("familybook-auto-") {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified()) else {
            continue;
        };
        let Ok(age) = now.duration_since(modified) else {
            continue;
        };
        if age <= max_age {
            return Ok(true);
        }
    }
    Ok(false)
}

fn write_backup_archive(db_path: &Path, assets_path: &Path, backup_path: &Path) -> Result<()> {
    let file = fs::File::create(backup_path)
        .with_context(|| format!("create backup archive {}", backup_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let db_name = db_path
        .file_name()
        .and_then(|s| s.to_str())
        .context("db filename invalid utf-8")?;

    zip.start_file(format!("db/{db_name}"), options)
        .context("start db file in backup archive")?;
    let mut db_file =
        fs::File::open(db_path).with_context(|| format!("open db {}", db_path.display()))?;
    let mut buf = Vec::new();
    db_file
        .read_to_end(&mut buf)
        .with_context(|| format!("read db {}", db_path.display()))?;
    zip.write_all(&buf).context("write db bytes to backup")?;

    if assets_path.is_dir() {
        add_directory_to_zip(&mut zip, assets_path, assets_path, "assets", options)
            .with_context(|| format!("add assets dir {}", assets_path.display()))?;
    }

    zip.finish().context("finish backup archive")?;
    Ok(())
}

fn add_directory_to_zip(
    zip: &mut zip::ZipWriter<fs::File>,
    root: &Path,
    current: &Path,
    prefix: &str,
    options: FileOptions,
) -> Result<()> {
    for entry in fs::read_dir(current).with_context(|| format!("read dir {}", current.display()))? {
        let entry = entry.with_context(|| format!("dir entry in {}", current.display()))?;
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .with_context(|| format!("strip prefix {} from {}", root.display(), path.display()))?;
        let rel_text = rel
            .to_str()
            .with_context(|| format!("path not utf-8: {}", path.display()))?
            .replace('\\', "/");
        let archive_path = format!("{prefix}/{rel_text}");

        if path.is_dir() {
            add_directory_to_zip(zip, root, &path, prefix, options)?;
        } else if path.is_file() {
            zip.start_file(archive_path, options)
                .with_context(|| format!("start file in zip {}", path.display()))?;
            let mut src =
                fs::File::open(&path).with_context(|| format!("open file {}", path.display()))?;
            let mut buf = Vec::new();
            src.read_to_end(&mut buf)
                .with_context(|| format!("read file {}", path.display()))?;
            zip.write_all(&buf)
                .with_context(|| format!("write file to zip {}", path.display()))?;
        }
    }
    Ok(())
}

fn validate_backup_archive(backup_path: &Path, db_path: &Path) -> Result<()> {
    let db_name = db_path
        .file_name()
        .and_then(|s| s.to_str())
        .context("db filename invalid utf-8")?;
    let expected = format!("db/{db_name}");

    let file = fs::File::open(backup_path)
        .with_context(|| format!("open backup archive {}", backup_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).context("read zip archive")?;
    let mut db_entry = archive
        .by_name(&expected)
        .with_context(|| format!("db entry not found in backup archive: {expected}"))?;
    let mut probe = [0u8; 16];
    let read = db_entry
        .read(&mut probe)
        .context("read db entry from backup archive")?;
    if read == 0 {
        anyhow::bail!("db entry in backup archive is empty");
    }
    Ok(())
}

fn prune_old_backups(backup_dir: &Path, keep: usize) -> Result<()> {
    let mut backups = Vec::new();
    for entry in
        fs::read_dir(backup_dir).with_context(|| format!("read {}", backup_dir.display()))?
    {
        let entry = entry.with_context(|| format!("entry in {}", backup_dir.display()))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("zip") && path.is_file() {
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(UNIX_EPOCH);
            backups.push((modified, path));
        }
    }

    backups.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, stale) in backups.into_iter().skip(keep) {
        let _ = fs::remove_file(stale);
    }
    Ok(())
}

fn restore_latest_backup(db_path: &Path, assets_path: &Path) -> Result<Option<PathBuf>> {
    let backup_dir = backups_dir_for(db_path);
    if !backup_dir.is_dir() {
        return Ok(None);
    }

    let mut backups = Vec::new();
    for entry in
        fs::read_dir(&backup_dir).with_context(|| format!("read {}", backup_dir.display()))?
    {
        let entry = entry.with_context(|| format!("entry in {}", backup_dir.display()))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("zip") && path.is_file() {
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(UNIX_EPOCH);
            backups.push((modified, path));
        }
    }
    backups.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, candidate) in backups {
        if validate_backup_archive(&candidate, db_path).is_err() {
            continue;
        }
        restore_from_backup_archive(&candidate, db_path, assets_path)?;
        return Ok(Some(candidate));
    }

    Ok(None)
}

fn restore_from_backup_archive(
    backup_path: &Path,
    db_path: &Path,
    assets_path: &Path,
) -> Result<()> {
    let db_name = db_path
        .file_name()
        .and_then(|s| s.to_str())
        .context("db filename invalid utf-8")?;
    let db_entry_name = format!("db/{db_name}");
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let file = fs::File::open(backup_path)
        .with_context(|| format!("open backup archive {}", backup_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).context("read zip archive for restore")?;

    let db_parent = db_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(db_parent).with_context(|| format!("mkdir {}", db_parent.display()))?;
    let tmp_db = db_parent.join(format!(".familybook-restore-{ts}.sqlite"));

    {
        let mut db_entry = archive
            .by_name(&db_entry_name)
            .with_context(|| format!("db entry missing in backup: {db_entry_name}"))?;
        let mut out = fs::File::create(&tmp_db)
            .with_context(|| format!("create temp restore db {}", tmp_db.display()))?;
        std::io::copy(&mut db_entry, &mut out).context("copy db restore bytes")?;
    }

    {
        let _conn = familybook::db::open_connection(&tmp_db)
            .with_context(|| format!("validate restored db {}", tmp_db.display()))?;
    }

    if db_path.exists() {
        let old_db = db_parent.join(format!(".familybook-corrupt-{ts}.sqlite"));
        let _ = fs::rename(db_path, old_db);
    }
    fs::rename(&tmp_db, db_path)
        .with_context(|| format!("activate restored db {}", db_path.display()))?;

    restore_assets_from_archive(&mut archive, assets_path, ts)?;
    Ok(())
}

fn restore_assets_from_archive(
    archive: &mut zip::ZipArchive<fs::File>,
    assets_path: &Path,
    ts: u64,
) -> Result<()> {
    let mut has_assets = false;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).context("iterate archive entries")?;
        if entry.name().starts_with("assets/") {
            has_assets = true;
            break;
        }
    }
    if !has_assets {
        return Ok(());
    }

    let parent = assets_path.parent().unwrap_or_else(|| Path::new("."));
    let base = assets_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("assets");
    let tmp_assets = parent.join(format!(".{base}-restore-{ts}"));
    if tmp_assets.exists() {
        let _ = fs::remove_dir_all(&tmp_assets);
    }
    fs::create_dir_all(&tmp_assets).with_context(|| format!("mkdir {}", tmp_assets.display()))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).context("read archive entry")?;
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
            fs::create_dir_all(&out_path)
                .with_context(|| format!("mkdir {}", out_path.display()))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).with_context(|| format!("mkdir {}", parent.display()))?;
        }
        let mut out = fs::File::create(&out_path)
            .with_context(|| format!("create restored asset {}", out_path.display()))?;
        std::io::copy(&mut entry, &mut out)
            .with_context(|| format!("write restored asset {}", out_path.display()))?;
    }

    if assets_path.exists() {
        let old_assets = parent.join(format!(".{base}-old-{ts}"));
        let _ = fs::rename(assets_path, old_assets);
    }
    fs::rename(&tmp_assets, assets_path)
        .with_context(|| format!("activate restored assets {}", assets_path.display()))?;

    Ok(())
}

fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    use std::path::Component;
    let mut out = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                anyhow::bail!("invalid archive path component in: {rel}")
            }
        }
    }
    Ok(out)
}
