use super::*;

impl GpuiRoot {
    pub(crate) fn load_book_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.book_loaded || self.book_loading {
            return;
        }
        self.book_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        let root_person_id = self.root_person_id.clone();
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
        if self.dna_person_id.as_deref() == Some(&person_id)
            && (self.dna_loaded || self.dna_loading)
        {
            return;
        }
        self.dna_loading = true;
        self.dna_loaded = false;
        self.dna_person_id = Some(person_id.clone());
        self.dna_summary = None;
        self.dna_ethnicity = None;
        self.dna_matches = None;
        self.dna_painter = None;
        self.dna_haplogroups = None;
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
                        this.dna_loading = false;
                        match result {
                            Ok((summary, ethnicity, matches, painter, haplogroups, traits)) => {
                                this.dna_summary = Some(summary);
                                this.dna_ethnicity = Some(ethnicity);
                                this.dna_matches = Some(matches);
                                this.dna_painter = Some(painter);
                                this.dna_haplogroups = Some(haplogroups);
                                this.dna_traits = Some(traits);
                                this.dna_loaded = true;
                            }
                            Err(err) => {
                                this.dna_loaded = false;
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
}
