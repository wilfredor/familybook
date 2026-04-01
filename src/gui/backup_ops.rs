use super::*;

impl GpuiRoot {

    pub(crate) fn export_svg(&mut self) -> Result<()> {
        let Some(path) = pick_save_path("familybook-tree.svg") else {
            return Ok(());
        };

        crate::tree_export::export_svg(self.tree.pedigree.as_ref(), self.tree.family_tree.as_ref(), &path)
            .with_context(|| format!("exportar svg {}", path.display()))?;

        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_svg_exported, path.display()));
        Ok(())
    }

    pub(crate) fn export_pdf(&mut self) -> Result<()> {
        let Some(path) = pick_save_path("familybook-tree.pdf") else {
            return Ok(());
        };

        crate::tree_export::export_pdf(self.tree.pedigree.as_ref(), self.tree.family_tree.as_ref(), &path)
            .with_context(|| format!("exportar pdf {}", path.display()))?;

        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_pdf_exported, path.display()));
        Ok(())
    }

    pub(crate) fn print_tree(&mut self) -> Result<()> {
        let path = std::env::temp_dir().join("familybook-tree-print.pdf");
        crate::tree_export::export_pdf(self.tree.pedigree.as_ref(), self.tree.family_tree.as_ref(), &path)
            .with_context(|| format!("generar pdf para imprimir {}", path.display()))?;
        let _ = open::that_detached(&path);
        self.set_info("PDF de impresion abierto en el visor del sistema".to_string());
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

    pub(crate) fn import_backup(&mut self) -> Result<()> {
        let Some(src_path) = rfd::FileDialog::new()
            .add_filter("Backups", &["sqlite", "db", "zip", "7z"])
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
            _ => {
                std::fs::copy(&src_path, &self.db_path).with_context(|| {
                    format!("copy {} -> {}", src_path.display(), self.db_path.display())
                })?;
            }
        }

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

        self.load_people_lookup()
            .context("reload people after import")?;

        if !self.explorer.root_person_id.trim().is_empty() {
            let requested_root = self.explorer.root_person_id.clone();
            if self.load_tree_for_root(requested_root).is_err()
                && let Some(first) = self.explorer.person_lookup.first()
            {
                let _ = self.load_tree_for_root(first.person_id.clone());
            }
        }

        if let Some(selected) = self.explorer.selected_person_id.clone() {
            self.explorer.person_edit.mode = false;
            if let Ok(snapshot) = Self::load_person_detail_snapshot(&self.db_path, &selected) {
                self.apply_person_detail_snapshot(snapshot);
            }
        }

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

        let (individuals, families) =
            match familybook::gedcom::parser::parse_gedcom_records(&bytes) {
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
            stdin.write_all(md.as_bytes()).context("write markdown to pandoc stdin")?;
        }

        let status = child.wait().context("wait for pandoc")?;
        if !status.success() {
            anyhow::bail!("pandoc exited with status: {status}");
        }

        let _ = open::that_detached(&path);
        self.set_info(format!("PDF guardado: {}", path.display()));
        Ok(())
    }

    pub(crate) fn restore_auto_backup(&mut self, backup_path: PathBuf) -> Result<()> {
        self.auto_backup_restore_confirm = None;
        restore_full_zip_archive(&backup_path, &self.db_path, &self.assets_path)?;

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

        self.load_people_lookup()
            .context("reload people after auto backup restore")?;

        if !self.explorer.root_person_id.trim().is_empty() {
            let requested_root = self.explorer.root_person_id.clone();
            if self.load_tree_for_root(requested_root).is_err()
                && let Some(first) = self.explorer.person_lookup.first()
            {
                let _ = self.load_tree_for_root(first.person_id.clone());
            }
        }

        if let Some(selected) = self.explorer.selected_person_id.clone() {
            self.explorer.person_edit.mode = false;
            if let Ok(snapshot) = Self::load_person_detail_snapshot(&self.db_path, &selected) {
                self.apply_person_detail_snapshot(snapshot);
            }
        }

        self.set_info(format!(
            "Automatic backup restored: {}. Data reloaded.",
            backup_path.display()
        ));
        Ok(())
    }

}
