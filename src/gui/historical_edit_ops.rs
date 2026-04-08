use super::*;

impl GpuiRoot {
    pub(crate) fn save_historical_form(&mut self, cx: &mut Context<Self>) {
        let title = self
            .historical
            .input_title
            .read(cx)
            .content()
            .trim()
            .to_string();
        let start_str = self
            .historical
            .input_start_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let end_str = self
            .historical
            .input_end_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let desc = self
            .historical
            .input_desc
            .read(cx)
            .content()
            .trim()
            .to_string();
        let source_url = self
            .historical
            .input_source_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let match_terms_raw = self
            .historical
            .input_match_terms
            .read(cx)
            .content()
            .trim()
            .to_string();

        if title.is_empty() {
            self.set_error(i18n::t(self.lang).status_event_title_required);
            cx.notify();
            return;
        }

        let start_year: i64 = match start_str.parse() {
            Ok(v) => v,
            Err(_) => {
                self.set_error(i18n::t(self.lang).status_invalid_start_year);
                cx.notify();
                return;
            }
        };
        let end_year: i64 = if end_str.is_empty() {
            start_year
        } else {
            match end_str.parse() {
                Ok(v) => v,
                Err(_) => {
                    self.set_error(i18n::t(self.lang).status_invalid_end_year);
                    cx.notify();
                    return;
                }
            }
        };

        let match_terms: Vec<String> = if match_terms_raw.is_empty() {
            vec![]
        } else {
            match_terms_raw
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        let event_key = format!(
            "evt_{}",
            title
                .to_lowercase()
                .replace(' ', "_")
                .chars()
                .take(40)
                .collect::<String>()
        );
        let scope = self.historical.form_scope.clone();
        let description = if desc.is_empty() { None } else { Some(desc) };
        let source_url_opt = if source_url.is_empty() {
            None
        } else {
            Some(source_url)
        };

        let params = db::events::UpsertEventParams {
            event_key,
            scope,
            title,
            description,
            start_year,
            end_year,
            source_url: source_url_opt,
            match_terms,
            lang: self.historical.wiki_lang.clone(),
        };

        match db::open_connection(&self.db_path)
            .and_then(|conn| db::events::upsert_historical_event(&conn, &params))
        {
            Ok(_) => {
                self.mark_project_dirty();
                self.set_info(i18n::t(self.lang).status_event_saved);
                self.historical.form_show = false;
                self.historical.loaded = false;
                self.load_historical_if_needed(cx);
                // Clear inputs
                self.historical.input_title.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical.input_start_year.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical.input_end_year.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical.input_desc.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical.input_source_url.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical.input_match_terms.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
            }
            Err(err) => {
                self.set_error(format!("Error guardando evento: {err:#}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn sync_historical_from_service(&mut self, cx: &mut Context<Self>) {
        if self.historical.sync_loading {
            return;
        }

        let year_from_raw = self
            .historical
            .sync_input_year_from
            .read(cx)
            .content()
            .trim()
            .to_string();
        let year_to_raw = self
            .historical
            .sync_input_year_to
            .read(cx)
            .content()
            .trim()
            .to_string();
        let country_raw = self
            .historical
            .sync_input_country
            .read(cx)
            .content()
            .trim()
            .to_string();

        let year_from = match year_from_raw.parse::<i64>() {
            Ok(value) => value,
            Err(_) => {
                self.set_error("Invalid start year for historical sync.");
                cx.notify();
                return;
            }
        };

        let year_to = if year_to_raw.trim().is_empty() {
            year_from
        } else {
            match year_to_raw.parse::<i64>() {
                Ok(value) => value,
                Err(_) => {
                    self.set_error("Invalid end year for historical sync.");
                    cx.notify();
                    return;
                }
            }
        };

        if (year_from.max(year_to) - year_from.min(year_to)) > 80 {
            self.set_error("Year range cannot exceed 80 years.");
            cx.notify();
            return;
        }

        let country = if country_raw.is_empty() {
            "Venezuela".to_string()
        } else {
            country_raw
        };

        self.historical.sync_loading = true;
        self.set_info(format!(
            "Syncing history {}-{} ({country})...",
            year_from.min(year_to),
            year_from.max(year_to)
        ));
        cx.notify();

        let db_path = self.db_path.clone();
        // Use the Wikipedia language chosen by the user (default from app lang).
        let wiki_lang = self.historical.wiki_lang.clone();
        let wiki_domain = self.events_wiki_domain.clone();
        let runtime = match shared_worker_runtime() {
            Ok(rt) => rt,
            Err(err) => {
                self.historical.sync_loading = false;
                self.set_error(format!("historical runtime: {err:#}"));
                cx.notify();
                return;
            }
        };
        let total_years = (year_from.max(year_to) - year_from.min(year_to) + 1) as usize;
        let progress = Arc::new(AtomicUsize::new(0));
        let progress_for_task = progress.clone();
        let progress_for_poll = progress.clone();

        let (tx, rx) = tokio::sync::oneshot::channel::<
            Result<familybook::sync::historical::HistoricalSyncReport>,
        >();
        let wiki_lang_for_result = wiki_lang.clone();
        let db_path_for_result = db_path.clone();
        runtime.spawn(async move {
            let result = familybook::sync::historical::sync_historical_events_from_service(
                &db_path,
                year_from,
                year_to,
                &country,
                &wiki_lang,
                &wiki_domain,
                progress_for_task,
            )
            .await;
            let _ = tx.send(result);
        });

        // Progress polling task — updates UI every 400ms while sync is running.
        cx.spawn({
            let total = total_years;
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    loop {
                        let processed = progress_for_poll.load(Ordering::Relaxed);
                        let still_loading = this
                            .update(&mut cx, |this, cx| {
                                this.historical.sync_progress = Some((processed, total));
                                cx.notify();
                                this.historical.sync_loading
                            })
                            .unwrap_or(false);
                        if !still_loading {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(400))
                            .await;
                    }
                }
            }
        })
        .detach();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            rx.await
                                .unwrap_or_else(|_| Err(anyhow::anyhow!("worker panicked")))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.historical.sync_loading = false;
                        this.historical.sync_progress = None;
                        match result {
                            Ok(report) => {
                                this.historical.loaded = false;
                                this.historical.page = 0;
                                this.load_historical_if_needed(cx);
                                if report.stored_global > 0 || report.stored_local > 0 {
                                    this.mark_project_dirty();
                                }
                                // Persist the language used so we can invalidate on lang change.
                                let lang_to_save = wiki_lang_for_result.clone();
                                let db = db_path_for_result.clone();
                                cx.background_executor()
                                    .spawn(async move {
                                        if let Ok(conn) = db::open_connection(&db) {
                                            if let Err(e) = familybook::db::metadata::set(
                                                &conn,
                                                "historical_events_lang",
                                                &lang_to_save,
                                            ) {
                                                log::warn!("failed to persist historical_events_lang: {e:#}");
                                            }
                                        }
                                    })
                                    .detach();
                                this.set_info(format!(
                                    "History synced: {} years · global {} · local {} ({})",
                                    report.years_processed,
                                    report.stored_global,
                                    report.stored_local,
                                    report.country
                                ));
                            }
                            Err(err) => {
                                this.set_error(format!("historical sync: {err:#}"));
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
}
