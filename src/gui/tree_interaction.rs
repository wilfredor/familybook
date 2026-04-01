use super::*;

impl GpuiRoot {
    pub(crate) fn half_w(&self) -> f32 {
        if self.tree_w > 0.0 {
            self.tree_w * 0.5
        } else {
            600.0
        }
    }

    pub(crate) fn half_h(&self) -> f32 {
        if self.tree_h > 0.0 {
            self.tree_h * 0.5
        } else {
            400.0
        }
    }

    pub(crate) fn world_to_scene(&self, world: NodePoint) -> NodePoint {
        NodePoint::new(
            self.half_w() + self.pan_x + world.x * self.zoom,
            self.half_h() + self.pan_y + world.y * self.zoom,
        )
    }

    pub(crate) fn scene_point_from_window_position(
        &self,
        window_pos: gpui::Point<Pixels>,
    ) -> Option<NodePoint> {
        let bounds = self.scroll_handle.bounds();
        if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
            return None;
        }
        if !bounds.contains(&window_pos) {
            return None;
        }
        let local = window_pos - bounds.origin;
        Some(NodePoint::new(f32::from(local.x), f32::from(local.y)))
    }

    pub(crate) fn viewport_center_scene_point(&self) -> NodePoint {
        NodePoint::new(self.half_w(), self.half_h())
    }

    pub(crate) fn apply_zoom(&mut self, factor: f32, scene_focus: Option<NodePoint>) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() <= f32::EPSILON {
            return;
        }

        let focus = scene_focus.unwrap_or_else(|| self.viewport_center_scene_point());
        let hw = self.half_w();
        let hh = self.half_h();
        let world_x = (focus.x - hw - self.pan_x) / old_zoom;
        let world_y = (focus.y - hh - self.pan_y) / old_zoom;

        self.zoom = new_zoom;
        self.pan_x = focus.x - hw - world_x * new_zoom;
        self.pan_y = focus.y - hh - world_y * new_zoom;
    }

    pub(crate) fn on_zoom_in(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_zoom(1.12, None);
        cx.notify();
    }

    pub(crate) fn on_zoom_out(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_zoom(0.89, None);
        cx.notify();
    }

    pub(crate) fn on_zoom_reset(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.zoom = 1.0;
        self.pan_animating = false;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        cx.notify();
    }

    pub(crate) fn animate_pan_to(&mut self, tx: f32, ty: f32, cx: &mut Context<Self>) {
        self.pan_target_x = tx;
        self.pan_target_y = ty;
        if self.pan_animating {
            // Already running — the loop will pick up the new target automatically.
            return;
        }
        self.pan_animating = true;
        let _ = cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;

                    let keep_going = this
                        .update(&mut cx, |this, cx| {
                            if !this.pan_animating {
                                return false;
                            }
                            let dx = this.pan_target_x - this.pan_x;
                            let dy = this.pan_target_y - this.pan_y;
                            if dx.abs() < 0.8 && dy.abs() < 0.8 {
                                this.pan_x = this.pan_target_x;
                                this.pan_y = this.pan_target_y;
                                this.pan_animating = false;
                                cx.notify();
                                return false;
                            }
                            this.pan_x += dx * 0.18;
                            this.pan_y += dy * 0.18;
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);

                    if !keep_going {
                        break;
                    }
                }
            }
        });
    }

    pub(crate) fn on_tree_scroll(
        &mut self,
        ev: &ScrollWheelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = ev.delta.pixel_delta(px(24.0));
        let dx = f32::from(delta.x);
        let dy = f32::from(delta.y);

        if dx.abs() <= f32::EPSILON && dy.abs() <= f32::EPSILON {
            return;
        }

        self.pan_animating = false; // user takes control

        // Ctrl/Cmd+scroll always zooms (standard macOS pattern for map apps).
        let force_zoom = ev.modifiers.control || ev.modifiers.platform;
        // Trackpad sends ScrollDelta::Pixels; regular mouse/wheel sends ScrollDelta::Lines.
        let is_precise = matches!(ev.delta, ScrollDelta::Pixels(_));

        if force_zoom {
            // Ctrl/Cmd + scroll → zoom centred on cursor
            let Some(scene_focus) = self.scene_point_from_window_position(ev.position) else {
                return;
            };
            let factor = (1.0 - dy * 0.012).clamp(0.80, 1.25);
            self.apply_zoom(factor, Some(scene_focus));
        } else if is_precise {
            // Trackpad two-finger scroll → pan in both axes (natural direction)
            self.pan_x -= dx;
            self.pan_y -= dy;
        } else {
            // Regular mouse wheel → vertical scroll zooms, horizontal pans
            let dominantly_vertical = dy.abs() > dx.abs() * 2.5;
            if dominantly_vertical {
                let Some(scene_focus) = self.scene_point_from_window_position(ev.position) else {
                    return;
                };
                let factor = (1.0 - dy * 0.012).clamp(0.80, 1.25);
                self.apply_zoom(factor, Some(scene_focus));
            } else {
                self.pan_x -= dx;
                self.pan_y -= dy;
            }
        }

        window.prevent_default();
        cx.notify();
    }

    pub(crate) fn on_tree_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let allow_left_drag = event.button == MouseButton::Left;
        let allow_aux_drag = matches!(event.button, MouseButton::Middle | MouseButton::Right);
        if !allow_left_drag && !allow_aux_drag {
            return;
        }

        self.pan_animating = false; // user takes control
        // Close any open context menus on a bare tree click.
        if self.spouse_menu_open {
            self.spouse_menu_open = false;
            cx.notify();
        }
        self.dragging = true;
        self.drag_moved = false;
        self.drag_button = Some(event.button);
        self.drag_start_cursor = Some(event.position);
        self.drag_start_pan_x = self.pan_x;
        self.drag_start_pan_y = self.pan_y;
        window.prevent_default();
        cx.notify();
    }

    pub(crate) fn on_tree_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.dragging {
            return;
        }
        if event.pressed_button != self.drag_button {
            return;
        }

        let Some(start) = self.drag_start_cursor else {
            return;
        };

        let dx = f32::from(event.position.x - start.x);
        let dy = f32::from(event.position.y - start.y);
        self.pan_x = self.drag_start_pan_x + dx;
        self.pan_y = self.drag_start_pan_y + dy;
        if dx.abs() + dy.abs() > 6.0 {
            self.drag_moved = true;
        }
        cx.notify();
    }

    pub(crate) fn on_tree_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dragging && (self.drag_button.is_none() || self.drag_button == Some(event.button)) {
            self.dragging = false;
            self.drag_button = None;
            self.drag_start_cursor = None;
            self.drag_moved = false;
            cx.notify();
        }
    }

    pub(crate) fn select_root_from_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.selected_person_id = Some(person_id.clone());
        self.last_auto_enriched_root = None; // allow re-enrich for new root
        self.load_tree_for_root_async(person_id, true, cx);
        cx.notify();
    }

    #[allow(dead_code)]
    pub(crate) fn expand_ancestors_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.selected_person_id = Some(person_id.clone());
        self.root_person_id = person_id.clone();
        self.last_auto_enriched_root = None; // allow re-enrich with deeper pedigree
        // Increase pedigree depth to show more ancestors (up to max 8)
        let new_depth = (self.pedigree_depth + 2).min(8);
        self.pedigree_depth = new_depth;
        self.load_tree_for_root_async(person_id, true, cx);
    }

    pub(crate) fn enqueue_and_auto_sync_layout_stubs(&mut self, root: &str, cx: &mut Context<Self>) {
        if !self.fs_connected || self.sync_running {
            return;
        }
        if self.last_auto_enriched_root.as_deref() == Some(root) {
            return; // already triggered for this root
        }

        let Some(layout) = &self.layout else { return };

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

        self.last_auto_enriched_root = Some(root.to_string());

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
        if self.expanded_siblings.contains(&person_id) {
            self.expanded_siblings.remove(&person_id);
            self.siblings_cache.remove(&person_id);
            self.layout = layout_from_sources(
                self.pedigree.as_ref(),
                self.family_tree.as_ref(),
                &self.siblings_cache,
                &self.ancestors_cache,
                &self.children_cache,
                self.active_spouse_id.as_deref(),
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
                                    this.expanded_siblings.insert(person_id.clone());
                                    this.siblings_cache.insert(person_id.clone(), list);
                                    this.layout = layout_from_sources(
                                        this.pedigree.as_ref(),
                                        this.family_tree.as_ref(),
                                        &this.siblings_cache,
                                        &this.ancestors_cache,
                                        &this.children_cache,
                                        this.active_spouse_id.as_deref(),
                                    );
                                    // Pan to center the node + siblings cluster
                                    if let Some(layout) = &this.layout {
                                        if let Some(node) =
                                            layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                        {
                                            // Siblings span to the left: node_x down to node_x - n*H_SPACING
                                            let cluster_center_x =
                                                node.center.x - (n as f32 * H_SPACING) / 2.0;
                                            let target_pan_x = -cluster_center_x * this.zoom;
                                            let target_pan_y = -node.center.y * this.zoom;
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
        if self.collapsed_ancestors_nodes.contains(&person_id) {
            // Toggle back on — show currently visible parent branch again.
            self.collapsed_ancestors_nodes.remove(&person_id);
            cx.notify();
            return;
        }
        if self.expanded_ancestors.contains(&person_id) {
            // Toggle off — collapse ancestors of this node.
            self.expanded_ancestors.remove(&person_id);
            self.ancestors_cache.remove(&person_id);
            self.layout = layout_from_sources(
                self.pedigree.as_ref(),
                self.family_tree.as_ref(),
                &self.siblings_cache,
                &self.ancestors_cache,
                &self.children_cache,
                self.active_spouse_id.as_deref(),
            );
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_parent(&person_id) {
            // Parents are visible above this node and are not the current root;
            // collapse that visible ancestor branch.
            self.collapsed_ancestors_nodes.insert(person_id);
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
                                this.expanded_ancestors.insert(person_id.clone());
                                this.collapsed_ancestors_nodes.remove(&person_id);
                                this.ancestors_cache.insert(person_id.clone(), list);
                                this.layout = layout_from_sources(
                                    this.pedigree.as_ref(),
                                    this.family_tree.as_ref(),
                                    &this.siblings_cache,
                                    &this.ancestors_cache,
                                    &this.children_cache,
                                    this.active_spouse_id.as_deref(),
                                );
                                if let Some(layout) = &this.layout {
                                    if let Some(node) =
                                        layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                    {
                                        let target_pan_x = -node.center.x * this.zoom;
                                        let target_pan_y = -(node.center.y
                                            - crate::gui::V_SPACING / 2.0)
                                            * this.zoom;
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

    pub(crate) fn expand_children_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        cx.notify();
        if self.collapsed_children_nodes.contains(&person_id) {
            // Toggle back on — show currently visible children branch again.
            self.collapsed_children_nodes.remove(&person_id);
            cx.notify();
            return;
        }
        if self.expanded_children_nodes.contains(&person_id) {
            // Toggle off — collapse children of this node.
            self.expanded_children_nodes.remove(&person_id);
            self.children_cache.remove(&person_id);
            self.layout = layout_from_sources(
                self.pedigree.as_ref(),
                self.family_tree.as_ref(),
                &self.siblings_cache,
                &self.ancestors_cache,
                &self.children_cache,
                self.active_spouse_id.as_deref(),
            );
            cx.notify();
            return;
        }
        if self.node_has_visible_non_root_child(&person_id) {
            // Visible children below this node exist and are not the current root;
            // collapse that descendant branch.
            self.collapsed_children_nodes.insert(person_id);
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
                                this.expanded_children_nodes.insert(person_id.clone());
                                this.collapsed_children_nodes.remove(&person_id);
                                this.children_cache.insert(person_id.clone(), list);
                                this.layout = layout_from_sources(
                                    this.pedigree.as_ref(),
                                    this.family_tree.as_ref(),
                                    &this.siblings_cache,
                                    &this.ancestors_cache,
                                    &this.children_cache,
                                    this.active_spouse_id.as_deref(),
                                );
                                if let Some(layout) = &this.layout {
                                    if let Some(node) =
                                        layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                    {
                                        let target_pan_x = -node.center.x * this.zoom;
                                        let target_pan_y = -(node.center.y
                                            + crate::gui::V_SPACING / 2.0)
                                            * this.zoom;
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

}
