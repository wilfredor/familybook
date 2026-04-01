use super::*;

impl GpuiRoot {
    pub(crate) fn save_historical_form(&mut self, cx: &mut Context<Self>) {
        let title = self
            .historical.input_title
            .read(cx)
            .content()
            .trim()
            .to_string();
        let start_str = self
            .historical.input_start_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let end_str = self
            .historical.input_end_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let desc = self
            .historical.input_desc
            .read(cx)
            .content()
            .trim()
            .to_string();
        let source_url = self
            .historical.input_source_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let match_terms_raw = self
            .historical.input_match_terms
            .read(cx)
            .content()
            .trim()
            .to_string();

        if title.is_empty() {
            self.set_error("Event title is required.");
            cx.notify();
            return;
        }

        let start_year: i64 = match start_str.parse() {
            Ok(v) => v,
            Err(_) => {
                self.set_error("Invalid start year.");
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
                    self.set_error("Invalid end year.");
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
        };

        match db::open_connection(&self.db_path)
            .and_then(|conn| db::events::upsert_historical_event(&conn, &params))
        {
            Ok(_) => {
                self.set_info("Evento guardado correctamente.");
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
            .historical.sync_input_year_from
            .read(cx)
            .content()
            .trim()
            .to_string();
        let year_to_raw = self
            .historical.sync_input_year_to
            .read(cx)
            .content()
            .trim()
            .to_string();
        let country_raw = self
            .historical.sync_input_country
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
        runtime.spawn(async move {
            let result = familybook::sync::historical::sync_historical_events_from_service(
                &db_path,
                year_from,
                year_to,
                &country,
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

    /// Delete a historical event by its position index in `self.historical.events`.
    ///
    /// The `AppMessage::DeleteHistoricalEvent` carries an `i64` that represents
    /// the index (row number) of the event in the currently loaded list, not a
    /// database row-id. We use it to look up the `event_key` string, then call
    /// `db::events::delete_event`.
    pub(crate) fn delete_historical_event(&mut self, index: i64, cx: &mut Context<Self>) {
        let idx = index as usize;
        let Some(event) = self.historical.events.get(idx) else {
            self.set_error(format!("No historical event at index {index}"));
            cx.notify();
            return;
        };
        let event_key = event.event_key.clone();
        match db::open_connection(&self.db_path)
            .and_then(|conn| db::events::delete_event(&conn, &event_key))
        {
            Ok(_) => {
                self.historical.events.remove(idx);
                let total_pages =
                    self.historical.events.len().div_ceil(ITEMS_PER_PAGE).max(1);
                if self.historical.page >= total_pages {
                    self.historical.page = total_pages.saturating_sub(1);
                }
                self.set_info(format!("Evento eliminado: {event_key}"));
            }
            Err(err) => {
                self.set_error(format!("delete historical event: {err:#}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn load_historical_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.historical.loaded || self.historical.loading {
            return;
        }
        self.historical.loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let events = db::events::list_historical_events(
                            &conn, None, None, None, None, 0, 500,
                        )
                        .context("list historical events")?;
                        Ok::<_, anyhow::Error>(events)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.historical.loading = false;
                    match result {
                        Ok(events) => {
                            this.historical.events = events;
                            this.historical.loaded = true;
                        }
                        Err(err) => this.set_error(format!("load history: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

}
