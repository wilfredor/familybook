use super::*;

impl GpuiRoot {
    /// Delete a historical event by its position index in `self.historical.events`.
    ///
    /// `DeleteHistoricalEvent` carries an `i64` that represents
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
                let total_pages = self.historical.events.len().div_ceil(ITEMS_PER_PAGE).max(1);
                if self.historical.page >= total_pages {
                    self.historical.page = total_pages.saturating_sub(1);
                }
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
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let events = db::events::list_historical_events(
                            &conn, None, None, None, None, Some(&wiki_lang), 0, 500,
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
