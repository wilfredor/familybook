use super::*;

impl GpuiRoot {
    pub(crate) fn enqueue_and_auto_sync_layout_stubs(&mut self, root: &str, cx: &mut Context<Self>) {
        if !self.fs.fs_connected || self.sync.running {
            return;
        }
        if self.tree.last_auto_enriched_root.as_deref() == Some(root) {
            return; // already triggered for this root
        }

        let Some(layout) = &self.tree.layout else { return };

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
        let _ = cx.spawn(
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
        );
    }

    pub(crate) fn toggle_siblings_for_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.tree.expanded_siblings.contains(&person_id) {
            self.tree.expanded_siblings.remove(&person_id);
            self.tree.siblings_cache.remove(&person_id);
            self.tree.layout = layout_from_sources(
                self.tree.pedigree.as_ref(),
                self.tree.family_tree.as_ref(),
                &self.tree.siblings_cache,
                &self.tree.ancestors_cache,
                &self.tree.children_cache,
                self.tree.active_spouse_id.as_deref(),
            );
            cx.notify();
        } else {
            let db_path = self.db_path.clone();
            let pid = person_id.clone();
            let _ = cx.spawn(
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
                                Ok(list) if list.is_empty() => {
                                    this.set_info("No siblings found in the database");
                                }
                                Ok(list) => {
                                    let n = list.len();
                                    this.tree.expanded_siblings.insert(person_id.clone());
                                    this.tree.siblings_cache.insert(person_id.clone(), list);
                                    this.tree.layout = layout_from_sources(
                                        this.tree.pedigree.as_ref(),
                                        this.tree.family_tree.as_ref(),
                                        &this.tree.siblings_cache,
                                        &this.tree.ancestors_cache,
                                        &this.tree.children_cache,
                                        this.tree.active_spouse_id.as_deref(),
                                    );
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
                                    let t = i18n::t(this.lang);
                                    this.set_info(format!("{n} {}", t.siblings_shown));
                                }
                                Err(err) => {
                                    this.set_error(format!("Error loading siblings: {err:#}"));
                                }
                            }
                            cx.notify();
                        });
                    }
                },
            );
        }
    }

    pub(crate) fn expand_parents_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        cx.notify();
        if self.tree.collapsed_ancestors_nodes.contains(&person_id) {
            // Toggle back on — show currently visible parent branch again.
            self.tree.collapsed_ancestors_nodes.remove(&person_id);
            cx.notify();
            return;
        }
        if self.tree.expanded_ancestors.contains(&person_id) {
            // Toggle off — collapse ancestors of this node.
            self.tree.expanded_ancestors.remove(&person_id);
            self.tree.ancestors_cache.remove(&person_id);
            self.tree.layout = layout_from_sources(
                self.tree.pedigree.as_ref(),
                self.tree.family_tree.as_ref(),
                &self.tree.siblings_cache,
                &self.tree.ancestors_cache,
                &self.tree.children_cache,
                self.tree.active_spouse_id.as_deref(),
            );
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_parent(&person_id) {
            // Parents are visible above this node and are not the current root;
            // collapse that visible ancestor branch.
            self.tree.collapsed_ancestors_nodes.insert(person_id);
            cx.notify();
            return;
        }
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        let _ = cx.spawn(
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
                            Ok(list) if list.is_empty() => {
                                this.set_info("No parents found in the database");
                            }
                            Ok(list) => {
                                let n = list.len();
                                this.tree.expanded_ancestors.insert(person_id.clone());
                                this.tree.collapsed_ancestors_nodes.remove(&person_id);
                                this.tree.ancestors_cache.insert(person_id.clone(), list);
                                this.tree.layout = layout_from_sources(
                                    this.tree.pedigree.as_ref(),
                                    this.tree.family_tree.as_ref(),
                                    &this.tree.siblings_cache,
                                    &this.tree.ancestors_cache,
                                    &this.tree.children_cache,
                                    this.tree.active_spouse_id.as_deref(),
                                );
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
                                let t = i18n::t(this.lang);
                                this.set_info(format!("{n} {}", t.parents_shown));
                            }
                            Err(err) => {
                                this.set_error(format!("Error loading parents: {err:#}"));
                            }
                        }
                        cx.notify();
                    });
                }
            },
        );
    }

    /// Collapse all ancestors connected from the given node (toggleable).
    pub(crate) fn collapse_ancestors_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.tree.collapsed_ancestors_nodes.contains(&person_id) {
            self.tree.collapsed_ancestors_nodes.remove(&person_id);
            cx.notify();
            return;
        }
        // Clear expanded ancestors cache for anchor so layout recomputes without extra nodes.
        self.tree.expanded_ancestors.remove(&person_id);
        self.tree.ancestors_cache.remove(&person_id);
        self.tree.collapsed_ancestors_nodes.insert(person_id);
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
            self.tree.layout = layout_from_sources(
                self.tree.pedigree.as_ref(),
                self.tree.family_tree.as_ref(),
                &self.tree.siblings_cache,
                &self.tree.ancestors_cache,
                &self.tree.children_cache,
                self.tree.active_spouse_id.as_deref(),
            );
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
        let _ = cx.spawn(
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
                            Ok(list) if list.is_empty() => {
                                this.set_info("No children found in the database");
                            }
                            Ok(list) => {
                                let n = list.len();
                                this.tree.expanded_children_nodes.insert(person_id.clone());
                                this.tree.collapsed_children_nodes.remove(&person_id);
                                this.tree.children_cache.insert(person_id.clone(), list);
                                this.tree.layout = layout_from_sources(
                                    this.tree.pedigree.as_ref(),
                                    this.tree.family_tree.as_ref(),
                                    &this.tree.siblings_cache,
                                    &this.tree.ancestors_cache,
                                    &this.tree.children_cache,
                                    this.tree.active_spouse_id.as_deref(),
                                );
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
                                let t = i18n::t(this.lang);
                                this.set_info(format!("{n} {}", t.children_shown));
                            }
                            Err(err) => {
                                this.set_error(format!("Error loading children: {err:#}"));
                            }
                        }
                        cx.notify();
                    });
                }
            },
        );
    }

    /// Collapse all descendants connected from the given node (toggleable).
    pub(crate) fn collapse_children_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.tree.collapsed_children_nodes.contains(&person_id) {
            self.tree.collapsed_children_nodes.remove(&person_id);
            // Informational feedback so it's obvious the toggle succeeded
            self.set_info(format!("Mostrando descendientes de {person_id}"));
            cx.notify();
            return;
        }
        // Ensure we also clear expanded children cache for the anchor so the layout
        // recomputes without the extra nodes if present.
        self.tree.expanded_children_nodes.remove(&person_id);
        self.tree.children_cache.remove(&person_id);
        self.tree.collapsed_children_nodes.insert(person_id.clone());
        // Debug/info message to surface the collapse action in the UI
        self.set_info(format!("Colapsando descendientes desde {person_id}"));
        cx.notify();
    }
}
