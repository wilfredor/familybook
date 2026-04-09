use super::*;

impl GpuiRoot {
    /// Delete a historical event by its position index in `self.historical.events` (current page).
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
                self.historical.total_count = self.historical.total_count.saturating_sub(1);
                // Clamp page if we deleted the last item on the last page
                let total_pages = self.historical.total_count.div_ceil(ITEMS_PER_PAGE).max(1);
                if self.historical.page >= total_pages {
                    self.historical.page = total_pages.saturating_sub(1);
                }
                self.historical.loaded = false;
                self.load_historical_if_needed(cx);
                self.mark_project_dirty();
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
        let wiki_lang = self.historical.wiki_lang.clone();
        let filter_lang = self.historical.filter_lang.clone();
        let page = self.historical.page;
        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let lang_filter = filter_lang.as_deref().or(Some(wiki_lang.as_str()));
                        let total = db::events::count_historical_events(
                            &conn, None, None, None, None, lang_filter,
                        )
                        .context("count historical events")?;
                        let events = db::events::list_historical_events(
                            &conn, None, None, None, None, lang_filter,
                            page * ITEMS_PER_PAGE, ITEMS_PER_PAGE,
                        )
                        .context("list historical events")?;
                        let langs = db::events::list_distinct_event_langs(&conn)
                            .unwrap_or_default();
                        Ok::<_, anyhow::Error>((events, total, langs))
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.historical.loading = false;
                    match result {
                        Ok((events, total, langs)) => {
                            this.historical.events = events;
                            this.historical.total_count = total;
                            this.historical.available_langs = langs;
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
