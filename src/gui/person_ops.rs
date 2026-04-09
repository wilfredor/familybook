use super::*;

impl GpuiRoot {
    pub(crate) fn load_person_detail_snapshot(
        db_path: &Path,
        person_id: &str,
    ) -> Result<PersonDetailSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let snapshot = familybook::use_cases::load_person::load(&conn, person_id)
            .with_context(|| format!("load person snapshot for {person_id}"))?;
        let siblings = snapshot
            .detail
            .as_ref()
            .map(|d| {
                familybook::db::tree::get_person_siblings(&conn, &d.person.person_id)
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        Ok(PersonDetailSnapshot {
            detail: snapshot.detail,
            media: snapshot.media,
            media_blobs: snapshot.media_blobs,
            profile_blob_id: snapshot.profile_blob_id,
            notes: snapshot.notes,
            sources: snapshot.sources,
            memories: snapshot.memories,
            timeline: snapshot.timeline,
            siblings,
        })
    }

    pub(crate) fn apply_person_detail_snapshot(
        &mut self,
        snapshot: PersonDetailSnapshot,
        cx: &mut Context<Self>,
    ) {
        // Pre-populate quick place inputs for inline editing in the facts panel
        if let Some(ref detail) = snapshot.detail {
            let bp = detail.person.birth_place.clone().unwrap_or_default();
            let dp = detail.person.death_place.clone().unwrap_or_default();
            self.explorer
                .quick_birth_place_input
                .update(cx, |input, _| input.set_content(bp));
            self.explorer
                .quick_death_place_input
                .update(cx, |input, _| input.set_content(dp));
        }
        self.explorer.person_detail = snapshot.detail;
        // Sync the active tab's display name to match the loaded person.
        if let Some(tab) = self
            .explorer
            .person_tabs
            .get_mut(self.explorer.active_tab_idx)
        {
            if let Some(ref detail) = self.explorer.person_detail {
                tab.display_name = detail
                    .person
                    .name
                    .clone()
                    .unwrap_or_else(|| detail.person.person_id.clone());
                tab.person_id = detail.person.person_id.clone();
            }
        }
        self.explorer.person_media = snapshot.media;

        // Extract image blobs to temp files for GPUI rendering.
        self.explorer.media_blob_cache.clear();
        self.explorer.portrait_blob_path = None;
        self.explorer.profile_blob_id = snapshot.profile_blob_id;
        if let Ok(conn) = familybook::db::open_connection(&self.db_path) {
            for blob in &snapshot.media_blobs {
                if blob.is_image() {
                    if let Ok(path) = familybook::db::media_blobs::extract_blob_to_temp(
                        &conn,
                        blob.id,
                        &blob.filename,
                        &self.db_path,
                    ) {
                        // If this is the profile blob, cache its portrait path too.
                        if Some(blob.id) == snapshot.profile_blob_id {
                            self.explorer.portrait_blob_path = Some(path.clone());
                        }
                        self.explorer.media_blob_cache.insert(blob.id, path);
                    }
                }
            }
            // If profile is set but wasn't extracted yet (non-image won't get a portrait path)
            // we still store the blob_id so the UI can show it.
        }
        self.explorer.person_media_blobs = snapshot.media_blobs;

        self.explorer.person_notes = snapshot.notes;
        self.explorer.person_sources = snapshot.sources;
        self.explorer.person_memories = snapshot.memories;
        self.explorer.person_timeline = snapshot.timeline;
        self.explorer.person_hist_events.clear();
        self.explorer.hist_events_loaded = false;
        self.explorer.hist_events_loading = false;
        self.explorer.hist_events_expanded = false;
        self.explorer.person_descendants = None;
        self.explorer.descendants_loading = false;
        self.explorer.descendants_expanded = false;
        self.explorer.person_siblings = snapshot.siblings;
        // Load marriage facts for the newly loaded person.
        self.handle_message(crate::gui::messages::FactsMsg::LoadMarriageFacts, cx);
    }

    pub(crate) fn load_person_detail_for_id(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Push the currently viewed person onto the back-navigation stack
        if let Some(current) = self
            .explorer
            .person_detail
            .as_ref()
            .map(|d| d.person.person_id.clone())
        {
            if current != person_id {
                self.explorer.person_nav_history.push(current);
                // Cap history depth at 20 to avoid unbounded growth
                if self.explorer.person_nav_history.len() > 20 {
                    self.explorer.person_nav_history.remove(0);
                }
            }
        }
        self.load_person_detail_internal(person_id, cx);
    }

    pub(crate) fn select_person_from_list(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.explorer.person_nav_history.clear();
        self.open_or_focus_person_tab(person_id.clone());
        self.load_person_detail_internal(person_id, cx);
    }

    pub(crate) fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev_id) = self.explorer.person_nav_history.pop() {
            self.load_person_detail_internal(prev_id, cx);
        }
    }

    /// Open a new tab for `person_id`, or focus it if already open.
    pub(crate) fn open_or_focus_person_tab(&mut self, person_id: String) {
        use crate::gui::state::explorer_state::PersonTabMeta;
        if let Some(idx) = self
            .explorer
            .person_tabs
            .iter()
            .position(|t| t.person_id == person_id)
        {
            self.explorer.active_tab_idx = idx;
        } else {
            let display_name = self
                .explorer
                .person_lookup
                .iter()
                .find(|p| p.person_id == person_id)
                .and_then(|p| p.name.clone())
                .unwrap_or_else(|| person_id.clone());
            self.explorer.person_tabs.push(PersonTabMeta {
                person_id,
                display_name,
            });
            self.explorer.active_tab_idx = self.explorer.person_tabs.len() - 1;
        }
    }

    /// Close the tab at `idx`. Loads the adjacent tab's person if it was active.
    pub(crate) fn close_person_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.explorer.person_tabs.len() {
            return;
        }
        let was_active = idx == self.explorer.active_tab_idx;
        self.explorer.person_tabs.remove(idx);

        if self.explorer.person_tabs.is_empty() {
            self.explorer.active_tab_idx = 0;
            self.explorer.person_detail = None;
            self.explorer.person_detail_loading = false;
            self.explorer.selected_person_id = None;
            cx.notify();
            return;
        }

        if was_active {
            let new_idx = if idx == 0 { 0 } else { idx - 1 };
            self.explorer.active_tab_idx = new_idx;
            let pid = self.explorer.person_tabs[new_idx].person_id.clone();
            self.explorer.person_nav_history.clear();
            self.load_person_detail_internal(pid, cx);
        } else {
            if idx < self.explorer.active_tab_idx {
                self.explorer.active_tab_idx -= 1;
            }
            cx.notify();
        }
    }

    /// Switch to tab at `idx` and load its person.
    pub(crate) fn switch_person_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.explorer.person_tabs.len() {
            return;
        }
        self.explorer.active_tab_idx = idx;
        let pid = self.explorer.person_tabs[idx].person_id.clone();
        self.explorer.person_nav_history.clear();
        self.load_person_detail_internal(pid, cx);
    }

    pub(crate) fn load_person_detail_internal(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        // Clear stale data and show loading indicator immediately
        self.explorer.person_edit.mode = false;
        self.explorer.person_detail = None;
        self.explorer.person_detail_loading = true;
        self.explorer.person_media.clear();
        self.explorer.person_media_blobs.clear();
        self.explorer.media_blob_cache.clear();
        self.explorer.profile_blob_id = None;
        self.explorer.portrait_blob_path = None;
        self.explorer.hovered_media_blob = None;
        self.explorer.confirm_delete_media_blob = None;
        self.explorer.person_media_page = 0;
        self.explorer.person_media_filter = 0;
        self.explorer.person_media_selected_key = None;
        self.explorer.person_notes.clear();
        self.explorer.person_sources.clear();
        self.explorer.person_memories.clear();
        self.explorer.person_timeline.clear();
        self.explorer.person_hist_events.clear();
        self.explorer.hist_events_loaded = false;
        self.explorer.hist_events_loading = false;
        self.explorer.hist_events_expanded = false;
        self.explorer.person_descendants = None;
        self.explorer.descendants_loading = false;
        self.explorer.descendants_expanded = false;
        self.explorer.expanded_historical_events.clear();
        // Dismiss any open relationship link panel and its state
        self.rel_link.mode = None;
        self.explorer.hovered_relative = None;
        self.explorer.rel_delete_confirm = None;
        self.explorer.person_delete_confirm = None;
        self.explorer.person_edit.validation = PersonEditValidation::default();
        self.rel_link.input.update(cx, |i, _| i.clear());
        cx.notify();

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();
        // Read token now (before spawn) — None if not authenticated
        let maybe_token = Self::load_fs_session_snapshot(&db_path)
            .ok()
            .and_then(|s| s.token)
            .filter(|t| !t.trim().is_empty());
        let maybe_api_base = self.load_fs_api_base_url_for_worker().ok();

        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let pid = person_id.clone();
                let db_path2 = db_path.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_person_detail_snapshot(&db_path2, &pid) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.explorer.person_detail_loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.apply_person_detail_snapshot(snapshot, cx);
                            if this.explorer.person_edit.auto_edit_after_load {
                                this.explorer.person_edit.auto_edit_after_load = false;
                                this.begin_person_edit(cx);
                            }
                        }
                        Err(err) => {
                            this.set_error(format!("load details {person_id}: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();

                // After detail loads, trigger download of any pending media (portrait + images)
                // only if we have an authenticated token
                if let (Some(token), Some(api_base)) = (maybe_token, maybe_api_base) {
                    let rt = shared_worker_runtime();
                    if let Ok(rt) = rt {
                        let person_id2 = person_id.clone();
                        let db_path3 = db_path.clone();
                        let assets3 = assets_path.clone();
                        let cancel = CancellationToken::new();
                        rt.spawn(async move {
                            let client = familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                                token, api_base,
                            );
                            let dummy_tx = {
                                let (tx, _rx) =
                                    tokio::sync::mpsc::unbounded_channel::<familybook::sync::queue::SyncProgressEvent>();
                                tx
                            };
                            familybook::sync::tree_import_media::download_pending_portraits(
                                &client,
                                &db_path3,
                                &assets3,
                                &[person_id2.clone()],
                                &dummy_tx,
                                &cancel,
                            )
                            .await;
                        });

                        // After download completes, reload the person detail to show new images
                        cx.background_executor()
                            .timer(std::time::Duration::from_secs(3))
                            .await;
                        this.update(&mut cx, |this, cx| {
                            // Synchronous reload after pending portrait download completes.
                            this.explorer.person_edit.mode = false;
                            if let Ok(snapshot) =
                                Self::load_person_detail_snapshot(&this.db_path, &person_id)
                            {
                                this.apply_person_detail_snapshot(snapshot, cx);
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                }
            }
        })
        .detach();
    }
}
