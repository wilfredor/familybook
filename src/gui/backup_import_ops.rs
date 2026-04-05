use super::*;

impl GpuiRoot {
    fn metadata_has_value(conn: &rusqlite::Connection, key: &str) -> Result<bool> {
        Ok(db::metadata::get(conn, key)?
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false))
    }

    fn set_metadata_if_missing(
        conn: &rusqlite::Connection,
        key: &str,
        value: &str,
    ) -> Result<()> {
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

    fn pick_project_save_path(default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("FamilyBook Project", &["fbook"])
            .save_file()
            .map(Self::ensure_fbook_extension)
    }

    pub(crate) fn startup_recovery_blocks_project_replacement(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> bool {
        if self.workspace_active || self.startup_recovery_offer.is_none() {
            return false;
        }

        self.set_error(i18n::t(self.lang).startup_recovery_resolve_first.to_string());
        cx.notify();
        true
    }

    pub(crate) fn discard_startup_recovery(&mut self) {
        self.startup_recovery_offer = None;
        self.workspace_recovery_mode = false;
        self.persist_project_dirty_flag(false);
        self.set_info(i18n::t(self.lang).startup_recovery_discarded.to_string());
    }

    pub(crate) fn request_app_quit(&mut self, cx: &mut Context<GpuiRoot>) {
        if self.confirm_close_project {
            cx.notify();
            return;
        }

        if self.fbook_busy && self.project_save_state == ProjectSaveState::Saving {
            self.set_error(i18n::t(self.lang).status_wait_save_before_quit.to_string());
            cx.notify();
            return;
        }

        self.run_or_queue_project_action(PendingProjectAction::QuitApp, cx);
    }

    pub(crate) fn should_allow_window_close(&mut self, cx: &mut Context<GpuiRoot>) -> bool {
        if self.confirm_close_project {
            cx.notify();
            return false;
        }

        if self.fbook_busy && self.project_save_state == ProjectSaveState::Saving {
            self.set_error(i18n::t(self.lang).status_wait_save_before_quit.to_string());
            cx.notify();
            return false;
        }

        if self.workspace_active && self.project_dirty {
            self.pending_project_action = Some(PendingProjectAction::QuitApp);
            self.continue_pending_project_action_after_save = false;
            self.confirm_close_project = true;
            cx.notify();
            return false;
        }

        true
    }

    pub(crate) fn open_saved_project_from_recovery(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        let Some(offer) = self.startup_recovery_offer.as_ref() else {
            return Ok(());
        };
        let Some(path) = offer.resume_save_path() else {
            anyhow::bail!("no saved project path is available for this recovery");
        };

        self.begin_open_fbook_flow(path, cx);
        Ok(())
    }

    pub(crate) fn resume_startup_recovery(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        let Some(offer) = self.startup_recovery_offer.take() else {
            return Ok(());
        };

        self.reset_in_memory_state();
        self.activate_workspace(View::Explorer);
        self.current_fbook_path = offer.resume_save_path();
        self.workspace_recovery_mode = self.current_fbook_path.is_none();
        self.persist_last_open_project_path(self.current_fbook_path.as_deref());

        self.project_dirty = false;
        self.project_save_state = ProjectSaveState::Idle;
        self.project_dirty_seq = 0;
        self.project_saved_seq = 0;
        self.project_active_save_seq = None;
        self.pending_project_save = None;
        self.mark_project_dirty();

        self.reload_after_import(cx)?;
        self.set_info(format!(
            "{}: {}",
            i18n::t(self.lang).startup_recovery_loaded,
            offer.project_title
        ));
        cx.notify();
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
            self.confirm_close_project = true;
            cx.notify();
            return;
        }

        self.execute_project_action(action, cx);
    }

    pub(crate) fn resume_pending_project_action_after_save(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) {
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
        self.confirm_close_project = false;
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
                if let Err(err) = self.import_gedcom_from_path(
                    gedcom_path,
                    project_path,
                    source_label,
                    cx,
                ) {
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
                if let Err(err) = self.seed_project_metadata(
                    &project_path,
                    Some("backup"),
                    Some(&source_label),
                ) {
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
        let Some(project_path) = Self::pick_project_save_path(&Self::default_project_file_name())
        else {
            return;
        };

        self.run_or_queue_project_action(
            PendingProjectAction::NewEmptyProject { project_path },
            cx,
        );
    }

    fn begin_open_fbook_flow(
        &mut self,
        project_path: PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) {
        self.run_or_queue_project_action(PendingProjectAction::OpenProject { project_path }, cx);
    }

    fn open_fbook_from_path(
        &mut self,
        src_path: PathBuf,
        allow_preimport_backup: bool,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        if !src_path.exists() {
            anyhow::bail!("El archivo ya no existe: {}", src_path.display());
        }

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();
        let workspace_active = allow_preimport_backup && self.workspace_active;

        self.fbook_busy = true;
        self.notice = None;
        cx.notify();

        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let src = src_path.clone();
                    let result: anyhow::Result<crate::gui::backup_ops::Sha256Verify> = cx
                        .background_executor()
                        .spawn(async move {
                            if workspace_active
                                && let Err(e) = backup_before_fbook_import(&db_path, &assets_path)
                            {
                                log::warn!("pre-import backup failed (continuing): {e:#}");
                            }
                            prepare_empty_project_storage(&db_path, &assets_path)?;
                            import_fbook_file(&src, &db_path, &assets_path)?;
                            // Verify SHA-256 sidecar after successful import.
                            Ok(crate::gui::backup_ops::verify_sha256_sidecar(&src))
                        })
                        .await;

                    this.update(
                        &mut cx,
                        |this: &mut GpuiRoot, cx: &mut Context<GpuiRoot>| {
                            this.fbook_busy = false;
                            let sha_verify = match result {
                                Err(e) => {
                                    this.set_error(format!("abrir proyecto: {e:#}"));
                                    cx.notify();
                                    return;
                                }
                                Ok(v) => v,
                            };

                            recent_files::add_recent(&src_path);
                            this.activate_workspace(View::Explorer);
                            this.current_fbook_path = Some(src_path.clone());
                            this.startup_recovery_offer = None;
                            this.workspace_recovery_mode = false;
                            this.persist_last_open_project_path(Some(&src_path));
                            this.mark_project_clean();
                            if let Err(err) = this.seed_project_metadata(
                                &src_path,
                                Some("opened_existing"),
                                Some(&Self::source_label_from_path(&src_path)),
                            ) {
                                log::warn!("seed opened-existing metadata failed: {err:#}");
                            }
                            this.reset_in_memory_state();
                            if let Err(e) = this.reload_after_import(cx) {
                                this.set_error(format!("reload after import: {e:#}"));
                                cx.notify();
                                return;
                            }

                            match sha_verify {
                                crate::gui::backup_ops::Sha256Verify::Mismatch {
                                    ref expected,
                                    ref actual,
                                } => {
                                    this.set_error(format!(
                                        "⚠ SHA-256 no coincide — el archivo puede estar corrupto. \
                                         Esperado: {}…  Actual: {}…  ({})",
                                        &expected[..8.min(expected.len())],
                                        &actual[..8.min(actual.len())],
                                        src_path.display()
                                    ));
                                }
                                _ => {
                                    // Ok or NoSidecar — no notice needed, project is open.
                                    this.notice = None;
                                }
                            }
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

    pub(crate) fn import_backup(&mut self, cx: &mut Context<GpuiRoot>) -> Result<()> {
        let Some(backup_path) = rfd::FileDialog::new()
            .add_filter("Backups", &["sqlite", "db", "zip", "7z"])
            .pick_file()
        else {
            return Ok(());
        };

        let default_name = Self::suggested_project_file_name_for_source(&backup_path);
        let Some(project_path) = Self::pick_project_save_path(&default_name) else {
            return Ok(());
        };

        self.run_or_queue_project_action(
            PendingProjectAction::NewProjectFromBackup {
                project_path,
                backup_path,
            },
            cx,
        );

        Ok(())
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
            familybook::gedcom::parser::parse_gedcom_full(&bytes)
                .context("parsear GEDCOM")?;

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

    /// Open a file picker, read the GEDCOM file, parse and import it.
    pub(crate) fn import_gedcom_file(&mut self, cx: &mut Context<GpuiRoot>) {
        let Some(gedcom_path) = rfd::FileDialog::new()
            .add_filter("GEDCOM", &["ged", "gedcom"])
            .pick_file()
        else {
            return;
        };

        let default_name = Self::suggested_project_file_name_for_source(&gedcom_path);
        let Some(project_path) = Self::pick_project_save_path(&default_name) else {
            return;
        };

        self.run_or_queue_project_action(
            PendingProjectAction::NewProjectFromGedcom {
                project_path,
                gedcom_path,
            },
            cx,
        );
    }

    pub(crate) fn start_familysearch_import_from_startup(&mut self, cx: &mut Context<GpuiRoot>) {
        let was_active = self.workspace_active;
        if !was_active {
            let Some(project_path) =
                Self::pick_project_save_path(&Self::default_project_file_name())
            else {
                return;
            };

            if let Err(err) = self.recreate_empty_project_database() {
                self.set_error(format!("preparar proyecto para FamilySearch: {err:#}"));
                cx.notify();
                return;
            }

            self.reset_in_memory_state();
            self.current_fbook_path = Some(project_path.clone());
            self.persist_last_open_project_path(Some(&project_path));
            self.sync_project_root_inputs(cx);
            self.sync.loaded = true;
            self.activate_workspace(View::Sync);
            if let Err(err) =
                self.seed_project_metadata(&project_path, Some("familysearch"), Some("FamilySearch"))
            {
                self.set_error(format!("metadata FamilySearch: {err:#}"));
                cx.notify();
                return;
            }
            self.save_fbook_to_path(project_path, cx);
            cx.notify();
            return;
        }

        self.activate_workspace(View::Sync);
        if was_active {
            self.load_sync_if_needed(cx);
        }
        cx.notify();
    }

    /// Open a specific .fbook file directly (like ImportFbook but with path given).
    pub(crate) fn open_recent_fbook(
        &mut self,
        path: std::path::PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        if !path.exists() {
            anyhow::bail!("El archivo ya no existe: {}", path.display());
        }
        self.begin_open_fbook_flow(path, cx);
        Ok(())
    }

    /// Delete the current project data and create a fresh empty database.
    pub(crate) fn close_and_new_project(
        &mut self,
        cx: &mut Context<GpuiRoot>,
    ) -> anyhow::Result<()> {
        // Backup current data before wiping
        if self.workspace_active
            && let Err(e) = backup_before_fbook_import(&self.db_path, &self.assets_path)
        {
            log::warn!("backup before new project failed: {e:#}");
        }
        self.recreate_empty_project_database()?;
        self.reset_in_memory_state();
        self.activate_workspace(View::Explorer);
        self.startup_recovery_offer = None;
        self.workspace_recovery_mode = false;
        self.current_fbook_path = None;
        self.persist_last_open_project_path(None);
        self.mark_project_clean();
        if let Err(e) = self.reload_after_import(cx) {
            log::warn!("reload after new project: {e:#}");
        }
        self.sync.loaded = true;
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
        self.begin_open_fbook_flow(src_path, cx);
        Ok(())
    }
}

impl GpuiRoot {
    /// Clear all derived in-memory state so a fresh data source can be loaded.
    pub(crate) fn reset_in_memory_state(&mut self) {
        self.tree.zoom = 1.0;
        self.tree.pan_x = 0.0;
        self.tree.pan_y = 0.0;
        self.tree.tree_w = 0.0;
        self.tree.tree_h = 0.0;
        self.tree.dragging = false;
        self.tree.drag_moved = false;
        self.tree.drag_button = None;
        self.tree.drag_start_cursor = None;
        self.tree.drag_start_pan_x = 0.0;
        self.tree.drag_start_pan_y = 0.0;
        self.tree.pan_target_x = 0.0;
        self.tree.pan_target_y = 0.0;
        self.tree.pan_animating = false;
        self.tree.expanded_siblings.clear();
        self.tree.siblings_cache.clear();
        self.tree.expanded_ancestors.clear();
        self.tree.ancestors_cache.clear();
        self.tree.collapsed_ancestors_nodes.clear();
        self.tree.expanded_children_nodes.clear();
        self.tree.children_cache.clear();
        self.tree.collapsed_children_nodes.clear();
        self.tree.active_spouse_id = None;
        self.tree.spouse_menu_open = false;
        self.tree.expanded_spouses.clear();
        self.tree.spouses_cache.clear();
        self.tree.node_spouse_menu_open = None;
        self.tree.node_spouses_available.clear();
        self.tree.couple_children_cache.clear();
        self.tree.last_auto_enriched_root = None;
        self.tree.layout_combo_open = false;
        self.tree.node_add_menu_open = None;
        self.tree.hovered_node_idx = None;
        self.tree.highlighted_path_ids.clear();
        self.tree.layout_prev = None;
        self.tree.layout_target = None;
        self.tree.layout_anim_t = 0.0;
        self.tree.layout_animating = false;
        self.tree.family_tree = None;
        self.tree.pedigree = None;
        self.tree.layout = None;
        self.explorer.person_lookup.clear();
        self.explorer.root_person_id.clear();
        self.explorer.selected_person_id = None;
        self.explorer.people_lookup_loading = false;
        self.explorer.person_detail = None;
        self.explorer.person_detail_loading = false;
        self.explorer.person_nav_history.clear();
        self.explorer.person_media.clear();
        self.explorer.person_media_filter = 0;
        self.explorer.person_media_page = 0;
        self.explorer.person_media_selected_key = None;
        self.explorer.person_notes.clear();
        self.explorer.person_sources.clear();
        self.explorer.person_memories.clear();
        self.explorer.person_timeline.clear();
        self.explorer.people_page = 0;
        self.explorer.people_last_filter.clear();
        self.explorer.hovered_relative = None;
        self.explorer.expanded_historical_events.clear();
        self.explorer.hovered_media_blob = None;
        self.explorer.confirm_delete_media_blob = None;
        self.explorer.person_media_blobs.clear();
        self.explorer.media_blob_cache.clear();
        self.explorer.profile_blob_id = None;
        self.explorer.portrait_blob_path = None;
        self.explorer.person_delete_confirm = None;
        self.explorer.rel_delete_confirm = None;
        self.explorer.person_form = None;
        self.rel_link.mode = None;
        self.conn.result = None;
        self.conn.loading = false;
        self.conn.source_id = None;
        self.conn.target_id = None;
        self.conn.hub_id = None;
        self.conn.hub_people.clear();
        self.conn.hub_result = None;
        self.conn.hub_loading = false;
        self.historical.loaded = false;
        self.historical.loading = false;
        self.historical.events.clear();
        self.historical.form_show = false;
        self.map_people.clear();
        self.map_people_loaded = false;
        self.tree.descendants = None;
        self.dedupe_loaded = false;
        self.dedupe_loading = false;
        self.dedupe_page = 0;
        self.dedupe_candidates.clear();
        self.sync.loaded = false;
        self.sync.loading = false;
        self.sync.runs.clear();
        self.sync.queue_count = 0;
        self.sync.stub_count = 0;
        self.sync.progress_completed = 0;
        self.sync.progress_total = 0;
        self.sync.progress_detail.clear();
        self.sync.log.clear();
        self.sync.log_next_id = 1;
        self.sync.poller_running = false;
        self.fs.fs_connected = false;
        self.fs.fs_username = None;
        self.fs.fs_pending_auth = None;
        self.fs.fs_auth_in_progress = false;
        self.fs.fs_auth_rx = None;
        self.fs.fs_auth_poller_running = false;
        self.fs.fs_callback_rx = None;
        self.fs.fs_auto_callback_received = false;
        self.fs.fs_pending_auth_started = None;
        self.book_loaded = false;
        self.book_loading = false;
        self.book_markdown = None;
        self.book_structured = None;
        self.book_selected_pid = None;
        self.db_status = None;
        self.db_status_loading = false;
        self.dna.loaded = false;
        self.dna.person_id = None;
        self.dna.summary = None;
        self.dna.ethnicity = None;
        self.dna.matches = None;
        self.dna.painter = None;
        self.dna.haplogroups = None;
        self.dna.traits = None;
        self.global_search_open = false;
        self.wizard_import_menu_open = false;
        self.showing_recent_fbooks = false;
        self.confirm_close_project = false;
        self.pending_project_action = None;
        self.continue_pending_project_action_after_save = false;
        self.workspace_recovery_mode = false;
        self.gedcom_pending_import = None;
        self.gedcom_conflict_resolutions.clear();
    }

    fn sync_project_root_inputs(&mut self, cx: &mut Context<GpuiRoot>) {
        let value = self.explorer.root_person_id.clone();
        self.sync.input_root.update(cx, |input, _| {
            input.set_content(value.clone());
        });
        self.fs.settings_root_input.update(cx, |input, _| {
            input.set_content(value.clone());
        });
    }

    /// Reload people lookup, tree, and selected-person detail after a data change.
    pub(crate) fn reload_after_import(&mut self, cx: &mut Context<GpuiRoot>) -> Result<()> {
        self.load_people_lookup()
            .context("reload people after import")?;
        self.sync_project_root_inputs(cx);
        if let Err(err) = self.refresh_fs_session_state() {
            log::warn!("reload FamilySearch session state: {err:#}");
            self.fs.fs_connected = false;
            self.fs.fs_username = None;
        }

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
                self.apply_person_detail_snapshot(snap, cx);
            }
        } else {
            self.explorer.person_detail = None;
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

fn prepare_empty_project_storage(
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
