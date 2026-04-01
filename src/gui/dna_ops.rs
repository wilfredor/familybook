use super::*;

impl GpuiRoot {
    pub(crate) fn selected_person_for_dna_import(&self) -> Result<String> {
        self.explorer.person_detail
            .as_ref()
            .map(|detail| detail.person.person_id.clone())
            .ok_or_else(|| anyhow!("Select a person in People first"))
    }

    pub(crate) fn refresh_dna_after_import(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.dna.loaded = false;
        self.load_dna_for_person(person_id, cx);
    }

    pub(crate) fn import_dna_segments(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Segmentos ADN", &["csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let (source, segments) = familybook::dna::parse_dna_segments_payload(&bytes)
            .with_context(|| format!("parse DNA segments {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored =
            familybook::db::dna::upsert_dna_segments(&conn, &person_id, &source, &segments)
                .context("save DNA segments")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(format!(
            "{}: {stored} ({source}).",
            t.status_dna_segments_imported
        ));
        Ok(())
    }

    pub(crate) fn import_dna_raw_snps(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("SNPs raw", &["txt", "csv", "json"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let snps = familybook::dna::parse_dna_raw_snps_payload(&payload)
            .with_context(|| format!("parsear SNPs raw {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_raw_snps(&conn, &person_id, &snps)
            .context("save raw SNPs")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {stored}.", t.status_snps_imported));
        Ok(())
    }

    pub(crate) fn import_dna_ethnicity(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Etnicidad ADN", &["json", "csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let rows = familybook::dna::parse_dna_ethnicity_payload(&payload)
            .with_context(|| format!("parse DNA ethnicity {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_ethnicity(&conn, &person_id, &rows)
            .context("save DNA ethnicity")?;

        self.refresh_dna_after_import(person_id, cx);
        self.set_info(format!("DNA ethnicity imported: {stored} rows."));
        Ok(())
    }

    pub(crate) fn import_dna_haplogroups(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Haplogrupos ADN", &["json", "csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let haplo = familybook::dna::parse_dna_haplogroups_payload(&payload)
            .with_context(|| format!("parse DNA haplogroups {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let _stored = familybook::db::dna::upsert_dna_haplogroups(
            &conn,
            &person_id,
            haplo.y_haplogroup.as_deref(),
            haplo.mt_haplogroup.as_deref(),
            haplo.y_timeline.as_ref(),
            haplo.mt_timeline.as_ref(),
            haplo.notes.as_ref(),
        )
        .context("save DNA haplogroups")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(t.status_haplogroups_imported.to_string());
        Ok(())
    }

    pub(crate) fn import_dna_matches(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Matches ADN", &["json", "csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let matches = familybook::dna::parse_dna_matches_payload(&payload)
            .with_context(|| format!("parsear matches ADN {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_matches(&conn, &person_id, &matches)
            .context("save DNA matches")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(format!(
            "{}: {stored} registros.",
            t.status_matches_imported
        ));
        Ok(())
    }


}
