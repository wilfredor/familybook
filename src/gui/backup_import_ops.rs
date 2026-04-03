use super::*;

impl GpuiRoot {
    pub(crate) fn import_backup(&mut self) -> Result<()> {
        let Some(src_path) = rfd::FileDialog::new()
            .add_filter("Backups", &["sqlite", "db", "zip", "7z", "fbook"])
            .pick_file()
        else {
            return Ok(());
        };

        let ext = src_path
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase);

        match ext.as_deref() {
            Some("zip") => import_sqlite_from_zip(&src_path, &self.db_path)?,
            Some("7z") => import_sqlite_from_7z(&src_path, &self.db_path)?,
            Some("fbook") => import_fbook_file(&src_path, &self.db_path, &self.assets_path)?,
            _ => {
                std::fs::copy(&src_path, &self.db_path).with_context(|| {
                    format!("copy {} -> {}", src_path.display(), self.db_path.display())
                })?;
            }
        }

        self.reset_in_memory_state();
        self.reload_after_import()?;
        self.set_info(format!(
            "Imported backup: {}. Data reloaded.",
            src_path.display()
        ));
        Ok(())
    }

    /// Open a file picker, read the GEDCOM file, parse and import it.
    pub(crate) fn import_gedcom_file(&mut self, cx: &mut Context<GpuiRoot>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("GEDCOM", &["ged", "gedcom"])
            .pick_file()
        else {
            return;
        };

        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(err) => {
                self.set_error(format!("leer gedcom: {err:#}"));
                cx.notify();
                return;
            }
        };

        let (individuals, families) = match familybook::gedcom::parser::parse_gedcom_records(&bytes)
        {
            Ok(pair) => pair,
            Err(err) => {
                self.set_error(format!("parsear gedcom: {err:#}"));
                cx.notify();
                return;
            }
        };

        match db::open_connection(&self.db_path).and_then(|conn| {
            familybook::gedcom::importer::import_gedcom(&conn, &individuals, &families)
        }) {
            Err(err) => {
                self.set_error(format!("importar gedcom: {err:#}"));
            }
            Ok(report) => {
                self.load_people_lookup_async(false, cx);
                let t = i18n::t(self.lang);
                self.set_info(format!(
                    "{}: {} {}, {} {}, {} {}, {} {}",
                    t.gedcom_imported_label,
                    report.created,
                    t.gedcom_created,
                    report.updated,
                    t.gedcom_updated,
                    report.skipped,
                    t.gedcom_skipped,
                    report.errors.len(),
                    t.gedcom_errors_label,
                ));
            }
        }

        cx.notify();
    }

    /// Open a specific .fbook file directly (like ImportFbook but with path given).
    pub(crate) fn open_recent_fbook(
        &mut self,
        path: std::path::PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        let src_path = path;
        if !src_path.exists() {
            anyhow::bail!("El archivo ya no existe: {}", src_path.display());
        }
        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();

        self.fbook_busy = true;
        self.set_info(format!(
            "Abriendo {}...",
            src_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("proyecto")
        ));
        cx.notify();

        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let src = src_path.clone();
                    let result: anyhow::Result<()> = cx
                        .background_executor()
                        .spawn(async move {
                            if let Err(e) = backup_before_fbook_import(&db_path, &assets_path) {
                                log::warn!("pre-import backup failed (continuing): {e:#}");
                            }
                            import_fbook_file(&src, &db_path, &assets_path)
                        })
                        .await;

                    this.update(
                        &mut cx,
                        |this: &mut GpuiRoot, cx: &mut Context<GpuiRoot>| {
                            this.fbook_busy = false;
                            if let Err(e) = result {
                                this.set_error(format!("abrir reciente: {e:#}"));
                                cx.notify();
                                return;
                            }
                            recent_files::add_recent(&src_path);
                            this.current_fbook_path = Some(src_path.clone());
                            this.reset_in_memory_state();
                            if let Err(e) = this.reload_after_import() {
                                this.set_error(format!("reload: {e:#}"));
                                cx.notify();
                                return;
                            }
                            this.set_info(format!("Proyecto abierto: {}", src_path.display()));
                            cx.notify();
                        },
                    )
                    .ok();
                }
            },
        )
        .detach();
        Ok(())
    }

    /// Delete the current project data and create a fresh empty database.
    pub(crate) fn close_and_new_project(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        // Backup current data before wiping
        if let Err(e) = backup_before_fbook_import(&self.db_path, &self.assets_path) {
            log::warn!("backup before new project failed: {e:#}");
        }
        // Delete existing DB
        if self.db_path.exists() {
            std::fs::remove_file(&self.db_path)
                .with_context(|| format!("borrar base de datos {}", self.db_path.display()))?;
        }
        // Create parent dirs if needed
        if let Some(parent) = self.db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("crear directorio {}", parent.display()))?;
            }
        }
        // Re-create empty schema
        {
            let mut conn = db::open_connection(&self.db_path)
                .with_context(|| "abrir nueva base de datos vacía")?;
            db::ensure_schema(&mut conn).with_context(|| "crear esquema vacío")?;
        }
        self.reset_in_memory_state();
        if let Err(e) = self.reload_after_import() {
            log::warn!("reload after new project: {e:#}");
        }
        self.set_info("Proyecto nuevo creado.".to_string());
        cx.notify();
        Ok(())
    }

    pub(crate) fn import_fbook(&mut self, cx: &mut Context<GpuiRoot>) -> Result<()> {
        let Some(src_path) = rfd::FileDialog::new()
            .add_filter("FamilyBook Project", &["fbook"])
            .pick_file()
        else {
            return Ok(());
        };

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();

        self.fbook_busy = true;
        self.set_info("Importando proyecto .fbook...".to_string());
        cx.notify();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let src = src_path.clone();
                    let result: anyhow::Result<()> = cx
                        .background_executor()
                        .spawn(async move {
                            if let Err(e) = backup_before_fbook_import(&db_path, &assets_path) {
                                log::warn!("pre-import backup failed (continuing): {e:#}");
                            }
                            import_fbook_file(&src, &db_path, &assets_path)
                        })
                        .await;

                    this.update(
                        &mut cx,
                        |this: &mut GpuiRoot, cx: &mut Context<GpuiRoot>| {
                            this.fbook_busy = false;
                            if let Err(e) = result {
                                this.set_error(format!("import .fbook: {e:#}"));
                                cx.notify();
                                return;
                            }

                            recent_files::add_recent(&src_path);
                            this.current_fbook_path = Some(src_path.clone());
                            this.reset_in_memory_state();
                            if let Err(e) = this.reload_after_import() {
                                this.set_error(format!("reload after import: {e:#}"));
                                cx.notify();
                                return;
                            }

                            let t = i18n::t(this.lang);
                            this.set_info(format!(
                                "{}: {}",
                                t.status_fbook_imported,
                                src_path.display()
                            ));
                            cx.notify();
                        },
                    )
                    .ok();
                }
            },
        )
        .detach();

        Ok(())
    }
}

impl GpuiRoot {
    /// Clear all derived in-memory state so a fresh data source can be loaded.
    pub(crate) fn reset_in_memory_state(&mut self) {
        self.tree.family_tree = None;
        self.tree.pedigree = None;
        self.tree.layout = None;
        self.explorer.person_detail = None;
        self.explorer.person_media.clear();
        self.explorer.person_media_filter = 0;
        self.explorer.person_media_selected_key = None;
        self.explorer.person_notes.clear();
        self.explorer.person_sources.clear();
        self.explorer.person_memories.clear();
        self.explorer.person_timeline.clear();
        self.conn.result = None;
        self.historical.loaded = false;
        self.historical.events.clear();
        self.dedupe_loaded = false;
        self.dedupe_candidates.clear();
        self.sync.loaded = false;
        self.sync.runs.clear();
        self.sync.queue_count = 0;
        self.book_loaded = false;
        self.book_markdown = None;
        self.db_status = None;
        self.dna.loaded = false;
        self.dna.person_id = None;
        self.dna.summary = None;
        self.dna.ethnicity = None;
        self.dna.matches = None;
        self.dna.painter = None;
        self.dna.haplogroups = None;
        self.dna.traits = None;
    }

    /// Reload people lookup, tree, and selected-person detail after a data change.
    pub(crate) fn reload_after_import(&mut self) -> Result<()> {
        self.load_people_lookup()
            .context("reload people after import")?;

        if !self.explorer.root_person_id.trim().is_empty() {
            let root = self.explorer.root_person_id.clone();
            if self.load_tree_for_root(root).is_err() {
                if let Some(first) = self.explorer.person_lookup.first() {
                    let _ = self.load_tree_for_root(first.person_id.clone());
                }
            }
        }

        if let Some(selected) = self.explorer.selected_person_id.clone() {
            self.explorer.person_edit.mode = false;
            if let Ok(snap) = Self::load_person_detail_snapshot(&self.db_path, &selected) {
                self.apply_person_detail_snapshot(snap);
            }
        }

        Ok(())
    }
}

fn import_fbook_file(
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

/// Create a ZIP backup of the current DB + assets before a .fbook import.
/// Stored in the same backups/ directory as auto-backups.
fn backup_before_fbook_import(
    db_path: &std::path::Path,
    assets_path: &std::path::Path,
) -> Result<()> {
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
    Ok(())
}
