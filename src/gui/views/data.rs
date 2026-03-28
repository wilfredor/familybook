use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context as AnyhowContext, Result, anyhow};
use gpui::{Context, IntoElement, div, prelude::*};

use crate::gui::GpuiRoot;
use familybook::db;

impl GpuiRoot {
    pub(crate) fn render_data(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child("Datos, importacion y backups"),
            )
            .child(
            div()
                .id("data-scroll")
                .flex_grow()
                .overflow_scroll().scrollbar_width(gpui::px(12.0))
                .flex()
                .flex_col()
                .px_3()
                .pb_3()
                .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Importa o exporta datos de FamilyBook."),
            )
            .child(
                div()
                    .p_3()

                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child("Exportar datos"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Genera archivos de intercambio y respaldo para guardar o mover la informacion."),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("DB: {}", self.db_path.display())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Assets: {}", self.assets_path.display())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("export_gedcom_data")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("Exportar GEDCOM")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(err) = this.export_gedcom() {
                                            this.set_error(format!("exportar gedcom: {err:#}"));
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("backup_sqlite_data")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("Backup DB (.sqlite)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(err) = this.backup_db_sqlite() {
                                            this.set_error(format!("backup sqlite: {err:#}"));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("backup_zip_data")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("Backup completo (.zip)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(err) = this.backup_full_zip() {
                                            this.set_error(format!("backup zip: {err:#}"));
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("backup_7z_data")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("Backup completo (.7z)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(err) = this.backup_full_7z() {
                                            this.set_error(format!("backup 7z: {err:#}"));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(render_auto_backups_section(self, cx))
            .child(
                div()
                    .p_3()

                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child("Importar backup (.sqlite/.zip/.7z)"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(
                                "Selecciona un backup para reemplazar la base de datos actual y recargar la app.",
                            ),
                    )
                    .child(
                        div()
                            .id("import_backup_btn")
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.accent.default)
                            .text_color(theme.tokens.colors.text.inverse)
                            .text_sm()
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                            .child("\u{2193} Seleccionar backup...")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.import_backup() {
                                    this.set_error(format!("importar backup: {err:#}"));
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .p_3()

                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child("Importar GEDCOM"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Importa un archivo .ged de GEDCOM 5.5.1. Anade personas y familias sin sobrescribir datos existentes."),
                    )
                    .child(
                        div()
                            .id("import_gedcom_btn")
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.status.success)
                            .text_color(theme.tokens.colors.text.inverse)
                            .text_sm()
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.status.success.opacity(0.8)))
                            .child("\u{2193} Seleccionar archivo .ged...")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let Some(path) = rfd::FileDialog::new()
                                    .add_filter("GEDCOM", &["ged", "gedcom"])
                                    .pick_file()
                                else {
                                    return;
                                };
                                match std::fs::read(&path) {
                                    Err(err) => {
                                        this.set_error(format!("leer gedcom: {err:#}"));
                                    }
                                    Ok(bytes) => {
                                        match familybook::gedcom::parser::parse_gedcom_records(&bytes) {
                                            Err(err) => {
                                                this.set_error(format!("parsear gedcom: {err:#}"));
                                            }
                                            Ok((individuals, families)) => {
                                                match db::open_connection(&this.db_path)
                                                    .and_then(|conn| {
                                                        familybook::gedcom::importer::import_gedcom(
                                                            &conn,
                                                            &individuals,
                                                            &families,
                                                        )
                                                    })
                                                {
                                                    Err(err) => {
                                                        this.set_error(format!("importar gedcom: {err:#}"));
                                                    }
                                                    Ok(report) => {
                                                        this.load_people_lookup_async(false, cx);
                                                        this.set_info(format!(
                                                            "GEDCOM importado: {} creados, {} actualizados, {} omitidos, {} errores",
                                                            report.created,
                                                            report.updated,
                                                            report.skipped,
                                                            report.errors.len()
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            )
            ) // close scrollable div
    }
}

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
            .with_context(|| format!("path {} fuera de raiz {}", path.display(), root.display()))?;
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
        .ok_or_else(|| anyhow!("No se encontro archivo .sqlite en el ZIP"))?;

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
            .ok_or_else(|| anyhow!("No se encontro archivo .sqlite/.db en el 7z"))?;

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

#[derive(Debug, Clone)]
pub(crate) struct AutoBackupEntry {
    pub(crate) path: PathBuf,
    pub(crate) file_name: String,
    pub(crate) bytes: u64,
    pub(crate) modified_epoch: u64,
}

fn render_auto_backups_section(root: &GpuiRoot, cx: &mut Context<GpuiRoot>) -> impl IntoElement {
    let theme = &root.theme;
    let mut panel = div()
        .p_3()
        .bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.secondary)
                .child("Backups automáticos (arranque)"),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Restaura un backup automático reciente (DB + assets)."),
        );

    if root.auto_backup_restore_confirm.is_some() {
        panel = panel.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.status.warning.opacity(0.14))
                .border_1()
                .border_color(theme.tokens.colors.status.warning.opacity(0.5))
                .text_xs()
                .text_color(theme.tokens.colors.text.secondary)
                .child("Advertencia: al confirmar se reemplazará la base de datos y los assets actuales."),
        );
    }

    let backups = list_startup_backups(&root.db_path).unwrap_or_default();
    if backups.is_empty() {
        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child("No hay backups automáticos disponibles."),
        );
    } else {
        for backup in backups.iter().take(12) {
            let path = backup.path.clone();
            let waiting_confirm = root
                .auto_backup_restore_confirm
                .as_ref()
                .map(|p| p == &path)
                .unwrap_or(false);
            let meta = format!(
                "{} · {} · {}",
                backup.file_name,
                format_bytes(backup.bytes),
                format_backup_age(backup.modified_epoch)
            );

            let action: gpui::AnyElement = if waiting_confirm {
                let confirm_path = path.clone();
                div()
                    .flex()
                    .gap_1()
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "restore_auto_confirm_{}",
                                backup.file_name
                            )))
                            .px_2()
                            .py_0p5()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.status.warning)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.inverse)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.status.warning.opacity(0.85)))
                            .child("Confirmar")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Err(err) = this.restore_auto_backup(confirm_path.clone()) {
                                    this.set_error(format!("restaurar backup automático: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "restore_auto_cancel_{}",
                                backup.file_name
                            )))
                            .px_2()
                            .py_0p5()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel_muted)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child("Cancelar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.auto_backup_restore_confirm = None;
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            } else {
                let pick_path = path.clone();
                div()
                    .id(gpui::SharedString::from(format!(
                        "restore_auto_{}",
                        backup.file_name
                    )))
                    .px_2()
                    .py_0p5()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel_muted)
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child("Restaurar")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.auto_backup_restore_confirm = Some(pick_path.clone());
                        this.set_info(
                            "Confirma la restauración del backup automático seleccionado.",
                        );
                        cx.notify();
                    }))
                    .into_any_element()
            };

            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(meta),
                    )
                    .child(action),
            );
        }
    }

    panel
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
        .ok_or_else(|| anyhow!("No se encontro archivo .sqlite/.db en el ZIP"))?;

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
            let _ = std::fs::remove_dir_all(&tmp_assets);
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
            let _ = std::fs::remove_dir_all(assets_dest);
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

fn format_bytes(bytes: u64) -> String {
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

fn format_backup_age(modified_epoch: u64) -> String {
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
