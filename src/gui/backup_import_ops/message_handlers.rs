use super::*;
use super::helpers::{backup_before_fbook_import, import_fbook_file, prepare_empty_project_storage};

impl GpuiRoot {
    fn metadata_has_value(conn: &rusqlite::Connection, key: &str) -> Result<bool> {
        Ok(db::metadata::get(conn, key)?
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false))
    }

    fn set_metadata_if_missing(conn: &rusqlite::Connection, key: &str, value: &str) -> Result<()> {
        if value.trim().is_empty() || Self::metadata_has_value(conn, key)? {
            return Ok(());
        }
        db::metadata::set(conn, key, value)
    }

    fn project_title_from_path(path: &Path) -> String {
        path.file_stem()
            .and_then(|value| value.to_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Proyecto")
            .to_string()
    }

    fn source_label_from_path(path: &Path) -> String {
        path.file_name()
            .and_then(|value| value.to_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("proyecto")
            .to_string()
    }

    fn seed_project_metadata(
        &self,
        canonical_path: &Path,
        source_kind: Option<&str>,
        source_label: Option<&str>,
    ) -> Result<()> {
        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        Self::set_metadata_if_missing(
            &conn,
            "project_title",
            &Self::project_title_from_path(canonical_path),
        )?;
        if let Some(source_kind) = source_kind {
            Self::set_metadata_if_missing(&conn, "project_source_kind", source_kind)?;
        }
        if let Some(source_label) = source_label {
            Self::set_metadata_if_missing(&conn, "project_source_label", source_label)?;
        }
        Ok(())
    }

    fn recreate_empty_project_database(&self) -> anyhow::Result<()> {
        prepare_empty_project_storage(&self.db_path, &self.assets_path)
    }

    fn default_project_file_name() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let days = secs / 86_400;
        let (y, mo, d) = familybook::fbook::export::days_to_ymd_pub(days);
        format!("proyecto-{y:04}-{mo:02}-{d:02}.fbook")
    }

    fn suggested_project_file_name_for_source(source_path: &std::path::Path) -> String {
        let stem = source_path
            .file_stem()
            .and_then(|value| value.to_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("proyecto");
        format!("{stem}.fbook")
    }

    fn ensure_fbook_extension(mut path: PathBuf) -> PathBuf {
        let has_fbook_ext = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case("fbook"))
            .unwrap_or(false);
        if !has_fbook_ext {
            path.set_extension("fbook");
        }
        path
    }

    async fn pick_project_save_path_async(default_name: String) -> Option<PathBuf> {
        rfd::AsyncFileDialog::new()
            .set_file_name(&default_name)
            .add_filter("FamilyBook Project", &["fbook"])
            .save_file()
            .await
            .map(|h| Self::ensure_fbook_extension(h.path().to_path_buf()))
    }

    pub(crate) fn startup_recovery_blocks_project_replacement(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> bool {
        if self.workspace_active || self.startup_recovery_offer.is_none() {
            return false;
        }

        self.set_error(
            i18n::t(self.lang)
                .startup_recovery_resolve_first
                .to_string(),
        );
        cx.notify();
        true
    }

    pub(crate) fn discard_startup_recovery(&mut self) {
        self.startup_recovery_offer = None;
        self.workspace_recovery_mode = false;
        self.persist_project_dirty_flag(false);
        self.set_info(i18n::t(self.lang).startup_recovery_discarded);
    }

    pub(crate) fn request_app_quit(&mut self, cx: &mut Context<GpuiRoot>) {
        if self.layout.confirm_close_project {
            cx.notify();
            return;
        }

        if self.fbook_busy && self.project_save_state == ProjectSaveState::Saving {
            self.set_error(i18n::t(self.lang).status_wait_save_before_quit);
            cx.notify();
            return;
        }

        self.run_or_queue_project_action(PendingProjectAction::QuitApp, cx);
    }

    pub(crate) fn should_allow_window_close(&mut self, cx: &mut Context<GpuiRoot>) -> bool {
        // Already showing the confirmation dialog — don't stack another one.
        if self.layout.confirm_close_project {
            cx.notify();
            return false;
        }

        if self.fbook_busy && self.project_save_state == ProjectSaveState::Saving {
            self.set_error(i18n::t(self.lang).status_wait_save_before_quit);
            cx.notify();
            return false;
        }

        // No project open or nothing unsaved — close immediately.
        if !self.workspace_active || !self.project_dirty {
            return true;
        }

        // Unsaved changes — show confirmation dialog with QuitApp as pending action.
        self.pending_project_action = Some(PendingProjectAction::QuitApp);
        self.layout.confirm_close_project = true;
        cx.notify();
        false
    }

    pub(crate) fn open_saved_project_from_recovery(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        let offer = self
            .startup_recovery_offer
            .take()
            .ok_or_else(|| anyhow::anyhow!("no startup recovery offer"))?;
        self.workspace_recovery_mode = true;
        if let Some(path) = offer.canonical_path {
            self.open_fbook_from_path(path, true, cx)?;
            self.reload_after_import(cx)?;
            self.set_info(format!(
                "{}: {}",
                i18n::t(self.lang).startup_recovery_loaded,
                offer.project_title
            ));
            cx.notify();
        }
        Ok(())
    }

    pub(crate) fn resume_startup_recovery(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        let offer = self
            .startup_recovery_offer
            .take()
            .ok_or_else(|| anyhow::anyhow!("no startup recovery offer"))?;

        if let Some(path) = offer.resume_save_path() {
            if let Ok(canonical) = path.canonicalize() {
                self.workspace_recovery_mode = true;
                self.run_or_queue_project_action(
                    PendingProjectAction::OpenProject {
                        project_path: canonical,
                    },
                    cx,
                );
            }
        }

        Ok(())
    }

    pub(crate) fn clear_pending_project_action(&mut self) {
        self.pending_project_action = None;
        self.continue_pending_project_action_after_save = false;
    }

    fn run_or_queue_project_action(
        &mut self,
        action: PendingProjectAction,
        cx: &mut Context<GpuiRoot>,
    ) {
        if self.workspace_active && self.project_dirty {
            // Unsaved changes — ask the user whether to save first or discard
            self.pending_project_action = Some(action);
            self.continue_pending_project_action_after_save = false;
            self.layout.confirm_close_project = true;
            cx.notify();
            return;
        }

        self.execute_project_action(action, cx);
    }

    pub(crate) fn resume_pending_project_action_after_save(&mut self, cx: &mut Context<GpuiRoot>) {
        if !self.continue_pending_project_action_after_save {
            return;
        }

        self.continue_pending_project_action_after_save = false;
        if let Some(action) = self.pending_project_action.take() {
            self.execute_project_action(action, cx);
        }
    }

    pub(crate) fn execute_project_action(
        &mut self,
        action: PendingProjectAction,
        cx: &mut Context<GpuiRoot>,
    ) {
        self.layout.confirm_close_project = false;
        self.clear_pending_project_action();

        match action {
            PendingProjectAction::OpenProject { project_path } => {
                if self.workspace_active
                    && let Err(err) = self.close_and_new_project(cx)
                {
                    self.set_error(format!("abrir proyecto: {err:#}"));
                    cx.notify();
                    return;
                }
                if let Err(err) = self.open_fbook_from_path(project_path, false, cx) {
                    self.set_error(format!("abrir proyecto: {err:#}"));
                    cx.notify();
                }
            }
            PendingProjectAction::NewEmptyProject { project_path } => {
                if let Err(err) = self.close_and_new_project(cx) {
                    self.set_error(format!("nuevo proyecto: {err:#}"));
                    cx.notify();
                    return;
                }
                if let Err(err) = self.seed_project_metadata(&project_path, Some("empty"), None) {
                    self.set_error(format!("metadata proyecto: {err:#}"));
                    cx.notify();
                    return;
                }
                self.save_fbook_to_path(project_path, cx);
            }
            PendingProjectAction::NewProjectFromGedcom {
                project_path,
                gedcom_path,
            } => {
                let source_label = Self::source_label_from_path(&gedcom_path);
                if let Err(err) = self.close_and_new_project(cx) {
                    self.set_error(format!("nuevo proyecto GEDCOM: {err:#}"));
                    cx.notify();
                    return;
                }
                // Show the preview modal — actual import happens in confirm_gedcom_import().
                if let Err(err) =
                    self.import_gedcom_from_path(gedcom_path, project_path, source_label, cx)
                {
                    self.set_error(format!("preview GEDCOM: {err:#}"));
                    cx.notify();
                    return;
                }
                // Do NOT call seed_project_metadata or save_fbook_to_path here —
                // those are called in confirm_gedcom_import() after user confirms.
            }
            PendingProjectAction::NewProjectFromBackup {
                project_path,
                backup_path,
            } => {
                let source_label = Self::source_label_from_path(&backup_path);
                if let Err(err) = self.close_and_new_project(cx) {
                    self.set_error(format!("nuevo proyecto backup: {err:#}"));
                    cx.notify();
                    return;
                }
                if let Err(err) = self.import_project_backup_path(backup_path, cx) {
                    self.set_error(format!("import backup: {err:#}"));
                    cx.notify();
                    return;
                }
                if let Err(err) =
                    self.seed_project_metadata(&project_path, Some("backup"), Some(&source_label))
                {
                    self.set_error(format!("metadata backup: {err:#}"));
                    cx.notify();
                    return;
                }
                self.save_fbook_to_path(project_path, cx);
            }
            PendingProjectAction::CloseProject => {
                if let Err(err) = self.close_and_new_project(cx) {
                    self.set_error(format!("cerrar proyecto: {err:#}"));
                    cx.notify();
                }
            }
            PendingProjectAction::QuitApp => {
                cx.quit();
            }
        }
    }

    pub(crate) fn begin_new_project_flow(&mut self, cx: &mut Context<GpuiRoot>) {
        let default_name = Self::default_project_file_name();
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let Some(project_path) =
                        Self::pick_project_save_path_async(default_name).await
                    else {
                        return;
                    };
                    let _ = this.update(&mut cx, |this, cx| {
                        this.run_or_queue_project_action(
                            PendingProjectAction::NewEmptyProject { project_path },
                            cx,
                        );
                    });
                }
            },
        )
        .detach();
    }

    #[allow(dead_code)]
    fn begin_open_fbook_flow(&mut self, project_path: PathBuf, cx: &mut Context<GpuiRoot>) {
        self.run_or_queue_project_action(PendingProjectAction::OpenProject { project_path }, cx);
    }

    fn open_fbook_from_path(
        &mut self,
        project_path: PathBuf,
        use_recovery_path: bool,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        // Resolve the .fbook file path (canonicalize unless recovery mode)
        let fbook_path = if use_recovery_path {
            project_path.clone()
        } else {
            project_path.canonicalize()?
        };

        // NOTE: self.db_path stays pointing to the internal SQLite — never overwrite it
        self.current_fbook_path = Some(fbook_path.clone());
        self.fbook_busy = true;
        self.project_save_state = ProjectSaveState::Idle;

        self.persist_last_open_project_path(Some(&fbook_path));

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();

        cx.spawn(move |root: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                std::thread::sleep(std::time::Duration::from_millis(100));

                if let Err(err) = std::fs::metadata(&fbook_path) {
                    if err.kind() == std::io::ErrorKind::NotFound {
                        root.update(&mut cx, |root, cx: &mut gpui::Context<GpuiRoot>| {
                            root.fbook_busy = false;
                            root.set_error("Proyecto no encontrado".to_string());
                            cx.notify();
                        }).ok();
                        return;
                    }
                    root.update(&mut cx, |root, cx: &mut gpui::Context<GpuiRoot>| {
                        root.fbook_busy = false;
                        root.set_error(format!("leer proyecto: {err:#}"));
                        cx.notify();
                    }).ok();
                    return;
                }

                // Extract the .fbook ZIP into the internal SQLite database
                let fbook_for_import = fbook_path.clone();
                let result = cx.background_executor()
                    .spawn(async move {
                        // Clear old data and recreate fresh schema
                        prepare_empty_project_storage(&db_path, &assets_path)
                            .context("reset project storage")?;
                        // Import ZIP contents into the fresh SQLite
                        import_fbook_file(&fbook_for_import, &db_path, &assets_path)
                            .context("import .fbook")
                    })
                    .await
                    .map_err(|e| format!("abrir proyecto: {e:#}"));

                root.update(&mut cx, |root, cx: &mut gpui::Context<GpuiRoot>| {
                    root.fbook_busy = false;
                    match result {
                        Ok(_) => {
                            root.workspace_active = true;
                            if let Err(err) = root.reload_after_import(cx) {
                                root.set_error(format!("cargar proyecto: {err:#}"));
                                root.workspace_active = false;
                            } else {
                                root.activate_workspace(View::Explorer);
                                root.mark_project_clean();
                            }
                        }
                        Err(err) => {
                            root.set_error(err);
                        }
                    }
                    cx.notify();
                }).ok();
            }
        })
        .detach();

        Ok(())
    }

    fn import_project_backup_path(
        &mut self,
        src_path: PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        let ext = src_path
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase);

        match ext.as_deref() {
            Some("zip") => restore_full_zip_archive(&src_path, &self.db_path, &self.assets_path)?,
            Some("7z") => restore_full_7z_archive(&src_path, &self.db_path, &self.assets_path)?,
            Some("fbook") => {
                self.recreate_empty_project_database()?;
                import_fbook_file(&src_path, &self.db_path, &self.assets_path)?;
                recent_files::add_recent(&src_path);
            }
            _ => {
                std::fs::copy(&src_path, &self.db_path).with_context(|| {
                    format!("copy {} -> {}", src_path.display(), self.db_path.display())
                })?;
            }
        }

        self.reset_in_memory_state();
        self.reload_after_import(cx)?;
        self.activate_workspace(View::Explorer);
        self.current_fbook_path = src_path
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|ext| ext == "fbook")
            .map(|_| src_path.clone());
        self.persist_last_open_project_path(self.current_fbook_path.as_deref());
        self.mark_project_clean();
        self.set_info(format!(
            "Imported backup: {}. Data reloaded.",
            src_path.display()
        ));
        Ok(())
    }

    pub(crate) fn import_backup(&mut self, cx: &mut Context<GpuiRoot>) {
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let backup_path = rfd::AsyncFileDialog::new()
                        .add_filter("Backups", &["sqlite", "db", "zip", "7z"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(backup_path) = backup_path else { return };

                    let default_name =
                        Self::suggested_project_file_name_for_source(&backup_path);
                    let Some(project_path) =
                        Self::pick_project_save_path_async(default_name).await
                    else {
                        return;
                    };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.run_or_queue_project_action(
                            PendingProjectAction::NewProjectFromBackup {
                                project_path,
                                backup_path,
                            },
                            cx,
                        );
                    });
                }
            },
        )
        .detach();
    }

    /// Parse the GEDCOM file, run a dry-run preview, and open the confirmation modal.
    /// Actual DB writes happen only when the user clicks "Importar" in the modal.
    fn import_gedcom_from_path(
        &mut self,
        gedcom_path: PathBuf,
        project_path: PathBuf,
        source_label: String,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        let bytes = std::fs::read(&gedcom_path)
            .with_context(|| format!("leer {}", gedcom_path.display()))?;

        let (lines, individuals, families, _header) =
            familybook::gedcom::parser::parse_gedcom_full(&bytes).context("parsear GEDCOM")?;

        let platform = familybook::gedcom::platform::detect_platform(&lines);

        let preview = db::open_connection(&self.db_path)
            .and_then(|conn| {
                familybook::gedcom::importer::preview_gedcom(
                    &conn,
                    &individuals,
                    &families,
                    platform,
                )
            })
            .context("preview GEDCOM")?;

        self.gedcom_pending_import = Some(crate::gui::GedcomPendingImport {
            gedcom_path,
            project_path,
            source_label,
            preview,
        });
        self.gedcom_conflict_resolutions.clear();

        // Navigate to Explorer so the modal overlay has a real view beneath it.
        self.activate_workspace(View::Explorer);

        cx.notify();
        Ok(())
    }

    /// Called when the user confirms the GEDCOM import preview modal.
    pub(crate) fn confirm_gedcom_import(&mut self, cx: &mut Context<GpuiRoot>) {
        let Some(pending) = self.gedcom_pending_import.take() else {
            return;
        };
        let resolutions = std::mem::take(&mut self.gedcom_conflict_resolutions);

        let bytes = match std::fs::read(&pending.gedcom_path) {
            Ok(b) => b,
            Err(err) => {
                self.set_error(format!("leer GEDCOM: {err:#}"));
                cx.notify();
                return;
            }
        };

        let parse_result = familybook::gedcom::parser::parse_gedcom_full(&bytes);
        let (lines, individuals, families, _header) = match parse_result {
            Ok(r) => r,
            Err(err) => {
                self.set_error(format!("parsear GEDCOM: {err:#}"));
                cx.notify();
                return;
            }
        };

        let platform = familybook::gedcom::platform::detect_platform(&lines);

        let result = db::open_connection(&self.db_path).and_then(|conn| {
            familybook::gedcom::importer::import_gedcom_with_opts(
                &conn,
                &individuals,
                &families,
                &platform,
                &resolutions,
            )
        });

        match result {
            Ok(report) => {
                if let Err(err) = self.seed_project_metadata(
                    &pending.project_path,
                    Some("gedcom"),
                    Some(&pending.source_label),
                ) {
                    self.set_error(format!("metadata GEDCOM: {err:#}"));
                    cx.notify();
                    return;
                }
                self.save_fbook_to_path(pending.project_path.clone(), cx);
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
            Err(err) => {
                self.set_error(format!("importar GEDCOM: {err:#}"));
            }
        }

        cx.notify();
    }

    pub(crate) fn import_gedcom_file(&mut self, cx: &mut Context<GpuiRoot>) {
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let gedcom_path = rfd::AsyncFileDialog::new()
                        .add_filter("GEDCOM", &["ged", "gedcom"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(gedcom_path) = gedcom_path else { return };

                    let default_name =
                        Self::suggested_project_file_name_for_source(&gedcom_path);
                    let Some(project_path) =
                        Self::pick_project_save_path_async(default_name).await
                    else {
                        return;
                    };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.run_or_queue_project_action(
                            PendingProjectAction::NewProjectFromGedcom {
                                project_path,
                                gedcom_path,
                            },
                            cx,
                        );
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn start_familysearch_import_from_startup(&mut self, cx: &mut Context<GpuiRoot>) {
        if self.workspace_active || self.startup_recovery_offer.is_none() {
            return;
        }

        self.set_error(
            i18n::t(self.lang)
                .startup_recovery_resolve_first
                .to_string(),
        );
        cx.notify();
    }

    pub(crate) fn open_recent_fbook(
        &mut self,
        path: PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        if self.workspace_active && self.project_dirty {
            self.pending_project_action =
                Some(PendingProjectAction::OpenProject { project_path: path });
            self.continue_pending_project_action_after_save = false;
            self.layout.confirm_close_project = true;
            cx.notify();
            return Ok(());
        }

        self.open_fbook_from_path(path, false, cx)
    }

    pub(crate) fn close_and_new_project(&mut self, cx: &mut Context<GpuiRoot>) -> Result<()> {
        if self.workspace_active {
            self.reset_in_memory_state();
            self.workspace_active = false;
            self.project_dirty = false;
            self.persist_project_dirty_flag(false);
            cx.notify();
        }
        self.recreate_empty_project_database()
    }

    pub(crate) fn import_fbook(&mut self, cx: &mut Context<GpuiRoot>) {
        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let fbook_path = rfd::AsyncFileDialog::new()
                        .add_filter("FamilyBook", &["fbook"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(fbook_path) = fbook_path else { return };

                    let fbook_display = fbook_path.display().to_string();
                    let result: anyhow::Result<std::path::PathBuf> = cx
                        .background_executor()
                        .spawn({
                            let db_path = db_path.clone();
                            let assets_path = assets_path.clone();
                            async move {
                                let backup = backup_before_fbook_import(&db_path, &assets_path)?;
                                import_fbook_file(&fbook_path, &db_path, &assets_path)?;
                                Ok(backup)
                            }
                        })
                        .await;

                    let _ = this.update(&mut cx, |this, cx| {
                        match result {
                            Ok(backup) => {
                                this.reset_in_memory_state();
                                if let Err(e) = this.reload_after_import(cx) {
                                    this.set_error(format!("import fbook reload: {e:#}"));
                                } else {
                                    this.activate_workspace(View::Explorer);
                                    this.set_info(format!(
                                        "Imported {}. If something went wrong, backups are in: {}",
                                        fbook_display,
                                        backup.display()
                                    ));
                                }
                            }
                            Err(e) => this.set_error(format!("import fbook: {e:#}")),
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }
}
