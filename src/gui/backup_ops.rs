use super::*;

// ── SHA-256 sidecar helpers ───────────────────────────────────────────────────

/// Outcome of checking a `.fbook.sha256` sidecar file.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Sha256Verify {
    /// Sidecar exists and hash matches the file on disk.
    Ok,
    /// Sidecar present but hash does not match (possible corruption).
    Mismatch { expected: String, actual: String },
    /// No sidecar file found — cannot verify.
    NoSidecar,
}

/// Compute SHA-256 of `path` and write the hex digest to `{path}.sha256`.
/// Returns the lowercase hex digest on success.
pub(crate) fn write_sha256_sidecar(path: &std::path::Path) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file =
        std::fs::File::open(path).with_context(|| format!("sha256 open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let hex = format!("{:x}", hasher.finalize());
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let sidecar = format!("{hex}  {fname}\n");
    let sidecar_path = sidecar_path_for(path);
    std::fs::write(&sidecar_path, sidecar)
        .with_context(|| format!("sha256 write {}", sidecar_path.display()))?;
    Ok(hex)
}

/// Return the sidecar path for a given `.fbook` file: `{path}.sha256`.
fn sidecar_path_for(path: &std::path::Path) -> std::path::PathBuf {
    let mut p = path.to_path_buf().into_os_string();
    p.push(".sha256");
    std::path::PathBuf::from(p)
}

/// Verify the SHA-256 sidecar file for `path`, if it exists.
#[allow(dead_code)]
pub(crate) fn verify_sha256_sidecar(path: &std::path::Path) -> Sha256Verify {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let sidecar_path = sidecar_path_for(path);
    let Ok(sidecar_content) = std::fs::read_to_string(&sidecar_path) else {
        return Sha256Verify::NoSidecar;
    };
    let expected = sidecar_content
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    if expected.is_empty() {
        return Sha256Verify::NoSidecar;
    }

    let Ok(mut file) = std::fs::File::open(path) else {
        return Sha256Verify::NoSidecar;
    };
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let Ok(n) = file.read(&mut buf) else { break };
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = format!("{:x}", hasher.finalize());

    if actual == expected {
        Sha256Verify::Ok
    } else {
        Sha256Verify::Mismatch { expected, actual }
    }
}

impl GpuiRoot {
    fn queue_or_start_project_save(
        &mut self,
        path: PathBuf,
        kind: ProjectSaveRequestKind,
        cx: &mut Context<GpuiRoot>,
    ) {
        if self.fbook_busy && self.project_save_state == ProjectSaveState::Saving {
            self.queue_project_save(path, kind);
            return;
        }

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();
        let requested_seq = self.begin_project_save_seq();

        self.fbook_busy = true;
        match kind {
            ProjectSaveRequestKind::Export => {
                self.set_info(i18n::t(self.lang).status_exporting_fbook);
            }
            ProjectSaveRequestKind::Save => {
                self.set_info(i18n::t(self.lang).status_saving_project);
            }
        }
        cx.notify();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let save_path = path.clone();
                    let result: anyhow::Result<(
                        familybook::fbook::FbookManifest,
                        PathBuf,
                        ProjectSaveRequestKind,
                        u64,
                    )> = cx
                        .background_executor()
                        .spawn(async move {
                            let manifest = familybook::application::ProjectService::new(
                                &db_path,
                                &assets_path,
                            )
                            .export(&path)?;
                            // Write SHA-256 sidecar — non-fatal if it fails.
                            if let Err(e) = write_sha256_sidecar(&path) {
                                log::warn!("sha256 sidecar write failed: {e:#}");
                            }
                            Ok((manifest, path, kind, requested_seq))
                        })
                        .await;

                    this.update(
                        &mut cx,
                        |this: &mut GpuiRoot, cx: &mut Context<GpuiRoot>| {
                            this.fbook_busy = false;
                            match result {
                                Ok((manifest, saved_path, saved_kind, saved_seq)) => {
                                    recent_files::add_recent(&saved_path);
                                    this.current_fbook_path = Some(saved_path.clone());
                                    this.startup_recovery_offer = None;
                                    this.workspace_recovery_mode = false;
                                    this.persist_last_open_project_path(Some(&saved_path));

                                    let is_clean = this.finish_project_save_seq(saved_seq);
                                    if matches!(saved_kind, ProjectSaveRequestKind::Export) {
                                        if let Err(e) = open::that_detached(&saved_path) {
                                            log::warn!("failed to open exported file in OS: {e:#}");
                                        }
                                    }

                                    let t = i18n::t(this.lang);
                                    match saved_kind {
                                        ProjectSaveRequestKind::Export => {
                                            this.set_info(format!(
                                                "{}: {} ({} personas, {} archivos): {}",
                                                t.status_fbook_exported,
                                                manifest.root_person_name.as_deref().unwrap_or(""),
                                                manifest.persons_count,
                                                manifest.media_count,
                                                saved_path.display()
                                            ));
                                        }
                                        ProjectSaveRequestKind::Save => {
                                            this.set_info(format!(
                                                "Guardado: {} ({} personas): {}",
                                                manifest.root_person_name.as_deref().unwrap_or(""),
                                                manifest.persons_count,
                                                save_path.display()
                                            ));
                                        }
                                    }

                                    if let Some(next_save) = this.take_pending_project_save() {
                                        this.queue_or_start_project_save(
                                            next_save.path,
                                            next_save.kind,
                                            cx,
                                        );
                                        return;
                                    }

                                    if !is_clean
                                        && this.continue_pending_project_action_after_save
                                        && let Some(path) = this.current_fbook_path.clone()
                                    {
                                        this.queue_or_start_project_save(
                                            path,
                                            ProjectSaveRequestKind::Save,
                                            cx,
                                        );
                                        return;
                                    }

                                    if is_clean {
                                        this.resume_pending_project_action_after_save(cx);
                                    }
                                }
                                Err(e) => {
                                    this.clear_pending_project_action();
                                    this.pending_project_save = None;
                                    this.mark_project_save_failed();
                                    this.set_error(format!("guardar .fbook: {e:#}"));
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
    }

    pub(crate) fn export_svg_to_path(&mut self, path: &std::path::Path) -> Result<()> {
        crate::tree_export::export_svg(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            path,
        )
        .with_context(|| format!("exportar svg {}", path.display()))?;

        if let Err(e) = open::that_detached(path) {
            log::warn!("failed to open svg in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_svg_exported, path.display()));
        Ok(())
    }

    pub(crate) fn export_pdf_to_path(&mut self, path: &std::path::Path) -> Result<()> {
        crate::tree_export::export_pdf(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            path,
        )
        .with_context(|| format!("exportar pdf {}", path.display()))?;

        if let Err(e) = open::that_detached(path) {
            log::warn!("failed to open pdf in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_pdf_exported, path.display()));
        Ok(())
    }

    /// Legacy synchronous export — only safe to call outside any animation context.
    pub(crate) fn export_svg(&mut self) -> Result<()> {
        let Some(path) = pick_save_path("familybook-tree.svg") else {
            return Ok(());
        };
        self.export_svg_to_path(&path)
    }

    pub(crate) fn export_pdf(&mut self) -> Result<()> {
        let Some(path) = pick_save_path("familybook-tree.pdf") else {
            return Ok(());
        };
        self.export_pdf_to_path(&path)
    }

    pub(crate) fn print_tree(&mut self) -> Result<()> {
        let path = std::env::temp_dir().join("familybook-tree-print.pdf");
        crate::tree_export::export_pdf(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            &path,
        )
        .with_context(|| format!("generar pdf para imprimir {}", path.display()))?;
        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(t.status_pdf_opened.to_string());
        Ok(())
    }

    pub(crate) fn export_gedcom(&mut self) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("familybook.ged")
            .add_filter("GEDCOM", &["ged", "gedcom"])
            .save_file()
        else {
            return Ok(());
        };

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let bytes = familybook::gedcom::exporter::export_gedcom(&conn).context("export gedcom")?;
        std::fs::write(&path, bytes).with_context(|| format!("write {}", path.display()))?;
        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_gedcom_exported, path.display()));
        Ok(())
    }

    pub(crate) fn backup_db_sqlite(&mut self) -> Result<()> {
        let source_name = self
            .db_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("familybook.sqlite");
        let default_name = format!("backup-{source_name}");
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("SQLite", &["sqlite", "db"])
            .save_file()
        else {
            return Ok(());
        };

        std::fs::copy(&self.db_path, &path)
            .with_context(|| format!("copy {} -> {}", self.db_path.display(), path.display()))?;
        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_backup_sqlite, path.display()));
        Ok(())
    }

    pub(crate) fn backup_full_zip(&mut self) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("familybook-backup.zip")
            .add_filter("ZIP", &["zip"])
            .save_file()
        else {
            return Ok(());
        };

        backup_full_zip_archive(&self.db_path, &self.assets_path, &path)?;
        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_backup_zip, path.display()));
        Ok(())
    }

    pub(crate) fn backup_full_7z(&mut self) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("familybook-backup.7z")
            .add_filter("7z", &["7z"])
            .save_file()
        else {
            return Ok(());
        };

        backup_full_7z_archive(&self.db_path, &self.assets_path, &path)?;
        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_backup_7z, path.display()));
        Ok(())
    }

    /// Export the book markdown as PDF via pandoc, presenting a save-file dialog.
    pub(crate) fn export_book_pdf(&mut self) -> Result<()> {
        let Some(md) = self.book_markdown.clone() else {
            anyhow::bail!("book not yet generated — reload it first");
        };

        let Some(path) = pick_save_path("familybook.pdf") else {
            return Ok(());
        };

        let pandoc = "/opt/homebrew/bin/pandoc";
        if !std::path::Path::new(pandoc).exists() {
            anyhow::bail!("pandoc not available at {pandoc}");
        }

        use std::io::Write;
        let mut child = std::process::Command::new(pandoc)
            .args([
                "-f",
                "markdown",
                "-o",
                path.to_str().unwrap_or("familybook.pdf"),
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("start pandoc")?;

        if let Some(stdin) = child.stdin.as_mut() {
            stdin
                .write_all(md.as_bytes())
                .context("write markdown to pandoc stdin")?;
        }

        let status = child.wait().context("wait for pandoc")?;
        if !status.success() {
            anyhow::bail!("pandoc exited with status: {status}");
        }

        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.book_pdf_saved, path.display()));
        Ok(())
    }

    /// Exporta el libro en el formato seleccionado en BookConfig (F8).
    pub(crate) fn export_book_with_format(&mut self) -> Result<()> {
        use crate::gui::state::book_state::{BookExportMode, BookOutputFormat};

        let Some(md) = self.book_markdown.clone() else {
            anyhow::bail!("book not yet generated");
        };

        let pandoc = "/opt/homebrew/bin/pandoc";
        if !std::path::Path::new(pandoc).exists() {
            anyhow::bail!("pandoc not available at {pandoc}");
        }

        let output_format = self.book_config.output_format;
        let export_mode = self.book_config.export_mode;

        let (default_name, pandoc_format) = match output_format {
            BookOutputFormat::Pdf  => ("familybook.pdf",  "pdf"),
            BookOutputFormat::Word => ("familybook.docx", "docx"),
            BookOutputFormat::Epub => ("familybook.epub", "epub"),
        };

        // Use pre-chosen path (set before async generation) or show file picker.
        let path = if let Some(p) = self.book_export_path.take() {
            p
        } else {
            let Some(p) = pick_save_path(default_name) else {
                return Ok(());
            };
            p
        };

        let path_str = path.to_str().unwrap_or(default_name).to_string();

        let mut args: Vec<String> = vec![
            "--standalone".into(),
            "-f".into(), "markdown".into(),
            "-t".into(), pandoc_format.into(),
            "-o".into(), path_str.clone(),
        ];

        // PDF engine — tectonic available locally, no pdflatex needed
        if output_format == BookOutputFormat::Pdf {
            args.push("--pdf-engine=tectonic".into());
        }

        // Mode-specific options
        match export_mode {
            BookExportMode::Print => {
                args.extend([
                    "--variable=geometry:margin=2.5cm".into(),
                    "--variable=fontsize:12pt".into(),
                    "--variable=linestretch:1.5".into(),
                ]);
            }
            BookExportMode::Editable => {
                if output_format == BookOutputFormat::Pdf {
                    args.extend([
                        "--variable=colorlinks:true".into(),
                        "--variable=linkcolor:blue".into(),
                    ]);
                }
            }
            BookExportMode::TechnicalWithAppendix => {
                args.extend([
                    "--toc".into(),
                    "--toc-depth=2".into(),
                    "--number-sections".into(),
                ]);
            }
            BookExportMode::SummaryToShare => {
                args.extend([
                    "--variable=fontsize:10pt".into(),
                    "--variable=geometry:margin=1.5cm".into(),
                ]);
            }
            BookExportMode::Reading | BookExportMode::Epub => {}
        }

        use std::io::Write;
        let mut child = std::process::Command::new(pandoc)
            .args(&args)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("start pandoc")?;

        if let Some(stdin) = child.stdin.as_mut() {
            stdin.write_all(md.as_bytes()).context("write markdown to pandoc")?;
        }

        let status = child.wait().context("wait for pandoc")?;
        if !status.success() {
            anyhow::bail!("pandoc exited with status: {status}");
        }

        if let Err(e) = open::that_detached(&path) {
            log::warn!("failed to open path in OS: {e:#}");
        }
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.book_pdf_saved, path.display()));
        Ok(())
    }

    pub(crate) fn export_fbook(&mut self, cx: &mut Context<GpuiRoot>) {
        let default_name = {
            use std::time::{SystemTime, UNIX_EPOCH};
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let days = secs / 86_400;
            let (y, mo, d) = familybook::fbook::export::days_to_ymd_pub(days);
            format!("proyecto-{y:04}-{mo:02}-{d:02}.fbook")
        };
        let Some(out_path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("FamilyBook Project", &["fbook"])
            .save_file()
        else {
            self.clear_pending_project_action();
            return;
        };
        self.queue_or_start_project_save(out_path, ProjectSaveRequestKind::Export, cx);
    }

    /// Quick-save to an existing path (no file picker).
    pub(crate) fn save_fbook_to_path(
        &mut self,
        out_path: std::path::PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) {
        self.queue_or_start_project_save(out_path, ProjectSaveRequestKind::Save, cx);
    }

    pub(crate) fn restore_auto_backup(
        &mut self,
        backup_path: PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) -> Result<()> {
        self.auto_backup_restore_confirm = None;
        restore_full_zip_archive(&backup_path, &self.db_path, &self.assets_path)?;

        self.reset_in_memory_state();
        self.reload_after_import(cx)
            .context("reload after auto backup restore")?;
        self.activate_workspace(View::Explorer);
        self.current_fbook_path = None;
        self.workspace_recovery_mode = true;
        self.persist_last_open_project_path(None);
        self.mark_project_dirty();

        self.set_info(format!(
            "Automatic backup restored: {}. Data reloaded.",
            backup_path.display()
        ));
        Ok(())
    }
}
