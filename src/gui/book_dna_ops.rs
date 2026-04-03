use super::*;

impl GpuiRoot {
    pub(crate) fn load_book_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.book_loaded || self.book_loading {
            return;
        }
        self.book_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        let root_person_id = self.explorer.root_person_id.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let root_id = if root_person_id.trim().is_empty() {
                            None
                        } else {
                            Some(root_person_id.as_str())
                        };
                        let markdown = db::book::generate_book_markdown(&conn, root_id, "es")
                            .context("generate book")?;
                        Ok::<_, anyhow::Error>(markdown)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.book_loading = false;
                    match result {
                        Ok(markdown) => {
                            this.book_markdown = Some(markdown);
                            this.book_loaded = true;
                        }
                        Err(err) => this.set_error(format!("book: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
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
        self.dna.summary = None;
        self.dna.ethnicity = None;
        self.dna.matches = None;
        self.dna.painter = None;
        self.dna.haplogroups = None;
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
                            Ok((summary, ethnicity, matches, painter, haplogroups, traits)) => {
                                this.dna.summary = Some(summary);
                                this.dna.ethnicity = Some(ethnicity);
                                this.dna.matches = Some(matches);
                                this.dna.painter = Some(painter);
                                this.dna.haplogroups = Some(haplogroups);
                                this.dna.traits = Some(traits);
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
        familybook::db::dna::DnaSummary,
        familybook::db::dna::DnaEthnicityResponse,
        familybook::db::dna::DnaMatchesResponse,
        familybook::db::dna::DnaPainterResponse,
        familybook::db::dna::DnaHaplogroupsResponse,
        familybook::db::dna::DnaTraitsResponse,
    )> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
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
        Ok((summary, ethnicity, matches, painter, haplogroups, traits))
    }

    /// Asynchronously loads a page of raw SNPs (with optional filter) plus
    /// per-chromosome counts for the ideogram. Called when the Markers tab is
    /// shown or when the filter/page changes.
    pub(crate) fn load_snp_markers(
        &mut self,
        filter: String,
        page: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        self.dna.snp_loading = true;
        self.dna.snp_filter = filter.clone();
        self.dna.snp_page = page;
        cx.notify();

        let db_path = self.db_path.clone();
        const PAGE_SIZE: usize = 100;

        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let pid = person_id.clone();
                let f = filter.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .context("open db for snp markers")?;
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
                    this.dna.snp_loading = false;
                    match result {
                        Ok((rows, total, chr_counts)) => {
                            this.dna.snp_rows = rows;
                            this.dna.snp_total = total;
                            this.dna.snp_chr_counts = chr_counts;
                        }
                        Err(err) => {
                            this.set_error(format!("load SNP markers: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Run ROH detection asynchronously for the current DNA person.
    pub(crate) fn load_roh(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        if self.dna.roh_loading {
            return;
        }
        self.dna.roh_loading = true;
        self.dna.roh_loaded = false;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let pid = person_id.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .context("open db for ROH")?;
                        familybook::db::dna::detect_roh(&conn, &pid)
                            .context("detect_roh")
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.dna.roh_loading = false;
                    match result {
                        Ok((segments, summary)) => {
                            this.dna.roh_segments = segments;
                            this.dna.roh_summary = Some(summary);
                            this.dna.roh_loaded = true;
                        }
                        Err(err) => {
                            this.set_error(format!("ROH detection: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Asynchronously loads all SNPs on a single chromosome for the detail view.
    pub(crate) fn load_chromosome_detail(
        &mut self,
        chromosome: String,
        cx: &mut Context<Self>,
    ) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        self.dna.selected_chromosome = Some(chromosome.clone());
        self.dna.chr_snps_loading = true;
        self.dna.chr_snps = Vec::new();
        self.dna.selected_snp_idx = None;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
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
                    this.dna.chr_snps_loading = false;
                    match result {
                        Ok(snps) => {
                            this.dna.chr_snps = snps;
                        }
                        Err(err) => {
                            this.set_error(format!("load chromosome detail: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    // ── Trait Database CRUD ────────────────────────────────────────────────────

    /// Load a page of trait entries (with optional filter) for Tab 7.
    pub(crate) fn load_trait_db(
        &mut self,
        filter: String,
        page: usize,
        cx: &mut Context<Self>,
    ) {
        self.dna.trait_db_loading = true;
        self.dna.trait_db_filter = filter.clone();
        self.dna.trait_db_page = page;
        cx.notify();

        let db_path = self.db_path.clone();
        const PAGE_SIZE: usize = 80;

        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let f = filter.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .context("open db for trait_db")?;
                        familybook::db::dna::list_dna_traits(&conn, &f, page, PAGE_SIZE)
                            .context("list_dna_traits")
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.dna.trait_db_loading = false;
                    match result {
                        Ok((rows, total)) => {
                            this.dna.trait_db_rows  = rows;
                            this.dna.trait_db_total = total;
                        }
                        Err(err) => {
                            this.set_error(format!("trait DB: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Prefill the form from a selected row (Some) or reset it (None).
    pub(crate) fn open_trait_form(&mut self, idx: Option<usize>, cx: &mut Context<Self>) {
        if let Some(i) = idx {
            if let Some(row) = self.dna.trait_db_rows.get(i) {
                let row = row.clone();
                self.dna.trait_form_rsid.update(cx, |inp, _| inp.set_content(row.rsid.clone()));
                self.dna.trait_form_category = row.category.clone();
                self.dna.trait_form_name.update(cx, |inp, _| inp.set_content(row.trait_name.clone()));
                self.dna.trait_form_allele.update(cx, |inp, _| inp.set_content(row.allele.clone()));
                self.dna.trait_form_effect.update(cx, |inp, _| inp.set_content(row.effect.clone()));
                self.dna.trait_form_confidence.update(cx, |inp, _| {
                    inp.set_content(row.confidence.clone().unwrap_or_default())
                });
                self.dna.trait_form_source_url.update(cx, |inp, _| {
                    inp.set_content(row.source_url.clone().unwrap_or_default())
                });
                self.dna.trait_db_selected = Some(i);
            }
        } else {
            // Reset to blank new-entry form
            self.dna.trait_form_rsid.update(cx,       |inp, _| inp.set_content(String::new()));
            self.dna.trait_form_name.update(cx,       |inp, _| inp.set_content(String::new()));
            self.dna.trait_form_allele.update(cx,     |inp, _| inp.set_content(String::new()));
            self.dna.trait_form_effect.update(cx,     |inp, _| inp.set_content(String::new()));
            self.dna.trait_form_confidence.update(cx, |inp, _| inp.set_content(String::new()));
            self.dna.trait_form_source_url.update(cx, |inp, _| inp.set_content(String::new()));
            self.dna.trait_form_category   = "health".to_string();
            self.dna.trait_db_selected     = None;
        }
        self.dna.trait_form_error = None;
        self.dna.trait_form_open  = true;
        cx.notify();
    }

    /// Validate form fields and upsert into dna_traits.
    pub(crate) fn save_trait_form(&mut self, cx: &mut Context<Self>) {
        let rsid       = self.dna.trait_form_rsid.read(cx).content().trim().to_string();
        let trait_name = self.dna.trait_form_name.read(cx).content().trim().to_string();
        let allele     = self.dna.trait_form_allele.read(cx).content().trim().to_string();
        let effect     = self.dna.trait_form_effect.read(cx).content().trim().to_string();
        let confidence = self.dna.trait_form_confidence.read(cx).content().trim().to_string();
        let source_url = self.dna.trait_form_source_url.read(cx).content().trim().to_string();
        let category   = self.dna.trait_form_category.clone();

        if rsid.is_empty() || trait_name.is_empty() || allele.is_empty() || effect.is_empty() {
            self.dna.trait_form_error = Some("rsID, rasgo, alelo y efecto son obligatorios.".to_string());
            cx.notify();
            return;
        }

        let entry = familybook::db::dna::DnaTraitEntry {
            rsid,
            category,
            trait_name,
            allele,
            effect,
            confidence: if confidence.is_empty() { None } else { Some(confidence) },
            source_url: if source_url.is_empty() { None } else { Some(source_url) },
        };

        let db_path = self.db_path.clone();
        let filter  = self.dna.trait_db_filter.clone();
        let page    = self.dna.trait_db_page;

        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                const PAGE_SIZE: usize = 80;
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .context("open db for save_trait")?;
                        familybook::db::dna::upsert_dna_trait(&conn, &entry)
                            .context("upsert_dna_trait")?;
                        familybook::db::dna::list_dna_traits(&conn, &filter, page, PAGE_SIZE)
                            .context("reload trait_db")
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    match result {
                        Ok((rows, total)) => {
                            this.dna.trait_db_rows  = rows;
                            this.dna.trait_db_total = total;
                            this.dna.trait_form_open  = false;
                            this.dna.trait_form_error = None;
                        }
                        Err(err) => {
                            this.dna.trait_form_error = Some(format!("{err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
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
        let filter  = self.dna.trait_db_filter.clone();
        let page    = self.dna.trait_db_page;

        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                const PAGE_SIZE: usize = 80;
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .context("open db for delete_trait")?;
                        familybook::db::dna::delete_dna_trait(
                            &conn, &rsid, &category, &trait_name, &allele,
                        )
                        .context("delete_dna_trait")?;
                        familybook::db::dna::list_dna_traits(&conn, &filter, page, PAGE_SIZE)
                            .context("reload after delete")
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    match result {
                        Ok((rows, total)) => {
                            this.dna.trait_db_rows    = rows;
                            this.dna.trait_db_total   = total;
                            this.dna.trait_db_selected = None;
                        }
                        Err(err) => {
                            this.set_error(format!("delete trait: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    // ── SNP genome QC statistics ───────────────────────────────────────────────

    pub(crate) fn load_snp_genome_stats(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else { return; };
        if self.dna.snp_stats_loading { return; }
        self.dna.snp_stats_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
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
                    this.dna.snp_stats_loading = false;
                    match result {
                        Ok(stats) => { this.dna.snp_genome_stats = Some(stats); }
                        Err(err)  => { this.set_error(format!("SNP stats: {err:#}")); }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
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
        let filter  = self.dna.trait_db_filter.clone();
        let page    = self.dna.trait_db_page;

        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                const PAGE_SIZE: usize = 80;
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let mut conn = db::open_connection(&db_path)
                            .context("open db for CSV import")?;
                        let res = familybook::db::dna::import_traits_from_csv(&mut conn, &path)
                            .context("import_traits_from_csv")?;
                        let (rows, total) =
                            familybook::db::dna::list_dna_traits(&conn, &filter, page, PAGE_SIZE)
                                .context("reload after CSV import")?;
                        Ok::<_, anyhow::Error>((res, rows, total))
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    match result {
                        Ok((res, rows, total)) => {
                            this.dna.trait_db_rows  = rows;
                            this.dna.trait_db_total = total;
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
                            this.dna.trait_import_result = Some(msg);
                        }
                        Err(err) => {
                            this.set_error(format!("CSV import: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    // ── SNP annotation download (Ensembl) ─────────────────────────────────────

    pub(crate) fn start_snp_annotation_download(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else { return; };
        if self.dna.snp_annot_loading { return; }

        self.dna.snp_annot_loading  = true;
        self.dna.snp_annot_progress = Some((0, 0));
        self.dna.snp_annot_result   = None;
        cx.notify();

        let db_path = self.db_path.clone();

        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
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
                    this.dna.snp_annot_loading = false;
                    match result {
                        Ok((annotated, total)) => {
                            this.dna.snp_annot_progress = Some((total, total));
                            this.dna.snp_annot_result   = Some(format!(
                                "Anotados {annotated} SNPs de {total} consultados desde Ensembl."
                            ));
                            // Reload current SNP page so new annotation columns are visible.
                            let filter = this.dna.snp_filter.clone();
                            let page   = this.dna.snp_page;
                            this.load_snp_markers(filter, page, cx);
                        }
                        Err(err) => {
                            this.dna.snp_annot_result =
                                Some(format!("Error al descargar anotaciones: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}
