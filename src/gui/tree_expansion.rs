use super::*;

impl GpuiRoot {
    pub(crate) fn clear_non_root_spouse_views(&mut self, keep_person_id: Option<&str>) -> bool {
        let mut changed = false;

        if self
            .tree
            .node_spouse_menu_open
            .as_deref()
            .is_some_and(|pid| Some(pid) != keep_person_id)
        {
            self.tree.node_spouse_menu_open = None;
            changed = true;
        }

        let expanded_before = self.tree.expanded_spouses.len();
        self.tree
            .expanded_spouses
            .retain(|pid| Some(pid.as_str()) == keep_person_id);
        if self.tree.expanded_spouses.len() != expanded_before {
            changed = true;
        }

        let cache_before = self.tree.spouses_cache.len();
        self.tree
            .spouses_cache
            .retain(|pid, _| Some(pid.as_str()) == keep_person_id);
        if self.tree.spouses_cache.len() != cache_before {
            changed = true;
        }

        changed
    }

    fn constrain_spouse_views_to_path(&mut self, person_id: &str) -> (bool, String) {
        let mut changed = false;
        let mut current = person_id.to_string();
        let mut visited = std::collections::HashSet::new();
        let mut chain: Vec<(String, familybook::db::tree::PersonSummary)> = Vec::new();

        while visited.insert(current.clone()) {
            let parent_link = self
                .tree
                .spouses_cache
                .iter()
                .find_map(|(anchor_id, spouses)| {
                    spouses
                        .iter()
                        .find(|spouse| spouse.person_id == current)
                        .cloned()
                        .map(|spouse| (anchor_id.clone(), spouse))
                });
            let Some((anchor_id, spouse)) = parent_link else {
                break;
            };
            current = anchor_id.clone();
            chain.push((anchor_id, spouse));
        }

        let allowed_anchor_ids: std::collections::HashSet<String> = chain
            .iter()
            .map(|(anchor_id, _)| anchor_id.clone())
            .collect();

        let cache_before = self.tree.spouses_cache.len();
        self.tree
            .spouses_cache
            .retain(|anchor_id, _| allowed_anchor_ids.contains(anchor_id));
        if self.tree.spouses_cache.len() != cache_before {
            changed = true;
        }
        for (anchor_id, spouse) in &chain {
            let needs_update = self
                .tree
                .spouses_cache
                .get(anchor_id)
                .is_none_or(|existing| {
                    existing.len() != 1 || existing[0].person_id != spouse.person_id
                });
            if needs_update {
                self.tree
                    .spouses_cache
                    .insert(anchor_id.clone(), vec![spouse.clone()]);
                changed = true;
            }
        }

        let expanded_before = self.tree.expanded_spouses.len();
        self.tree
            .expanded_spouses
            .retain(|anchor_id| allowed_anchor_ids.contains(anchor_id));
        if self.tree.expanded_spouses.len() != expanded_before {
            changed = true;
        }
        for anchor_id in allowed_anchor_ids {
            if self.tree.expanded_spouses.insert(anchor_id) {
                changed = true;
            }
        }

        (changed, current)
    }

    fn focus_root_spouse_branch_if_needed(&mut self, person_id: &str) -> bool {
        let Some(family_tree) = self.tree.family_tree.as_ref() else {
            return false;
        };
        let is_root_spouse = family_level_nodes(family_tree, "spouse")
            .iter()
            .any(|spouse| spouse.person_id == person_id);
        if !is_root_spouse {
            return false;
        }
        if self.tree.active_spouse_id.as_deref() == Some(person_id) {
            return false;
        }
        self.tree.active_spouse_id = Some(person_id.to_string());
        self.tree.spouse_menu_open = false;
        true
    }

    fn prepare_exclusive_spouse_branch(&mut self, person_id: &str) -> bool {
        let (mut changed, root_focus_person_id) = self.constrain_spouse_views_to_path(person_id);
        if self.focus_root_spouse_branch_if_needed(&root_focus_person_id) {
            changed = true;
        }
        if self.tree.spouse_menu_open {
            self.tree.spouse_menu_open = false;
            changed = true;
        }
        changed
    }

    pub(crate) fn enqueue_and_auto_sync_layout_stubs(
        &mut self,
        root: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.fs.fs_connected || self.sync.running {
            return;
        }
        if self.tree.last_auto_enriched_root.as_deref() == Some(root) {
            return; // already triggered for this root
        }

        let Some(layout) = &self.tree.layout else {
            return;
        };

        // Collect all visible stub nodes. Skip local GED-... IDs — those are local-only
        // persons that will never exist in FamilySearch.
        let stub_ids: Vec<String> = layout
            .nodes
            .iter()
            .filter(|node| {
                node.is_stub
                    && !node.person_id.is_empty()
                    && !node.person_id.to_uppercase().starts_with("GED-")
            })
            .map(|node| node.person_id.clone())
            .collect();

        if stub_ids.is_empty() {
            return;
        }

        self.tree.last_auto_enriched_root = Some(root.to_string());

        let db_path = self.db_path.clone();
        let stub_count = stub_ids.len();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)
                                .context("open db for auto-enrich")?;
                            familybook::db::sync::enqueue_persons_for_sync(&conn, &stub_ids, 50)
                        })
                        .await;

                    let _ =
                        this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| match result {
                            Ok(enqueued) if enqueued > 0 => {
                                this.push_sync_log(format!(
                                    "Auto-enrich: {enqueued}/{stub_count} tree profiles queued."
                                ));
                                let _ = this.start_sync_worker(FsWorkerMode::Sync, cx);
                            }
                            _ => {}
                        });
                }
            },
        )
        .detach();
    }

    pub(crate) fn toggle_siblings_for_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.tree.expanded_siblings.contains(&person_id) {
            self.tree.expanded_siblings.remove(&person_id);
            self.tree.siblings_cache.remove(&person_id);
            self.set_layout_animated(self.compose_tree_graph_layout(), cx);
            cx.notify();
        } else {
            let db_path = self.db_path.clone();
            let pid = person_id.clone();
            cx.spawn(
                move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let conn = familybook::db::open_connection(&db_path)
                                    .context("open db for siblings")?;
                                familybook::db::tree::get_person_siblings(&conn, &pid)
                            })
                            .await;

                        let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                            match result {
                                Ok(list) if list.is_empty() => {}
                                Ok(list) => {
                                    let n = list.len();
                                    this.tree.expanded_siblings.insert(person_id.clone());
                                    this.tree.siblings_cache.insert(person_id.clone(), list);
                                    this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                    // Pan to center the node + siblings cluster
                                    if let Some(layout) = &this.tree.layout {
                                        if let Some(node) =
                                            layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                        {
                                            // Siblings span to the left: node_x down to node_x - n*H_SPACING
                                            let cluster_center_x =
                                                node.center.x - (n as f32 * H_SPACING) / 2.0;
                                            let target_pan_x = -cluster_center_x * this.tree.zoom;
                                            let target_pan_y = -node.center.y * this.tree.zoom;
                                            this.animate_pan_to(target_pan_x, target_pan_y, cx);
                                        }
                                    }
                                }
                                Err(err) => {
                                    this.set_error(format!("Error loading siblings: {err:#}"));
                                }
                            }
                            cx.notify();
                        });
                    }
                },
            )
            .detach();
        }
    }

    pub(crate) fn expand_parents_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        cx.notify();
        if self.tree.collapsed_ancestors_nodes.contains(&person_id) {
            self.tree.collapsed_ancestors_nodes.remove(&person_id);
            cx.notify();
            return;
        }
        if self.tree.expanded_ancestors.contains(&person_id) {
            self.tree.expanded_ancestors.remove(&person_id);
            self.tree.ancestors_cache.remove(&person_id);
            self.set_layout_animated(self.compose_tree_graph_layout(), cx);
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_parent(&person_id) {
            self.tree.collapsed_ancestors_nodes.insert(person_id);
            cx.notify();
            return;
        }
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)
                                .context("open db for parent expansion")?;
                            familybook::db::tree::get_person_direct_parents(&conn, &pid)
                        })
                        .await;
                    let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                        match result {
                            Ok(list) if list.is_empty() => {}
                            Ok(list) => {
                                this.tree.expanded_ancestors.insert(person_id.clone());
                                this.tree.collapsed_ancestors_nodes.remove(&person_id);
                                this.tree.ancestors_cache.insert(person_id.clone(), list);
                                this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                if let Some(layout) = &this.tree.layout {
                                    if let Some(node) =
                                        layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                    {
                                        let target_pan_x = -node.center.x * this.tree.zoom;
                                        let target_pan_y = -(node.center.y
                                            - crate::gui::V_SPACING / 2.0)
                                            * this.tree.zoom;
                                        this.animate_pan_to(target_pan_x, target_pan_y, cx);
                                    }
                                }
                            }
                            Err(err) => {
                                this.set_error(format!("Error loading parents: {err:#}"));
                            }
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    /// Called when ⚭ is clicked on a non-root node.
    /// - If the picker is already open for this node → close it.
    /// - If there are multiple spouses available → open the picker so the user can switch.
    /// - If there is only one spouse available → toggle that single visible spouse branch.
    /// - Otherwise → fetch all spouses; if only one expand immediately, else open picker.
    pub(crate) fn toggle_spouse_for_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Picker open → just close it.
        if self.tree.node_spouse_menu_open.as_deref() == Some(person_id.as_str()) {
            self.tree.node_spouse_menu_open = None;
            cx.notify();
            return;
        }
        // Need to fetch spouses first; then decide: single → expand, multiple → picker.
        // If we already have the available list cached, use it directly.
        if let Some(list) = self.tree.node_spouses_available.get(&person_id).cloned() {
            if list.len() > 1 {
                let layout_changed = self.prepare_exclusive_spouse_branch(&person_id);
                self.tree.node_spouse_menu_open = Some(person_id);
                if layout_changed {
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                }
            } else if list.len() == 1 {
                if self.tree.expanded_spouses.contains(&person_id) {
                    self.tree.expanded_spouses.remove(&person_id);
                    self.tree.spouses_cache.remove(&person_id);
                    self.tree.node_spouse_menu_open = None;
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                } else {
                    self.prepare_exclusive_spouse_branch(&person_id);
                    self.tree.expanded_spouses.insert(person_id.clone());
                    self.tree.spouses_cache.insert(person_id, list);
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                }
            }
            cx.notify();
            return;
        }
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)
                                .context("open db for spouse expansion")?;
                            let mut spouses =
                                familybook::db::tree::get_person_direct_spouses(&conn, &pid)?;
                            // For each spouse fetch the children shared with person.
                            let mut children_per_spouse: std::collections::HashMap<
                                String,
                                Vec<familybook::db::tree::PersonSummary>,
                            > = std::collections::HashMap::new();
                            for sp in &spouses {
                                let shared = familybook::db::tree::get_shared_children(
                                    &conn,
                                    &pid,
                                    &sp.person_id,
                                )?;
                                if !shared.is_empty() {
                                    children_per_spouse.insert(sp.person_id.clone(), shared);
                                }
                            }
                            spouses.sort_by(|left, right| {
                                let left_children = children_per_spouse
                                    .get(&left.person_id)
                                    .map(Vec::len)
                                    .unwrap_or(0);
                                let right_children = children_per_spouse
                                    .get(&right.person_id)
                                    .map(Vec::len)
                                    .unwrap_or(0);
                                right_children
                                    .cmp(&left_children)
                                    .then_with(|| {
                                        let left_label = left
                                            .name
                                            .as_deref()
                                            .map(str::trim)
                                            .filter(|value| !value.is_empty())
                                            .unwrap_or(left.person_id.as_str())
                                            .to_lowercase();
                                        let right_label = right
                                            .name
                                            .as_deref()
                                            .map(str::trim)
                                            .filter(|value| !value.is_empty())
                                            .unwrap_or(right.person_id.as_str())
                                            .to_lowercase();
                                        left_label.cmp(&right_label)
                                    })
                                    .then_with(|| left.person_id.cmp(&right.person_id))
                            });
                            Ok::<_, anyhow::Error>((spouses, children_per_spouse))
                        })
                        .await;
                    let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                        match result {
                            Ok((spouses, _)) if spouses.is_empty() => {}
                            Ok((spouses, children_per_spouse)) => {
                                this.tree
                                    .node_spouses_available
                                    .insert(person_id.clone(), spouses.clone());
                                this.tree
                                    .couple_children_cache
                                    .insert(person_id.clone(), children_per_spouse);
                                if spouses.len() == 1 {
                                    this.prepare_exclusive_spouse_branch(&person_id);
                                    this.tree.expanded_spouses.insert(person_id.clone());
                                    this.tree.spouses_cache.insert(person_id.clone(), spouses);
                                    this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                } else {
                                    let layout_changed =
                                        this.prepare_exclusive_spouse_branch(&person_id);
                                    this.tree.node_spouse_menu_open = Some(person_id.clone());
                                    if layout_changed {
                                        this.set_layout_animated(
                                            this.compose_tree_graph_layout(),
                                            cx,
                                        );
                                    }
                                }
                            }
                            Err(err) => {
                                this.set_error(format!("Error loading spouse: {err:#}"));
                            }
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    /// Called when a specific spouse is selected from the non-root picker menu.
    pub(crate) fn set_node_active_spouse(
        &mut self,
        person_id: String,
        spouse_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.prepare_exclusive_spouse_branch(&person_id);
        self.tree.node_spouse_menu_open = None;
        if let Some(sp_id) = spouse_id {
            // Find the full PersonSummary for the selected spouse.
            let spouse = self
                .tree
                .node_spouses_available
                .get(&person_id)
                .and_then(|list| list.iter().find(|s| s.person_id == sp_id).cloned());
            if let Some(sp) = spouse {
                self.tree.expanded_spouses.insert(person_id.clone());
                self.tree.spouses_cache.insert(person_id, vec![sp]);
            }
        } else {
            // "All" option: show every spouse.
            if let Some(list) = self.tree.node_spouses_available.get(&person_id).cloned() {
                self.tree.expanded_spouses.insert(person_id.clone());
                self.tree.spouses_cache.insert(person_id, list);
            }
        }
        self.set_layout_animated(self.compose_tree_graph_layout(), cx);
        cx.notify();
    }

    pub(crate) fn expand_children_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        cx.notify();
        if self.tree.collapsed_children_nodes.contains(&person_id) {
            // Toggle back on — show currently visible children branch again.
            self.tree.collapsed_children_nodes.remove(&person_id);
            cx.notify();
            return;
        }
        if self.tree.expanded_children_nodes.contains(&person_id) {
            // Toggle off — collapse children of this node.
            self.tree.expanded_children_nodes.remove(&person_id);
            self.tree.children_cache.remove(&person_id);
            self.set_layout_animated(self.compose_tree_graph_layout(), cx);
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_child(&person_id) {
            // Visible children below this node exist and are not the current root;
            // collapse that descendant branch.
            self.tree.collapsed_children_nodes.insert(person_id);
            cx.notify();
            return;
        }
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)
                                .context("open db for children expansion")?;
                            familybook::db::tree::get_person_direct_children(&conn, &pid)
                        })
                        .await;
                    let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                        match result {
                            Ok(list) if list.is_empty() => {}
                            Ok(list) => {
                                this.tree.expanded_children_nodes.insert(person_id.clone());
                                this.tree.collapsed_children_nodes.remove(&person_id);
                                this.tree.children_cache.insert(person_id.clone(), list);
                                this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                if let Some(layout) = &this.tree.layout {
                                    if let Some(node) =
                                        layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                    {
                                        let target_pan_x = -node.center.x * this.tree.zoom;
                                        let target_pan_y = -(node.center.y
                                            + crate::gui::V_SPACING / 2.0)
                                            * this.tree.zoom;
                                        this.animate_pan_to(target_pan_x, target_pan_y, cx);
                                    }
                                }
                            }
                            Err(err) => {
                                this.set_error(format!("Error loading children: {err:#}"));
                            }
                        }
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }
}
