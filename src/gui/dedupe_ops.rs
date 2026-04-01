use super::*;

impl GpuiRoot {
    pub(crate) fn load_dedupe_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.dedupe_loaded || self.dedupe_loading {
            return;
        }
        self.dedupe_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_dedupe_candidates(&db_path) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.dedupe_loading = false;
                    match result {
                        Ok(items) => {
                            this.dedupe_candidates = items;
                            this.dedupe_loaded = true;
                        }
                        Err(err) => this.set_error(format!("load duplicates: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub(crate) fn load_dedupe_candidates(db_path: &Path) -> Result<Vec<DupeCandidate>> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let result =
            db::dedupe::list_duplicate_candidates(&conn, 200, 55, 0).context("list dedupe")?;
        Ok(result.items)
    }

    pub(crate) fn ignore_dedupe_pair(
        &mut self,
        left_person_id: String,
        right_person_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dedupe_loading {
            return;
        }

        let left = left_person_id.trim().to_uppercase();
        let right = right_person_id.trim().to_uppercase();
        if left.is_empty() || right.is_empty() || left == right {
            self.set_error("Par invalido para ignorar.");
            cx.notify();
            return;
        }

        self.dedupe_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let left_for_message = left.clone();
                let right_for_message = right.clone();

                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .with_context(|| format!("open db {}", db_path.display()))?;
                        db::dedupe::ignore_duplicate_pair(
                            &conn,
                            &left,
                            &right,
                            Some("manual_ignore"),
                        )
                        .context("ignore dedupe pair")?;
                        Self::load_dedupe_candidates(&db_path)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.dedupe_loading = false;
                    match result {
                        Ok(items) => {
                            this.dedupe_candidates = items;
                            this.dedupe_loaded = true;

                            let total_pages =
                                this.dedupe_candidates.len().div_ceil(ITEMS_PER_PAGE).max(1);
                            if this.dedupe_page >= total_pages {
                                this.dedupe_page = total_pages.saturating_sub(1);
                            }

                            this.set_info(format!(
                                "Par ignorado: {left_for_message} ↔ {right_for_message}"
                            ));
                        }
                        Err(err) => this.set_error(format!("ignorar duplicado: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}
