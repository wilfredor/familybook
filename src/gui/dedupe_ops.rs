use super::*;

impl GpuiRoot {
    /// Merge two duplicate person records.
    ///
    /// Keeps `keep_id` and removes `drop_id`. All relationships that pointed
    /// at `drop_id` are re-pointed at `keep_id` (skipping any that would
    /// create a duplicate relationship row). Then `drop_id` is deleted.
    pub(crate) fn do_merge_duplicates(
        &mut self,
        keep_id: String,
        drop_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dedupe_loading {
            return;
        }

        let keep = keep_id.trim().to_uppercase();
        let drop = drop_id.trim().to_uppercase();
        if keep.is_empty() || drop.is_empty() || keep == drop {
            self.set_error(i18n::t(self.lang).status_invalid_pair);
            cx.notify();
            return;
        }

        self.dedupe_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let keep_for_msg = keep.clone();
                let drop_for_msg = drop.clone();

                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .with_context(|| format!("open db {}", db_path.display()))?;

                        // Re-point relationships: rows where drop is the person_id
                        conn.execute(
                            "UPDATE OR IGNORE relationships
                             SET person_id = ?1
                             WHERE person_id = ?2",
                            rusqlite::params![&keep, &drop],
                        )
                        .context("re-point relationships (person_id)")?;
                        // Re-point relationships: rows where drop is the related_person_id
                        conn.execute(
                            "UPDATE OR IGNORE relationships
                             SET related_person_id = ?1
                             WHERE related_person_id = ?2",
                            rusqlite::params![&keep, &drop],
                        )
                        .context("re-point relationships (related_person_id)")?;

                        // Delete now-orphaned relationship rows that still reference drop
                        // (these were kept as duplicates by IGNORE above).
                        conn.execute(
                            "DELETE FROM relationships WHERE person_id = ?1 OR related_person_id = ?1",
                            rusqlite::params![&drop],
                        )
                        .context("cleanup orphaned relationships for dropped person")?;

                        // Delete the dropped person (cascade deletes their own data).
                        db::people::delete_person_cascade(&conn, &drop)
                            .context("delete dropped person")?;

                        // Record the merge so the pair won't reappear in the list.
                        db::dedupe::ignore_duplicate_pair(
                            &conn,
                            &keep,
                            &drop,
                            Some("merged"),
                        )
                        .context("record merged pair")?;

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
                                "Merged: {keep_for_msg} ← {drop_for_msg}"
                            ));
                            this.mark_project_dirty();
                            // Refresh the explorer list since a person was removed.
                            this.load_people_lookup_async(false, cx);
                        }
                        Err(err) => this.set_error(format!("merge duplicates: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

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
            self.set_error(i18n::t(self.lang).status_invalid_pair_ignore);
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
                            this.mark_project_dirty();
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
