use super::*;

impl GpuiRoot {
    pub(crate) fn export_svg_to_path(&mut self, path: &std::path::Path) -> Result<()> {
        crate::tree_export::export_svg(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            path,
        )
        .with_context(|| format!("exportar svg {}", path.display()))?;

        let _ = open::that_detached(path);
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

        let _ = open::that_detached(path);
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
        let _ = open::that_detached(&path);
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
        let _ = open::that_detached(&path);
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
        let _ = open::that_detached(&path);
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
        let _ = open::that_detached(&path);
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
        let _ = open::that_detached(&path);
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

        let _ = open::that_detached(&path);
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
            return;
        };

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();

        self.fbook_busy = true;
        self.set_info(i18n::t(self.lang).status_exporting_fbook.to_string());
        cx.notify();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result: anyhow::Result<(
                        familybook::fbook::export::FbookManifest,
                        PathBuf,
                    )> = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)
                                .with_context(|| format!("open db {}", db_path.display()))?;
                            familybook::fbook::export::export_fbook(&conn, &assets_path, &out_path)
                                .map(|m| (m, out_path))
                        })
                        .await;

                    this.update(
                        &mut cx,
                        |this: &mut GpuiRoot, cx: &mut Context<GpuiRoot>| {
                            this.fbook_busy = false;
                            match result {
                                Ok((manifest, path)) => {
                                    this.current_fbook_path = Some(path.clone());
                                    let _ = open::that_detached(&path);
                                    let t = i18n::t(this.lang);
                                    this.set_info(format!(
                                        "{}: {} ({} personas, {} archivos): {}",
                                        t.status_fbook_exported,
                                        manifest.root_person_name.as_deref().unwrap_or(""),
                                        manifest.persons_count,
                                        manifest.media_count,
                                        path.display()
                                    ));
                                }
                                Err(e) => this.set_error(format!("export .fbook: {e:#}")),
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

    /// Quick-save to an existing path (no file picker).
    pub(crate) fn save_fbook_to_path(
        &mut self,
        out_path: std::path::PathBuf,
        cx: &mut Context<GpuiRoot>,
    ) {
        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();

        self.fbook_busy = true;
        self.set_info(i18n::t(self.lang).status_saving_project.to_string());
        cx.notify();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let save_path = out_path.clone();
                    let result: anyhow::Result<(
                        familybook::fbook::export::FbookManifest,
                        PathBuf,
                    )> = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)
                                .with_context(|| format!("open db {}", db_path.display()))?;
                            familybook::fbook::export::export_fbook(&conn, &assets_path, &out_path)
                                .map(|m| (m, out_path))
                        })
                        .await;

                    this.update(
                        &mut cx,
                        |this: &mut GpuiRoot, cx: &mut Context<GpuiRoot>| {
                            this.fbook_busy = false;
                            match result {
                                Ok((manifest, path)) => {
                                    this.current_fbook_path = Some(path.clone());
                                    this.set_info(format!(
                                        "Guardado: {} ({} personas): {}",
                                        manifest.root_person_name.as_deref().unwrap_or(""),
                                        manifest.persons_count,
                                        save_path.display()
                                    ));
                                }
                                Err(e) => this.set_error(format!("guardar .fbook: {e:#}")),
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

    pub(crate) fn restore_auto_backup(&mut self, backup_path: PathBuf) -> Result<()> {
        self.auto_backup_restore_confirm = None;
        restore_full_zip_archive(&backup_path, &self.db_path, &self.assets_path)?;

        self.reset_in_memory_state();
        self.reload_after_import()
            .context("reload after auto backup restore")?;

        self.set_info(format!(
            "Automatic backup restored: {}. Data reloaded.",
            backup_path.display()
        ));
        Ok(())
    }
}
