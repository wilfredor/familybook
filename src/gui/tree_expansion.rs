use super::*;

fn spouse_branch_path_selection(
    layout: &crate::gui::views::tree::GraphLayout,
    root_person_id: &str,
    spouses_cache: &std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    root_spouse_ids: &std::collections::HashSet<String>,
    target_person_id: &str,
) -> Option<(Vec<(String, familybook::db::tree::PersonSummary)>, String)> {
    if layout.nodes.is_empty() {
        return None;
    }

    let root_idx = layout
        .nodes
        .iter()
        .position(|node| node.person_id == root_person_id)
        .or_else(|| {
            layout
                .nodes
                .iter()
                .position(|node| matches!(node.role, crate::gui::views::tree::NodeRole::Root))
        })?;
    let target_idx = layout
        .nodes
        .iter()
        .position(|node| node.person_id == target_person_id)?;

    let mut adjacency = vec![Vec::<usize>::new(); layout.nodes.len()];
    for edge in &layout.edges {
        if edge.from < adjacency.len() && edge.to < adjacency.len() {
            adjacency[edge.from].push(edge.to);
            adjacency[edge.to].push(edge.from);
        }
    }
    for (left_parent, right_parent, children) in &layout.family_brackets {
        if *left_parent < adjacency.len() && *right_parent < adjacency.len() {
            adjacency[*left_parent].push(*right_parent);
            adjacency[*right_parent].push(*left_parent);
        }
        for &child_idx in children {
            if child_idx >= adjacency.len() {
                continue;
            }
            if *left_parent < adjacency.len() {
                adjacency[*left_parent].push(child_idx);
                adjacency[child_idx].push(*left_parent);
            }
            if *right_parent < adjacency.len() {
                adjacency[*right_parent].push(child_idx);
                adjacency[child_idx].push(*right_parent);
            }
        }
    }

    let mut parents = vec![usize::MAX; layout.nodes.len()];
    let mut queue = std::collections::VecDeque::new();
    parents[root_idx] = root_idx;
    queue.push_back(root_idx);
    while let Some(node_idx) = queue.pop_front() {
        if node_idx == target_idx {
            break;
        }
        for &next_idx in &adjacency[node_idx] {
            if next_idx >= parents.len() || parents[next_idx] != usize::MAX {
                continue;
            }
            parents[next_idx] = node_idx;
            queue.push_back(next_idx);
        }
    }

    if parents[target_idx] == usize::MAX {
        return None;
    }

    let mut path_indices = vec![target_idx];
    let mut current_idx = target_idx;
    while current_idx != root_idx {
        current_idx = parents[current_idx];
        if current_idx == usize::MAX {
            return None;
        }
        path_indices.push(current_idx);
    }
    path_indices.reverse();

    let mut selections = Vec::new();
    let mut seen_anchor_ids = std::collections::HashSet::new();
    let mut root_focus_person_id = None;
    for &path_idx in &path_indices {
        let Some(path_node) = layout.nodes.get(path_idx) else {
            continue;
        };
        if root_focus_person_id.is_none() && root_spouse_ids.contains(&path_node.person_id) {
            root_focus_person_id = Some(path_node.person_id.clone());
        }
        for (anchor_id, spouses) in spouses_cache {
            let Some(spouse) = spouses
                .iter()
                .find(|spouse| spouse.person_id == path_node.person_id)
                .cloned()
            else {
                continue;
            };
            if seen_anchor_ids.insert(anchor_id.clone()) {
                selections.push((anchor_id.clone(), spouse));
            }
        }
    }

    Some((
        selections,
        root_focus_person_id.unwrap_or_else(|| target_person_id.to_string()),
    ))
}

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
        let root_spouse_ids: std::collections::HashSet<String> = self
            .tree
            .family_tree
            .as_ref()
            .map(|family_tree| {
                family_level_nodes(family_tree, "spouse")
                    .iter()
                    .map(|spouse| spouse.person_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let (chain, root_focus_person_id) = self
            .visible_layout()
            .and_then(|layout| {
                spouse_branch_path_selection(
                    &layout,
                    &self.explorer.root_person_id,
                    &self.tree.spouses_cache,
                    &root_spouse_ids,
                    person_id,
                )
            })
            .unwrap_or_else(|| {
                let mut current = person_id.to_string();
                let mut visited = std::collections::HashSet::new();
                let mut chain: Vec<(String, familybook::db::tree::PersonSummary)> = Vec::new();

                while visited.insert(current.clone()) {
                    let parent_link =
                        self.tree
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

                (chain, current)
            });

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

        let chain_summary = if chain.is_empty() {
            "[]".to_string()
        } else {
            format!(
                "[{}]",
                chain
                    .iter()
                    .map(|(anchor_id, spouse)| format!("{anchor_id}->{}", spouse.person_id))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        self.debug_tree_action(format!(
            "constrain_spouse_views_to_path person={person_id} changed={changed} root_focus={root_focus_person_id} chain={chain_summary}"
        ));

        (changed, root_focus_person_id)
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
        self.debug_tree_action(format!(
            "prepare_exclusive_spouse_branch person={person_id} changed={changed} root_focus={root_focus_person_id}"
        ));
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
                                if let Err(e) = this.start_sync_worker(FsWorkerMode::Sync, cx) {
                                    log::warn!("failed to start sync worker after auto-enrich: {e:#}");
                                }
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
            self.invalidate_tree_layout();
            self.set_layout_animated(self.compose_tree_graph_layout(), cx);
            self.debug_tree_action(format!(
                "toggle_siblings_for_node collapse person={person_id}"
            ));
            cx.notify();
        } else {
            self.debug_tree_action(format!(
                "toggle_siblings_for_node fetch_start person={person_id}"
            ));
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
                                    this.invalidate_tree_layout();
                                    this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                    this.debug_tree_action(format!(
                                        "toggle_siblings_for_node expanded person={} count={n}",
                                        person_id
                                    ));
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
                                    this.debug_tree_action(format!(
                                        "toggle_siblings_for_node error person={} error={err:#}",
                                        person_id
                                    ));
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
            self.debug_tree_action(format!("expand_parents_from restore person={person_id}"));
            cx.notify();
            return;
        }
        if self.tree.expanded_ancestors.contains(&person_id) {
            self.tree.expanded_ancestors.remove(&person_id);
            self.tree.ancestors_cache.remove(&person_id);
            self.invalidate_tree_layout();
            self.set_layout_animated(self.compose_tree_graph_layout(), cx);
            self.debug_tree_action(format!("expand_parents_from collapse person={person_id}"));
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_parent(&person_id) {
            self.tree
                .collapsed_ancestors_nodes
                .insert(person_id.clone());
            self.debug_tree_action(format!(
                "expand_parents_from collapse_visible_branch person={person_id}"
            ));
            cx.notify();
            return;
        }
        self.debug_tree_action(format!(
            "expand_parents_from fetch_start person={person_id}"
        ));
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
                                let count = list.len();
                                this.tree.expanded_ancestors.insert(person_id.clone());
                                this.tree.collapsed_ancestors_nodes.remove(&person_id);
                                this.tree.ancestors_cache.insert(person_id.clone(), list);
                                this.invalidate_tree_layout();
                                this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                this.debug_tree_action(format!(
                                    "expand_parents_from expanded person={} count={count}",
                                    person_id
                                ));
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
                                this.debug_tree_action(format!(
                                    "expand_parents_from error person={} error={err:#}",
                                    person_id
                                ));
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
            self.debug_tree_action(format!(
                "toggle_spouse_for_node close_menu person={person_id}"
            ));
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
                    self.invalidate_tree_layout();
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                }
                self.debug_tree_action(format!(
                    "toggle_spouse_for_node open_menu_cached person={} options={} layout_changed={layout_changed}",
                    self.tree.node_spouse_menu_open.as_deref().unwrap_or("-"),
                    list.len(),
                ));
            } else if list.len() == 1 {
                if self.tree.expanded_spouses.contains(&person_id) {
                    self.tree.expanded_spouses.remove(&person_id);
                    self.tree.spouses_cache.remove(&person_id);
                    self.tree.node_spouse_menu_open = None;
                    self.invalidate_tree_layout();
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                    self.debug_tree_action(format!(
                        "toggle_spouse_for_node collapse_single_cached person={person_id}"
                    ));
                } else {
                    let expanded_person_id = person_id.clone();
                    self.prepare_exclusive_spouse_branch(&person_id);
                    self.tree.expanded_spouses.insert(person_id.clone());
                    self.tree.spouses_cache.insert(person_id, list);
                    self.invalidate_tree_layout();
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                    self.debug_tree_action(format!(
                        "toggle_spouse_for_node expand_single_cached person={expanded_person_id} options=1"
                    ));
                }
            }
            cx.notify();
            return;
        }
        self.debug_tree_action(format!(
            "toggle_spouse_for_node fetch_start person={person_id}"
        ));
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
                            Ok((spouses, _)) if spouses.is_empty() => {
                                this.debug_tree_action(format!(
                                    "toggle_spouse_for_node fetch_empty person={person_id}"
                                ));
                            }
                            Ok((spouses, children_per_spouse)) => {
                                let spouse_ids = spouses
                                    .iter()
                                    .map(|spouse| spouse.person_id.clone())
                                    .collect::<Vec<_>>()
                                    .join(",");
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
                                    this.invalidate_tree_layout();
                                    this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                    this.debug_tree_action(format!(
                                        "toggle_spouse_for_node fetched_expand_single person={} spouses=[{}]",
                                        person_id, spouse_ids
                                    ));
                                } else {
                                    let layout_changed =
                                        this.prepare_exclusive_spouse_branch(&person_id);
                                    this.tree.node_spouse_menu_open = Some(person_id.clone());
                                    if layout_changed {
                                        this.invalidate_tree_layout();
                                        this.set_layout_animated(
                                            this.compose_tree_graph_layout(),
                                            cx,
                                        );
                                    }
                                    this.debug_tree_action(format!(
                                        "toggle_spouse_for_node fetched_open_menu person={} spouses=[{}] layout_changed={layout_changed}",
                                        person_id, spouse_ids
                                    ));
                                }
                            }
                            Err(err) => {
                                this.debug_tree_action(format!(
                                    "toggle_spouse_for_node error person={} error={err:#}",
                                    person_id
                                ));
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
        let action_person_id = person_id.clone();
        self.prepare_exclusive_spouse_branch(&person_id);
        self.tree.node_spouse_menu_open = None;
        let selected_spouse = spouse_id.as_deref().unwrap_or("ALL").to_string();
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
        self.invalidate_tree_layout();
        self.set_layout_animated(self.compose_tree_graph_layout(), cx);
        self.debug_tree_action(format!(
            "set_node_active_spouse person={action_person_id} spouse={selected_spouse}"
        ));
        cx.notify();
    }

    pub(crate) fn expand_children_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        cx.notify();
        if self.tree.collapsed_children_nodes.contains(&person_id) {
            // Toggle back on — show currently visible children branch again.
            self.tree.collapsed_children_nodes.remove(&person_id);
            self.debug_tree_action(format!("expand_children_from restore person={person_id}"));
            cx.notify();
            return;
        }
        if self.tree.expanded_children_nodes.contains(&person_id) {
            // Toggle off — collapse children of this node.
            self.tree.expanded_children_nodes.remove(&person_id);
            self.tree.children_cache.remove(&person_id);
            self.invalidate_tree_layout();
            self.set_layout_animated(self.compose_tree_graph_layout(), cx);
            self.debug_tree_action(format!("expand_children_from collapse person={person_id}"));
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_child(&person_id) {
            // Visible children below this node exist and are not the current root;
            // collapse that descendant branch.
            self.tree.collapsed_children_nodes.insert(person_id.clone());
            self.debug_tree_action(format!(
                "expand_children_from collapse_visible_branch person={person_id}"
            ));
            cx.notify();
            return;
        }
        self.debug_tree_action(format!(
            "expand_children_from fetch_start person={person_id}"
        ));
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
                                let count = list.len();
                                this.tree.expanded_children_nodes.insert(person_id.clone());
                                this.tree.collapsed_children_nodes.remove(&person_id);
                                this.tree.children_cache.insert(person_id.clone(), list);
                                this.invalidate_tree_layout();
                                this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                this.debug_tree_action(format!(
                                    "expand_children_from expanded person={} count={count}",
                                    person_id
                                ));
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
                                this.debug_tree_action(format!(
                                    "expand_children_from error person={} error={err:#}",
                                    person_id
                                ));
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

#[cfg(test)]
mod tests {
    use super::spouse_branch_path_selection;
    use crate::gui::views::tree::{
        EdgeRole, GraphLayout, NodePoint, NodeRole, VisualEdge, VisualNode,
    };
    use familybook::db::tree::PersonSummary;

    fn test_node(person_id: &str, x: f32, y: f32, role: NodeRole) -> VisualNode {
        VisualNode {
            person_id: person_id.to_string(),
            name: person_id.to_string(),
            center: NodePoint::new(x, y),
            role,
            is_stub: false,
            gender: None,
            has_portrait: false,
            portrait_url: None,
            years_label: None,
            has_parents: false,
            has_children: false,
            has_spouse: false,
        }
    }

    fn test_person(person_id: &str) -> PersonSummary {
        PersonSummary {
            person_id: person_id.to_string(),
            name: Some(person_id.to_string()),
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 0,
            portrait_url: None,
            has_parents: false,
            has_children: false,
            has_spouse: true,
        }
    }

    #[test]
    fn spouse_branch_path_selection_keeps_supporting_spouse_branch_for_visible_ancestor() {
        let layout = GraphLayout {
            nodes: vec![
                test_node("root", 0.0, 0.0, NodeRole::Root),
                test_node("spouse", 230.0, 0.0, NodeRole::Spouse),
                test_node("parent", 230.0, -crate::gui::V_SPACING, NodeRole::Ancestor),
            ],
            edges: vec![
                VisualEdge {
                    from: 0,
                    to: 1,
                    role: EdgeRole::Spouse,
                },
                VisualEdge {
                    from: 1,
                    to: 2,
                    role: EdgeRole::Parent,
                },
            ],
            family_brackets: Vec::new(),
            sibling_groups: Vec::new(),
        };
        let spouses_cache =
            std::collections::HashMap::from([("root".to_string(), vec![test_person("spouse")])]);
        let root_spouse_ids = std::collections::HashSet::from(["spouse".to_string()]);

        let (chain, root_focus_person_id) = spouse_branch_path_selection(
            &layout,
            "root",
            &spouses_cache,
            &root_spouse_ids,
            "parent",
        )
        .expect("path selection");

        assert_eq!(root_focus_person_id, "spouse");
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].0, "root");
        assert_eq!(chain[0].1.person_id, "spouse");
    }
}
