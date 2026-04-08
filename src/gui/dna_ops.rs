use super::*;
use rusqlite::{OptionalExtension, params};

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
    pub(crate) fn load_dna_for_person(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.dna.person_id.as_deref() == Some(&person_id)
            && (self.dna.loaded || self.dna.loading)
        {
            return;
        }
        self.dna.loading = true;
        self.dna.loaded = false;
        self.dna.person_id = Some(person_id.clone());
        self.dna.person_gender = None;
        self.dna.summary = None;
        self.dna.ethnicity = None;
        self.dna.matches = None;
        self.dna.painter = None;
        self.dna.haplogroups = None;
        // Clear stale haplogroup scores from the previous person.
        self.dna.haplo_ui.y_scores = Vec::new();
        self.dna.haplo_ui.mt_scores = Vec::new();
        self.dna.haplo_ui.compute_result = None;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move { Self::load_dna_snapshot(&db_path, &pid) })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.loading = false;
                        match result {
                            Ok((
                                person_gender,
                                summary,
                                ethnicity,
                                matches,
                                painter,
                                haplogroups,
                                traits,
                                y_scores,
                                mt_scores,
                                haplo_stats,
                            )) => {
                                this.dna.person_gender = person_gender;
                                this.dna.summary = Some(summary);
                                this.dna.ethnicity = Some(ethnicity);
                                this.dna.matches = Some(matches);
                                this.dna.painter = Some(painter);
                                this.dna.haplogroups = Some(haplogroups);
                                this.dna.traits = Some(traits);
                                this.dna.haplo_ui.y_scores = y_scores;
                                this.dna.haplo_ui.mt_scores = mt_scores;
                                this.dna.haplo_ui.y_db_count = haplo_stats.y_count;
                                this.dna.haplo_ui.mt_db_count = haplo_stats.mt_count;
                                this.dna.loaded = true;
                            }
                            Err(err) => {
                                this.dna.loaded = false;
                                this.set_error(format!("load DNA {person_id}: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn load_dna_snapshot(
        db_path: &Path,
        person_id: &str,
    ) -> Result<(
        Option<String>,
        familybook::db::dna::DnaSummary,
        familybook::db::dna::DnaEthnicityResponse,
        familybook::db::dna::DnaMatchesResponse,
        familybook::db::dna::DnaPainterResponse,
        familybook::db::dna::DnaHaplogroupsResponse,
        familybook::db::dna::DnaTraitsResponse,
        // Haplogroup engine extras
        Vec<familybook::dna::HapScore>, // cached Y scores
        Vec<familybook::dna::HapScore>, // cached MT scores
        familybook::db::haplogroup_db::HaplogroupDbStats,
    )> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let person_gender = conn
            .query_row(
                "SELECT gender FROM persons WHERE person_id = ?1 LIMIT 1",
                params![person_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .context("load dna person gender")?
            .flatten();
        let summary =
            familybook::db::dna::get_dna_summary(&conn, person_id).context("dna summary")?;
        let ethnicity =
            familybook::db::dna::get_dna_ethnicity(&conn, person_id).context("dna ethnicity")?;
        let matches =
            familybook::db::dna::get_dna_matches(&conn, person_id).context("dna matches")?;
        let painter =
            familybook::db::dna::get_dna_painter(&conn, person_id).context("dna painter")?;
        let haplogroups = familybook::db::dna::get_dna_haplogroups(&conn, person_id)
            .context("dna haplogroups")?;
        let traits = familybook::db::dna::get_dna_traits(&conn, person_id).context("dna traits")?;
        let y_scores = familybook::db::haplogroup_db::load_haplo_scores(&conn, person_id, "Y")
            .context("cached Y scores")?;
        let mt_scores = familybook::db::haplogroup_db::load_haplo_scores(&conn, person_id, "MT")
            .context("cached MT scores")?;
        let haplo_stats =
            familybook::db::haplogroup_db::get_haplo_db_stats(&conn).context("haplo db stats")?;
        Ok((
            person_gender,
            summary,
            ethnicity,
            matches,
            painter,
            haplogroups,
            traits,
            y_scores,
            mt_scores,
            haplo_stats,
        ))
    }

    /// Asynchronously loads a page of raw SNPs (with optional filter) plus
    /// per-chromosome counts for the ideogram. Called when the Markers tab is
    /// shown or when the filter/page changes.
    pub(crate) fn load_snp_markers(&mut self, filter: String, page: usize, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        self.dna.chr_ui.loading = true;
        self.dna.chr_ui.filter = filter.clone();
        self.dna.chr_ui.page = page;
        cx.notify();

        let db_path = self.db_path.clone();
        const PAGE_SIZE: usize = 100;

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let f = filter.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn =
                                db::open_connection(&db_path).context("open db for snp markers")?;
                            let (rows, total) = familybook::db::dna::get_raw_snps_filtered(
                                &conn, &pid, &f, page, PAGE_SIZE,
                            )
                            .context("get_raw_snps_filtered")?;
                            let chr_counts =
                                familybook::db::dna::get_snp_chromosome_counts(&conn, &pid)
                                    .context("get_snp_chromosome_counts")?;
                            Ok::<_, anyhow::Error>((rows, total, chr_counts))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.chr_ui.loading = false;
                        match result {
                            Ok((rows, total, chr_counts)) => {
                                this.dna.chr_ui.rows = rows;
                                this.dna.chr_ui.total = total;
                                this.dna.chr_ui.chr_counts = chr_counts;
                            }
                            Err(err) => {
                                this.set_error(format!("load SNP markers: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Run ROH detection asynchronously for the current DNA person.
    pub(crate) fn load_roh(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        if self.dna.analysis_ui.roh_loading {
            return;
        }
        self.dna.analysis_ui.roh_loading = true;
        self.dna.analysis_ui.roh_loaded = false;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path).context("open db for ROH")?;
                            familybook::db::dna::detect_roh(&conn, &pid).context("detect_roh")
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.analysis_ui.roh_loading = false;
                        match result {
                            Ok((segments, summary)) => {
                                this.dna.analysis_ui.roh_segments = segments;
                                this.dna.analysis_ui.roh_summary = Some(summary);
                                this.dna.analysis_ui.roh_loaded = true;
                            }
                            Err(err) => {
                                this.set_error(format!("ROH detection: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Asynchronously loads all SNPs on a single chromosome for the detail view.
    pub(crate) fn load_chromosome_detail(&mut self, chromosome: String, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        self.dna.chr_ui.selected_chr = Some(chromosome.clone());
        self.dna.chr_ui.chr_snps_loading = true;
        self.dna.chr_ui.chr_snps = Vec::new();
        self.dna.chr_ui.selected_snp_idx = None;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let chr = chromosome.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)
                                .context("open db for chromosome detail")?;
                            familybook::db::dna::get_snps_for_chromosome(&conn, &pid, &chr)
                                .context("get_snps_for_chromosome")
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.chr_ui.chr_snps_loading = false;
                        match result {
                            Ok(snps) => {
                                this.dna.chr_ui.chr_snps = snps;
                            }
                            Err(err) => {
                                this.set_error(format!("load chromosome detail: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── Trait Database CRUD ────────────────────────────────────────────────────

    /// Load a page of trait entries (with optional filter) for Tab 7.
    pub(crate) fn load_trait_db(&mut self, filter: String, page: usize, cx: &mut Context<Self>) {
        self.dna.trait_ui.loading = true;
        self.dna.trait_ui.filter = filter.clone();
        self.dna.trait_ui.page = page;
        cx.notify();

        let db_path = self.db_path.clone();
        const PAGE_SIZE: usize = 80;

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let f = filter.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn =
                                db::open_connection(&db_path).context("open db for trait_db")?;
                            familybook::db::dna::list_dna_traits(&conn, &f, page, PAGE_SIZE)
                                .context("list_dna_traits")
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.trait_ui.loading = false;
                        match result {
                            Ok((rows, total)) => {
                                this.dna.trait_ui.rows = rows;
                                this.dna.trait_ui.total = total;
                            }
                            Err(err) => {
                                this.set_error(format!("trait DB: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Prefill the form from a selected row (Some) or reset it (None).
    pub(crate) fn open_trait_form(&mut self, idx: Option<usize>, cx: &mut Context<Self>) {
        if let Some(i) = idx {
            if let Some(row) = self.dna.trait_ui.rows.get(i) {
                let row = row.clone();
                self.dna
                    .trait_ui
                    .form_rsid
                    .update(cx, |inp, _| inp.set_content(row.rsid.clone()));
                self.dna.trait_ui.form_category = row.category.clone();
                self.dna
                    .trait_ui
                    .form_name
                    .update(cx, |inp, _| inp.set_content(row.trait_name.clone()));
                self.dna
                    .trait_ui
                    .form_allele
                    .update(cx, |inp, _| inp.set_content(row.allele.clone()));
                self.dna
                    .trait_ui
                    .form_effect
                    .update(cx, |inp, _| inp.set_content(row.effect.clone()));
                self.dna.trait_ui.form_confidence.update(cx, |inp, _| {
                    inp.set_content(row.confidence.clone().unwrap_or_default())
                });
                self.dna.trait_ui.form_source_url.update(cx, |inp, _| {
                    inp.set_content(row.source_url.clone().unwrap_or_default())
                });
                self.dna.trait_ui.selected = Some(i);
            }
        } else {
            // Reset to blank new-entry form
            self.dna
                .trait_ui
                .form_rsid
                .update(cx, |inp, _| inp.set_content(String::new()));
            self.dna
                .trait_ui
                .form_name
                .update(cx, |inp, _| inp.set_content(String::new()));
            self.dna
                .trait_ui
                .form_allele
                .update(cx, |inp, _| inp.set_content(String::new()));
            self.dna
                .trait_ui
                .form_effect
                .update(cx, |inp, _| inp.set_content(String::new()));
            self.dna
                .trait_ui
                .form_confidence
                .update(cx, |inp, _| inp.set_content(String::new()));
            self.dna
                .trait_ui
                .form_source_url
                .update(cx, |inp, _| inp.set_content(String::new()));
            self.dna.trait_ui.form_category = "health".to_string();
            self.dna.trait_ui.selected = None;
        }
        self.dna.trait_ui.form_error = None;
        self.dna.trait_ui.form_open = true;
        cx.notify();
    }

    /// Validate form fields and upsert into dna_traits.
    pub(crate) fn save_trait_form(&mut self, cx: &mut Context<Self>) {
        let rsid = self
            .dna
            .trait_ui
            .form_rsid
            .read(cx)
            .content()
            .trim()
            .to_string();
        let trait_name = self
            .dna
            .trait_ui
            .form_name
            .read(cx)
            .content()
            .trim()
            .to_string();
        let allele = self
            .dna
            .trait_ui
            .form_allele
            .read(cx)
            .content()
            .trim()
            .to_string();
        let effect = self
            .dna
            .trait_ui
            .form_effect
            .read(cx)
            .content()
            .trim()
            .to_string();
        let confidence = self
            .dna
            .trait_ui
            .form_confidence
            .read(cx)
            .content()
            .trim()
            .to_string();
        let source_url = self
            .dna
            .trait_ui
            .form_source_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let category = self.dna.trait_ui.form_category.clone();

        if rsid.is_empty() || trait_name.is_empty() || allele.is_empty() || effect.is_empty() {
            self.dna.trait_ui.form_error =
                Some("rsID, rasgo, alelo y efecto son obligatorios.".to_string());
            cx.notify();
            return;
        }

        let entry = familybook::db::dna::DnaTraitEntry {
            rsid,
            category,
            trait_name,
            allele,
            effect,
            confidence: if confidence.is_empty() {
                None
            } else {
                Some(confidence)
            },
            source_url: if source_url.is_empty() {
                None
            } else {
                Some(source_url)
            },
        };

        let db_path = self.db_path.clone();
        let filter = self.dna.trait_ui.filter.clone();
        let page = self.dna.trait_ui.page;

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    const PAGE_SIZE: usize = 80;
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn =
                                db::open_connection(&db_path).context("open db for save_trait")?;
                            familybook::db::dna::upsert_dna_trait(&conn, &entry)
                                .context("upsert_dna_trait")?;
                            familybook::db::dna::list_dna_traits(&conn, &filter, page, PAGE_SIZE)
                                .context("reload trait_db")
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        match result {
                            Ok((rows, total)) => {
                                this.dna.trait_ui.rows = rows;
                                this.dna.trait_ui.total = total;
                                this.dna.trait_ui.form_open = false;
                                this.dna.trait_ui.form_error = None;
                            }
                            Err(err) => {
                                this.dna.trait_ui.form_error = Some(format!("{err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Delete a trait entry and refresh the table.
    pub(crate) fn delete_trait(
        &mut self,
        rsid: String,
        category: String,
        trait_name: String,
        allele: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let filter = self.dna.trait_ui.filter.clone();
        let page = self.dna.trait_ui.page;

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    const PAGE_SIZE: usize = 80;
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)
                                .context("open db for delete_trait")?;
                            familybook::db::dna::delete_dna_trait(
                                &conn,
                                &rsid,
                                &category,
                                &trait_name,
                                &allele,
                            )
                            .context("delete_dna_trait")?;
                            familybook::db::dna::list_dna_traits(&conn, &filter, page, PAGE_SIZE)
                                .context("reload after delete")
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        match result {
                            Ok((rows, total)) => {
                                this.dna.trait_ui.rows = rows;
                                this.dna.trait_ui.total = total;
                                this.dna.trait_ui.selected = None;
                            }
                            Err(err) => {
                                this.set_error(format!("delete trait: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── SNP genome QC statistics ───────────────────────────────────────────────

    pub(crate) fn load_snp_genome_stats(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        if self.dna.chr_ui.stats_loading {
            return;
        }
        self.dna.chr_ui.stats_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)
                                .context("open db for snp_genome_stats")?;
                            familybook::db::dna::get_snp_genome_stats(&conn, &pid)
                                .context("get_snp_genome_stats")
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.chr_ui.stats_loading = false;
                        match result {
                            Ok(stats) => {
                                this.dna.chr_ui.genome_stats = Some(stats);
                            }
                            Err(err) => {
                                this.set_error(format!("SNP stats: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── CSV bulk-import for Trait DB ───────────────────────────────────────────

    pub(crate) fn import_traits_csv(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV/TSV traits", &["csv", "tsv", "txt"])
            .set_title("Importar rasgos desde CSV")
            .pick_file()
        else {
            return;
        };

        let db_path = self.db_path.clone();
        let filter = self.dna.trait_ui.filter.clone();
        let page = self.dna.trait_ui.page;

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    const PAGE_SIZE: usize = 80;
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let mut conn =
                                db::open_connection(&db_path).context("open db for CSV import")?;
                            let res = familybook::db::dna::import_traits_from_csv(&mut conn, &path)
                                .context("import_traits_from_csv")?;
                            let (rows, total) = familybook::db::dna::list_dna_traits(
                                &conn, &filter, page, PAGE_SIZE,
                            )
                            .context("reload after CSV import")?;
                            Ok::<_, anyhow::Error>((res, rows, total))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        match result {
                            Ok((res, rows, total)) => {
                                this.dna.trait_ui.rows = rows;
                                this.dna.trait_ui.total = total;
                                let mut msg = format!(
                                    "CSV importado: {} rasgos añadidos/actualizados, {} omitidos.",
                                    res.imported, res.skipped
                                );
                                if !res.errors.is_empty() {
                                    msg.push_str(&format!(
                                        " Primeros errores: {}",
                                        res.errors.join("; ")
                                    ));
                                }
                                this.dna.trait_ui.import_result = Some(msg);
                            }
                            Err(err) => {
                                this.set_error(format!("CSV import: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── SNP annotation download (Ensembl) ─────────────────────────────────────

    pub(crate) fn start_snp_annotation_download(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        if self.dna.chr_ui.annot_loading {
            return;
        }

        self.dna.chr_ui.annot_loading = true;
        self.dna.chr_ui.annot_progress = Some((0, 0));
        self.dna.chr_ui.annot_result = None;
        cx.notify();

        let db_path = self.db_path.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    // Use a no-op sender — progress is shown as "downloading…" state only.
                    let (tx, _rx) = tokio::sync::mpsc::channel::<(usize, usize)>(1);

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            familybook::sync::snp_download::download_snp_annotations(
                                db_path, person_id, tx,
                            )
                            .await
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                    this.dna.chr_ui.annot_loading = false;
                    match result {
                        Ok((annotated, total)) => {
                            this.dna.chr_ui.annot_progress = Some((total, total));
                            this.dna.chr_ui.annot_result   = Some(format!(
                                "Anotados {annotated} SNPs de {total} consultados desde Ensembl."
                            ));
                            // Reload current SNP page so new annotation columns are visible.
                            let filter = this.dna.chr_ui.filter.clone();
                            let page   = this.dna.chr_ui.page;
                            this.load_snp_markers(filter, page, cx);
                        }
                        Err(err) => {
                            this.dna.chr_ui.annot_result =
                                Some(format!("Error al descargar anotaciones: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
                }
            },
        )
        .detach();
    }

    /// Load the SNP library for tab 12 (global, not person-specific).
    pub(crate) fn load_snp_library(
        &mut self,
        filter: String,
        category: String,
        page: usize,
        cx: &mut Context<Self>,
    ) {
        const PAGE_SIZE: usize = 40;
        self.dna.snp_lib_ui.loading = true;
        self.dna.snp_lib_ui.filter = filter.clone();
        self.dna.snp_lib_ui.category = category.clone();
        self.dna.snp_lib_ui.page = page;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::snp_library::query_snp_library(
                                &conn, &filter, &category, page, PAGE_SIZE,
                            )
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.snp_lib_ui.loading = false;
                        match result {
                            Ok((rows, total)) => {
                                this.dna.snp_lib_ui.rows = rows;
                                this.dna.snp_lib_ui.total = total;
                                this.dna.snp_lib_ui.selected = None;
                            }
                            Err(err) => this.set_error(format!("SNP library: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── SNPedia per-rsid on-demand fetch ──────────────────────────────────────

    /// Fetch the SNPedia summary for `rsid` and cache it in the DB.
    /// On completion fires `SnpediaPageResult` to update the in-memory row.
    pub(crate) fn fetch_snpedia_page(&mut self, rsid: String, cx: &mut Context<Self>) {
        if self.dna.snp_lib_ui.snpedia_loading {
            return;
        }
        self.dna.snp_lib_ui.snpedia_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        let rsid_clone = rsid.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            use familybook::sync::snpedia_download::fetch_snpedia_summary;
                            let client = reqwest::Client::builder()
                                .user_agent(
                                    "FamilyBook/1.0 (genetic-genealogy; contact@example.com)",
                                )
                                .timeout(std::time::Duration::from_secs(15))
                                .build()?;
                            let summary = fetch_snpedia_summary(&client, &rsid_clone).await?;
                            if let Some(ref text) = summary {
                                if let Ok(mut conn) = rusqlite::Connection::open(&db_path) {
                                    let _ =
                                        familybook::db::dna_snp_annotations::upsert_snpedia_summary(
                                            &mut conn,
                                            &rsid_clone,
                                            text,
                                        );
                                }
                            }
                            anyhow::Ok(summary)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.snp_lib_ui.snpedia_loading = false;
                        let summary = result.ok().flatten();
                        // Patch the in-memory row so the UI reflects the new value
                        // without requiring a full reload.
                        if let Some(idx) = this.dna.snp_lib_ui.selected {
                            if let Some(row) = this.dna.snp_lib_ui.rows.get_mut(idx) {
                                if row.rsid == rsid {
                                    row.snpedia_summary = summary.clone();
                                }
                            }
                        }
                        this.handle_message(
                            crate::gui::messages::DnaMsg::SnpediaPageResult {
                                rsid: rsid.clone(),
                                summary,
                            },
                            cx,
                        );
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── DNA CSV export ────────────────────────────────────────────────────────

    /// Export matches, segments and clusters (if computed) to CSV files.
    /// Opens a folder picker then writes the files synchronously.
    pub(crate) fn export_dna_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded.to_string());
            return;
        };
        if self.dna.export_loading {
            return;
        }

        // Pick destination folder (blocking native dialog).
        let Some(out_dir) = rfd::FileDialog::new()
            .set_title("Elegir carpeta para exportar CSV de ADN")
            .pick_folder()
        else {
            return; // user cancelled
        };

        self.dna.export_loading = true;
        self.dna.export_result = None;
        cx.notify();

        let db_path = self.db_path.clone();
        let clusters = self.dna.analysis_ui.clusters.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_all(
                                &conn, &person_id, &clusters, &out_dir,
                            )
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        this.dna.export_menu_open = false;
                        match result {
                            Ok(r) => {
                                let mut msg = format!(
                                    "Exportados {} matches, {} segmentos",
                                    r.matches_count, r.segments_count
                                );
                                if let Some((_, n)) = r.clusters {
                                    msg.push_str(&format!(" y {n} filas de clusters"));
                                }
                                msg.push('.');
                                this.dna.export_result = Some(msg.clone());
                                // Open the folder in Finder/Explorer.
                                let _ = open::that_detached(
                                    r.matches_path.parent().unwrap_or(&r.matches_path),
                                );
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(err) => {
                                this.dna.export_result = Some(format!("Error: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export only matches CSV for the current DNA person.
    pub(crate) fn export_dna_matches_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded.to_string());
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let Some(out_dir) = rfd::FileDialog::new()
            .set_title("Exportar coincidencias ADN — elegir carpeta")
            .pick_folder()
        else {
            return;
        };
        self.dna.export_loading = true;
        self.dna.export_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_matches_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} coincidencias exportadas.");
                                this.dna.export_result = Some(msg.clone());
                                let _ = open::that_detached(path.parent().unwrap_or(&path));
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export only shared segments CSV for the current DNA person.
    pub(crate) fn export_dna_segments_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded.to_string());
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let Some(out_dir) = rfd::FileDialog::new()
            .set_title("Exportar segmentos compartidos — elegir carpeta")
            .pick_folder()
        else {
            return;
        };
        self.dna.export_loading = true;
        self.dna.export_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_segments_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} segmentos exportados.");
                                this.dna.export_result = Some(msg.clone());
                                let _ = open::that_detached(path.parent().unwrap_or(&path));
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export traits CSV for the current DNA person.
    pub(crate) fn export_dna_traits_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded.to_string());
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let Some(out_dir) = rfd::FileDialog::new()
            .set_title("Exportar rasgos genéticos — elegir carpeta")
            .pick_folder()
        else {
            return;
        };
        self.dna.export_loading = true;
        self.dna.export_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_traits_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} rasgos exportados.");
                                this.dna.export_result = Some(msg.clone());
                                let _ = open::that_detached(path.parent().unwrap_or(&path));
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export ethnicity CSV for the current DNA person.
    pub(crate) fn export_dna_ethnicity_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded.to_string());
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let Some(out_dir) = rfd::FileDialog::new()
            .set_title("Exportar etnias — elegir carpeta")
            .pick_folder()
        else {
            return;
        };
        self.dna.export_loading = true;
        self.dna.export_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_ethnicity_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} etnias exportadas.");
                                this.dna.export_result = Some(msg.clone());
                                let _ = open::that_detached(path.parent().unwrap_or(&path));
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── Haplogroup determination ───────────────────────────────────────────────

    /// Open a file dialog and import a snipsa-format haplogroup database JSON.
    ///
    /// `haplo_type` must be `"Y"` or `"MT"`.  The mutation list is stored in
    /// the `haplogroup_db` SQLite table, replacing any previous data of that type.
    pub(crate) fn import_haplo_db(&mut self, haplo_type: String, cx: &mut Context<Self>) {
        if self.dna.haplo_ui.db_loading {
            return;
        }

        let label = if haplo_type == "Y" {
            "Base Y-ADN (snipsa JSON)"
        } else {
            "Base mtADN (snipsa JSON)"
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter(label, &["txt", "json"])
            .pick_file()
        else {
            return;
        };

        self.dna.haplo_ui.db_loading = true;
        self.dna.haplo_ui.db_result = None;
        cx.notify();

        let db_path = self.db_path.clone();
        let ht = haplo_type.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let json = std::fs::read_to_string(&path)
                                .with_context(|| format!("leer {}", path.display()))?;

                            let mutations = if ht == "Y" {
                                familybook::dna::parse_y_db_json(&json)
                                    .context("parsear JSON Y-DNA")?
                            } else {
                                familybook::dna::parse_mt_db_json(&json)
                                    .context("parsear JSON mtDNA")?
                            };

                            let mut conn = familybook::db::open_connection(&db_path)?;
                            let n = if ht == "Y" {
                                familybook::db::haplogroup_db::replace_y_db(&mut conn, &mutations)
                                    .context("guardar mutaciones Y-DNA")?
                            } else {
                                familybook::db::haplogroup_db::replace_mt_db(&mut conn, &mutations)
                                    .context("guardar mutaciones mtDNA")?
                            };

                            let stats = familybook::db::haplogroup_db::get_haplo_db_stats(&conn)?;
                            Ok::<_, anyhow::Error>((n, stats))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((n, stats)) => {
                            this.dna.haplo_ui.y_db_count = stats.y_count;
                            this.dna.haplo_ui.mt_db_count = stats.mt_count;
                            let msg = format!("{n} mutaciones importadas correctamente.");
                            this.handle_message(
                                crate::gui::messages::DnaMsg::HaplogroupDbImported(msg),
                                cx,
                            );
                        }
                        Err(err) => {
                            this.dna.haplo_ui.db_loading = false;
                            this.dna.haplo_ui.db_result =
                                Some(format!("Error importando base: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Refresh the haplogroup DB stats (Y/MT mutation counts) from SQLite.
    pub(crate) fn refresh_haplo_db_stats(&mut self, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::haplogroup_db::get_haplo_db_stats(&conn)
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        if let Ok(stats) = result {
                            this.dna.haplo_ui.y_db_count = stats.y_count;
                            this.dna.haplo_ui.mt_db_count = stats.mt_count;
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Run haplogroup scoring for the current person asynchronously.
    ///
    /// Loads Y and MT mutation databases, extracts the person's Y and MT SNPs,
    /// runs the scoring algorithm, caches results in `haplogroup_scores`, and
    /// also auto-updates `dna_haplogroups` with the best match if the person
    /// doesn't already have a manually set haplogroup.
    pub(crate) fn compute_haplogroups(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded.to_string());
            return;
        };
        if self.dna.haplo_ui.computing {
            return;
        }

        self.dna.haplo_ui.computing = true;
        self.dna.haplo_ui.compute_result = None;
        self.dna.haplo_ui.y_scores = Vec::new();
        self.dna.haplo_ui.mt_scores = Vec::new();
        cx.notify();

        let db_path = self.db_path.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let mut conn = familybook::db::open_connection(&db_path)?;

                            // Load mutation databases
                            let y_muts = familybook::db::haplogroup_db::load_y_db(&conn)?;
                            let mt_muts = familybook::db::haplogroup_db::load_mt_db(&conn)?;

                            // Load person's raw SNPs for Y and MT chromosomes
                            let y_snps = if !y_muts.is_empty() {
                                familybook::db::dna::get_raw_snps_for_chrom(&conn, &person_id, "Y")?
                            } else {
                                Vec::new()
                            };
                            let mt_snps = if !mt_muts.is_empty() {
                                familybook::db::dna::get_raw_snps_for_chrom(
                                    &conn, &person_id, "MT",
                                )?
                            } else {
                                Vec::new()
                            };

                            // Detect genome build from autosomal fingerprint SNPs
                            let all_snps_for_build =
                                familybook::db::dna::get_build_fingerprint_snps(&conn, &person_id)?;
                            let build = familybook::dna::detect_genome_build(&all_snps_for_build);

                            // Build position → genotype maps
                            let y_map: std::collections::HashMap<i64, String> =
                                y_snps.into_iter().collect();
                            let mt_map: std::collections::HashMap<i64, String> =
                                mt_snps.into_iter().collect();

                            // Score
                            const TOP_N: usize = 5;
                            let y_scores = familybook::dna::score_y(&y_muts, &y_map, build, TOP_N);
                            let mt_scores = familybook::dna::score_mt(&mt_muts, &mt_map, TOP_N);

                            // Cache results
                            familybook::db::haplogroup_db::save_haplo_scores(
                                &mut conn, &person_id, "Y", &y_scores,
                            )?;
                            familybook::db::haplogroup_db::save_haplo_scores(
                                &mut conn, &person_id, "MT", &mt_scores,
                            )?;

                            Ok::<_, anyhow::Error>((y_scores, mt_scores))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((y_scores, mt_scores)) => {
                            let y_best =
                                y_scores.first().map(|s| s.name.clone()).unwrap_or_default();
                            let mt_best = mt_scores
                                .first()
                                .map(|s| s.name.clone())
                                .unwrap_or_default();
                            this.dna.haplo_ui.y_scores = y_scores;
                            this.dna.haplo_ui.mt_scores = mt_scores;

                            let msg = format!(
                                "Calculado — mejor Y: {}, mejor MT: {}",
                                if y_best.is_empty() {
                                    "sin datos"
                                } else {
                                    &y_best
                                },
                                if mt_best.is_empty() {
                                    "sin datos"
                                } else {
                                    &mt_best
                                },
                            );
                            this.handle_message(
                                crate::gui::messages::DnaMsg::HaplogroupsComputed(Ok(msg)),
                                cx,
                            );
                        }
                        Err(err) => {
                            this.handle_message(
                                crate::gui::messages::DnaMsg::HaplogroupsComputed(Err(format!(
                                    "{err:#}"
                                ))),
                                cx,
                            );
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
