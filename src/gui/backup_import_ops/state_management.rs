use super::*;

impl GpuiRoot {
    /// Clear all derived in-memory state so a fresh data source can be loaded.
    pub(crate) fn reset_in_memory_state(&mut self) {
        self.tree.zoom = 1.0;
        self.tree.pan_x = 0.0;
        self.tree.pan_y = 0.0;
        self.tree.tree_w = 0.0;
        self.tree.tree_h = 0.0;
        self.tree.dragging = false;
        self.tree.drag_moved = false;
        self.tree.drag_button = None;
        self.tree.drag_start_cursor = None;
        self.tree.drag_start_pan_x = 0.0;
        self.tree.drag_start_pan_y = 0.0;
        self.tree.pan_target_x = 0.0;
        self.tree.pan_target_y = 0.0;
        self.tree.pan_animating = false;
        self.tree.expanded_siblings.clear();
        self.tree.siblings_cache.clear();
        self.tree.expanded_ancestors.clear();
        self.tree.ancestors_cache.clear();
        self.tree.collapsed_ancestors_nodes.clear();
        self.tree.expanded_children_nodes.clear();
        self.tree.children_cache.clear();
        self.tree.collapsed_children_nodes.clear();
        self.tree.active_spouse_id = None;
        self.tree.spouse_menu_open = false;
        self.tree.expanded_spouses.clear();
        self.tree.spouses_cache.clear();
        self.tree.node_spouse_menu_open = None;
        self.tree.node_spouses_available.clear();
        self.tree.couple_children_cache.clear();
        self.tree.last_auto_enriched_root = None;
        self.tree.layout_combo_open = false;
        self.tree.node_add_menu_open = None;
        self.tree.hovered_node_idx = None;
        self.tree.highlighted_path_ids.clear();
        self.tree.layout_prev = None;
        self.tree.layout_target = None;
        self.tree.layout_anim_t = 0.0;
        self.tree.layout_animating = false;
        self.tree.family_tree = None;
        self.tree.pedigree = None;
        self.tree.layout = None;
        self.explorer.person_lookup.clear();
        self.explorer.root_person_id.clear();
        self.explorer.selected_person_id = None;
        self.explorer.people_lookup_loading = false;
        self.explorer.person_detail = None;
        self.explorer.person_detail_loading = false;
        self.explorer.person_nav_history.clear();
        self.explorer.tab_nav_back.clear();
        self.explorer.tab_nav_forward.clear();
        self.explorer.person_media.clear();
        self.explorer.person_media_filter = 0;
        self.explorer.person_media_page = 0;
        self.explorer.person_media_selected_key = None;
        self.explorer.person_notes.clear();
        self.explorer.person_sources.clear();
        self.explorer.person_memories.clear();
        self.explorer.person_timeline.clear();
        self.explorer.people_page = 0;
        self.explorer.people_last_filter.clear();
        self.explorer.hovered_relative = None;
        self.explorer.expanded_historical_events.clear();
        self.explorer.hovered_media_blob = None;
        self.explorer.confirm_delete_media_blob = None;
        self.explorer.person_media_blobs.clear();
        self.explorer.media_blob_cache.clear();
        self.explorer.profile_blob_id = None;
        self.explorer.portrait_blob_path = None;
        self.explorer.person_delete_confirm = None;
        self.explorer.rel_delete_confirm = None;
        self.explorer.person_form = None;
        self.rel_link.mode = None;
        self.conn.result = None;
        self.conn.loading = false;
        self.conn.source_id = None;
        self.conn.target_id = None;
        self.conn.hub_id = None;
        self.conn.hub_people.clear();
        self.conn.hub_result = None;
        self.conn.hub_loading = false;
        self.historical.loaded = false;
        self.historical.loading = false;
        self.historical.events.clear();
        self.historical.form_show = false;
        self.map_people.clear();
        self.map_people_loaded = false;
        self.map_geocache.clear();
        self.map_geocoding_total = 0;
        self.map_geocoding_done = 0;
        self.map_geocoding_running = false;
        self.map_geocoding_refresh_pending = false;
        self.map_zoom = 1.0;
        self.map_pan_x = 0.0;
        self.map_pan_y = 0.0;
        self.map_drag_last = None;
        self.map_hovered_person_id = None;
        self.tree.descendants = None;
        self.dedupe_loaded = false;
        self.dedupe_loading = false;
        self.dedupe_page = 0;
        self.dedupe_candidates.clear();
        self.sync.loaded = false;
        self.sync.loading = false;
        self.sync.runs.clear();
        self.sync.queue_count = 0;
        self.sync.stub_count = 0;
        self.sync.progress_completed = 0;
        self.sync.progress_total = 0;
        self.sync.progress_detail.clear();
        self.sync.log.clear();
        self.sync.log_next_id = 1;
        self.sync.poller_running = false;
        self.fs.fs_connected = false;
        self.fs.fs_username = None;
        self.fs.fs_pending_auth = None;
        self.fs.fs_auth_in_progress = false;
        self.fs.fs_auth_rx = None;
        self.fs.fs_auth_poller_running = false;
        self.fs.fs_callback_rx = None;
        self.fs.fs_auto_callback_received = false;
        self.fs.fs_pending_auth_started = None;
        self.book_loaded = false;
        self.book_loading = false;
        self.book_markdown = None;
        self.db_status = None;
        self.db_status_loading = false;
        self.dna.loaded = false;
        self.dna.person_id = None;
        self.dna.summary = None;
        self.dna.ethnicity = None;
        self.dna.matches = None;
        self.dna.painter = None;
        self.dna.haplogroups = None;
        self.dna.traits = None;
        self.layout.global_search_open = false;
        self.layout.wizard_import_menu_open = false;
        self.layout.showing_recent_fbooks = false;
        self.layout.confirm_close_project = false;
        self.pending_project_action = None;
        self.continue_pending_project_action_after_save = false;
        self.workspace_recovery_mode = false;
        self.gedcom_pending_import = None;
        self.gedcom_conflict_resolutions.clear();
    }

    fn sync_project_root_inputs(&mut self, cx: &mut Context<GpuiRoot>) {
        let value = self.explorer.root_person_id.clone();
        self.sync.input_root.update(cx, |input, _| {
            input.set_content(value.clone());
        });
        self.fs.settings_root_input.update(cx, |input, _| {
            input.set_content(value.clone());
        });
    }

    /// Reload people lookup, tree, and selected-person detail after a data change.
    pub(crate) fn reload_after_import(&mut self, cx: &mut Context<GpuiRoot>) -> Result<()> {
        self.load_people_lookup()
            .context("reload people after import")?;
        self.sync_project_root_inputs(cx);
        if let Err(err) = self.refresh_fs_session_state() {
            log::warn!("reload FamilySearch session state: {err:#}");
            self.fs.fs_connected = false;
            self.fs.fs_username = None;
        }

        if !self.explorer.root_person_id.trim().is_empty() {
            let root = self.explorer.root_person_id.clone();
            if self.load_tree_for_root(root).is_err() {
                if let Some(first) = self.explorer.person_lookup.first() {
                    if let Err(e) = self.load_tree_for_root(first.person_id.clone()) {
                        log::warn!("failed to load fallback tree root: {e:#}");
                    }
                }
            }
        }

        if let Some(selected) = self.explorer.selected_person_id.clone() {
            self.explorer.person_edit.mode = false;
            if let Ok(snap) = Self::load_person_detail_snapshot(&self.db_path, &selected) {
                self.apply_person_detail_snapshot(snap, cx);
            }
        } else {
            self.explorer.person_detail = None;
        }

        self.load_map_people(cx);

        Ok(())
    }
}
