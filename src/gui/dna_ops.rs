use super::*;

/// First year in which commercial consumer DNA genealogy tests were available.
/// Family Tree DNA launched in 2000, the first such service.
/// Anyone who died before this year could not have taken a DNA test.
const DNA_ERA_START: i32 = 2000;

/// Extract the 4-digit year from a date string like "1985-03-15" or "1985".
fn parse_death_year(date: &str) -> Option<i32> {
    date.get(..4)?.parse::<i32>().ok()
}

impl GpuiRoot {
    pub(crate) fn selected_person_for_dna_import(&self) -> Result<String> {
        let detail = self
            .explorer
            .person_detail
            .as_ref()
            .ok_or_else(|| anyhow!("Select a person in People first"))?;

        if let Some(death_date) = &detail.person.death_date {
            if let Some(year) = parse_death_year(death_date) {
                if year < DNA_ERA_START {
                    return Err(anyhow!(
                        "{} falleció en {year}, antes de que existieran los tests de ADN genealógico ({})",
                        detail.person.name.as_deref().unwrap_or("Esta persona"),
                        DNA_ERA_START
                    ));
                }
            }
        }

        Ok(detail.person.person_id.clone())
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
        self.mark_project_dirty();
        let t = i18n::t(self.lang);
        self.set_info(format!(
            "{}: {stored} ({source}).",
            t.status_dna_segments_imported
        ));
        Ok(())
    }

    pub(crate) fn import_dna_raw_snps(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.import_dna_provider("ADN", &[], cx)
    }

    /// Import a raw DNA file.
    /// Accepts .txt, .csv or .zip — format is auto-detected from file content.
    /// ZIP archives are transparently decompressed; the inner DNA file is located
    /// automatically (works with the standard Ancestry, MyHeritage, 23andMe downloads).
    pub(crate) fn import_dna_provider(
        &mut self,
        _dialog_label: &str,
        _extensions: &[&str],
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ADN (txt, csv, zip)", &["txt", "csv", "zip"])
            .pick_file()
        else {
            return Ok(());
        };

        let (_name, bytes) = familybook::dna::load_dna_bytes(&path)
            .with_context(|| format!("cargar {}", path.display()))?;

        let payload = String::from_utf8_lossy(&bytes);
        let snps = familybook::dna::parse_dna_raw_snps_payload(&payload)
            .with_context(|| format!("parsear ADN {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_raw_snps(&conn, &person_id, &snps)
            .context("save raw SNPs")?;

        self.refresh_dna_after_import(person_id, cx);
        self.mark_project_dirty();
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {stored}.", t.status_snps_imported));
        Ok(())
    }

    /// Validate that a person (from the lookup table) can have taken a DNA test,
    /// then launch the appropriate async import flow.
    pub(crate) fn run_pending_dna_import(
        &mut self,
        person_id: String,
        import_type: u8,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        if let Some(p) = self
            .explorer
            .person_lookup
            .iter()
            .find(|p| p.person_id == person_id)
        {
            if let Some(date) = &p.death_date.clone() {
                if let Some(year) = date.get(..4).and_then(|y| y.parse::<i32>().ok()) {
                    if year < DNA_ERA_START {
                        let name = p.name.as_deref().unwrap_or("Esta persona");
                        return Err(anyhow!(
                            "{name} falleció en {year}, antes de que existieran los tests de ADN genealógico ({DNA_ERA_START})"
                        ));
                    }
                }
            }
        }
        match import_type {
            1 => self.import_dna_segments_for_async(person_id, cx),
            2 => self.import_dna_matches_for_async(person_id, cx),
            _ => self.import_dna_provider_for_async(person_id, cx),
        }
        Ok(())
    }

    /// Import raw SNPs for a specific person_id — async file dialog.
    pub(crate) fn import_dna_provider_for_async(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        self.dna.loading = true;
        cx.notify();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let path = rfd::AsyncFileDialog::new()
                        .add_filter("ADN (txt, csv, zip)", &["txt", "csv", "zip"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_owned());
                    let Some(path) = path else {
                        let _ = this.update(&mut cx, |root, cx| {
                            root.dna.loading = false;
                            cx.notify();
                        });
                        return;
                    };
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let (_, bytes) = familybook::dna::load_dna_bytes(&path)
                                .with_context(|| format!("cargar {}", path.display()))?;
                            let payload = String::from_utf8_lossy(&bytes).into_owned();
                            let snps = familybook::dna::parse_dna_raw_snps_payload(&payload)
                                .with_context(|| format!("parsear ADN {}", path.display()))?;
                            let conn = db::open_connection(&db_path)?;
                            let stored =
                                familybook::db::dna::replace_dna_raw_snps(&conn, &person_id, &snps)
                                    .context("save raw SNPs")?;
                            anyhow::Ok((stored, person_id))
                        })
                        .await;
                    let _ = this.update(&mut cx, |root, cx| {
                        root.dna.loading = false;
                        match result {
                            Ok((stored, pid)) => {
                                let t = i18n::t(root.lang);
                                root.set_info(format!("{}: {stored}.", t.status_snps_imported));
                                root.mark_project_dirty();
                                root.refresh_dna_after_import(pid, cx);
                            }
                            Err(e) => root.set_error(format!("Error importando ADN: {e:#}")),
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    /// Import a DNA matches CSV for a specific person_id — async file dialog.
    pub(crate) fn import_dna_matches_for_async(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        self.dna.loading = true;
        cx.notify();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let path = rfd::AsyncFileDialog::new()
                        .add_filter("Matches ADN (csv, txt)", &["csv", "txt"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_owned());
                    let Some(path) = path else {
                        let _ = this.update(&mut cx, |root, cx| {
                            root.dna.loading = false;
                            cx.notify();
                        });
                        return;
                    };
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let bytes = std::fs::read(&path)
                                .with_context(|| format!("read {}", path.display()))?;
                            let text = String::from_utf8_lossy(&bytes).into_owned();
                            let matches = familybook::dna::parse_dna_matches_payload(&text)
                                .with_context(|| format!("parsear matches {}", path.display()))?;
                            let conn = db::open_connection(&db_path)?;
                            let stored = familybook::db::dna::replace_dna_matches(
                                &conn, &person_id, &matches,
                            )
                            .context("save DNA matches")?;
                            anyhow::Ok((stored, person_id))
                        })
                        .await;
                    let _ = this.update(&mut cx, |root, cx| {
                        root.dna.loading = false;
                        match result {
                            Ok((stored, pid)) => {
                                let t = i18n::t(root.lang);
                                root.set_info(format!("{}: {stored}.", t.status_matches_imported));
                                root.mark_project_dirty();
                                root.refresh_dna_after_import(pid, cx);
                            }
                            Err(e) => root.set_error(format!("Error importando matches: {e:#}")),
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    /// Fetch DNA matches from FamilySearch and store them for `person_id`.
    pub(crate) fn import_dna_matches_from_fs(&mut self, person_id: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        let token = match self.load_fs_token_for_worker() {
            Ok(t) => t,
            Err(e) => {
                self.set_error(format!("{e:#}"));
                return;
            }
        };
        let api_base = match self.load_fs_api_base_url_for_worker() {
            Ok(u) => u,
            Err(e) => {
                self.set_error(format!("{e:#}"));
                return;
            }
        };
        self.dna.loading = true;
        self.set_info(i18n::t(self.lang).status_downloading_fs_matches.to_string());
        cx.notify();

        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let client = familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                    token, api_base,
                );
                let result = client.get_dna_matches(&person_id).await;
                this.update(&mut cx, |root, cx| {
                    root.dna.loading = false;
                    match result {
                        Err(e) => {
                            root.set_error(format!("Error descargando matches FS: {e:#}"));
                            cx.notify();
                        }
                        Ok(matches) => {
                            let count = matches.len();
                            match db::open_connection(&db_path) {
                                Err(e) => {
                                    root.set_error(format!("Error abriendo DB: {e:#}"));
                                    cx.notify();
                                }
                                Ok(conn) => {
                                    match familybook::db::dna::replace_dna_matches(&conn, &person_id, &matches) {
                                        Err(e) => {
                                            root.set_error(format!("Error guardando matches: {e:#}"));
                                            cx.notify();
                                        }
                                        Ok(stored) => {
                                            root.mark_project_dirty();
                                            root.set_info(format!(
                                                "FamilySearch: {stored} matches importados ({count} recibidos)."
                                            ));
                                            root.refresh_dna_after_import(person_id, cx);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }).ok();
            }
        }).detach();
    }

    /// Import DNA segments CSV for a specific person_id — async file dialog.
    pub(crate) fn import_dna_segments_for_async(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        self.dna.loading = true;
        cx.notify();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let path = rfd::AsyncFileDialog::new()
                        .add_filter("Segmentos ADN (csv, txt)", &["csv", "txt"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_owned());
                    let Some(path) = path else {
                        let _ = this.update(&mut cx, |root, cx| {
                            root.dna.loading = false;
                            cx.notify();
                        });
                        return;
                    };
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let bytes = std::fs::read(&path)
                                .with_context(|| format!("read {}", path.display()))?;
                            let (source, segments) = familybook::dna::parse_dna_segments_payload(
                                &bytes,
                            )
                            .with_context(|| format!("parse segments {}", path.display()))?;
                            let conn = db::open_connection(&db_path)?;
                            let stored = familybook::db::dna::upsert_dna_segments(
                                &conn, &person_id, &source, &segments,
                            )
                            .context("save DNA segments")?;
                            anyhow::Ok((stored, source, person_id))
                        })
                        .await;
                    let _ = this.update(&mut cx, |root, cx| {
                        root.dna.loading = false;
                        match result {
                            Ok((stored, source, pid)) => {
                                let t = i18n::t(root.lang);
                                root.set_info(format!(
                                    "{}: {stored} ({source}).",
                                    t.status_dna_segments_imported
                                ));
                                root.mark_project_dirty();
                                root.refresh_dna_after_import(pid, cx);
                            }
                            Err(e) => root.set_error(format!("Error importando segmentos: {e:#}")),
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }
}
