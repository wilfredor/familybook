use super::*;

impl GpuiRoot {
    pub(super) fn save_historical_form(&mut self, cx: &mut Context<Self>) {
        let title = self
            .historical_input_title
            .read(cx)
            .content()
            .trim()
            .to_string();
        let start_str = self
            .historical_input_start_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let end_str = self
            .historical_input_end_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let desc = self
            .historical_input_desc
            .read(cx)
            .content()
            .trim()
            .to_string();
        let source_url = self
            .historical_input_source_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let match_terms_raw = self
            .historical_input_match_terms
            .read(cx)
            .content()
            .trim()
            .to_string();

        if title.is_empty() {
            self.set_error("El título del evento es obligatorio.");
            cx.notify();
            return;
        }

        let start_year: i64 = match start_str.parse() {
            Ok(v) => v,
            Err(_) => {
                self.set_error("Año de inicio inválido.");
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
                    self.set_error("Año de fin inválido.");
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
        let scope = self.historical_form_scope.clone();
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
                self.historical_form_show = false;
                self.historical_loaded = false;
                self.load_historical_if_needed(cx);
                // Clear inputs
                self.historical_input_title.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_start_year.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_end_year.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_desc.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_source_url.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_match_terms.update(cx, |inp, cx| {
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

    pub(super) fn sync_historical_from_service(&mut self, cx: &mut Context<Self>) {
        if self.historical_sync_loading {
            return;
        }

        let year_from_raw = self
            .historical_sync_input_year_from
            .read(cx)
            .content()
            .trim()
            .to_string();
        let year_to_raw = self
            .historical_sync_input_year_to
            .read(cx)
            .content()
            .trim()
            .to_string();
        let country_raw = self
            .historical_sync_input_country
            .read(cx)
            .content()
            .trim()
            .to_string();

        let year_from = match year_from_raw.parse::<i64>() {
            Ok(value) => value,
            Err(_) => {
                self.set_error("Año inicial inválido para sync histórico.");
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
                    self.set_error("Año final inválido para sync histórico.");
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

        self.historical_sync_loading = true;
        self.set_info(format!(
            "Sincronizando histórico {}-{} ({country})...",
            year_from.min(year_to),
            year_from.max(year_to)
        ));
        cx.notify();

        let db_path = self.db_path.clone();
        let runtime = match shared_worker_runtime() {
            Ok(rt) => rt,
            Err(err) => {
                self.historical_sync_loading = false;
                self.set_error(format!("runtime histórico: {err:#}"));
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
                                this.historical_sync_progress = Some((processed, total));
                                cx.notify();
                                this.historical_sync_loading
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
                        this.historical_sync_loading = false;
                        this.historical_sync_progress = None;
                        match result {
                            Ok(report) => {
                                this.historical_loaded = false;
                                this.historical_page = 0;
                                this.load_historical_if_needed(cx);
                                this.set_info(format!(
                                    "Histórico sincronizado: {} años · global {} · local {} ({})",
                                    report.years_processed,
                                    report.stored_global,
                                    report.stored_local,
                                    report.country
                                ));
                            }
                            Err(err) => {
                                this.set_error(format!("sync histórico: {err:#}"));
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

    pub(super) fn load_historical_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.historical_loaded || self.historical_loading {
            return;
        }
        self.historical_loading = true;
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
                    this.historical_loading = false;
                    match result {
                        Ok(events) => {
                            this.historical_events = events;
                            this.historical_loaded = true;
                        }
                        Err(err) => this.set_error(format!("cargar historico: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}
