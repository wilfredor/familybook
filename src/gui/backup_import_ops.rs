use super::*;

impl GpuiRoot {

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

}
