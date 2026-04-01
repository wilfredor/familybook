use super::*;

impl GpuiRoot {
    pub(crate) fn half_w(&self) -> f32 {
        if self.tree.tree_w > 0.0 {
            self.tree.tree_w * 0.5
        } else {
            600.0
        }
    }

    pub(crate) fn half_h(&self) -> f32 {
        if self.tree.tree_h > 0.0 {
            self.tree.tree_h * 0.5
        } else {
            400.0
        }
    }

    pub(crate) fn world_to_scene(&self, world: NodePoint) -> NodePoint {
        NodePoint::new(
            self.half_w() + self.tree.pan_x + world.x * self.tree.zoom,
            self.half_h() + self.tree.pan_y + world.y * self.tree.zoom,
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
        let old_zoom = self.tree.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() <= f32::EPSILON {
            return;
        }

        let focus = scene_focus.unwrap_or_else(|| self.viewport_center_scene_point());
        let hw = self.half_w();
        let hh = self.half_h();
        let world_x = (focus.x - hw - self.tree.pan_x) / old_zoom;
        let world_y = (focus.y - hh - self.tree.pan_y) / old_zoom;

        self.tree.zoom = new_zoom;
        self.tree.pan_x = focus.x - hw - world_x * new_zoom;
        self.tree.pan_y = focus.y - hh - world_y * new_zoom;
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
        self.tree.zoom = 1.0;
        self.tree.pan_animating = false;
        self.tree.pan_x = 0.0;
        self.tree.pan_y = 0.0;
        cx.notify();
    }

    pub(crate) fn animate_pan_to(&mut self, tx: f32, ty: f32, cx: &mut Context<Self>) {
        self.tree.pan_target_x = tx;
        self.tree.pan_target_y = ty;
        if self.tree.pan_animating {
            // Already running — the loop will pick up the new target automatically.
            return;
        }
        self.tree.pan_animating = true;
        let _ = cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;

                    let keep_going = this
                        .update(&mut cx, |this, cx| {
                            if !this.tree.pan_animating {
                                return false;
                            }
                            let dx = this.tree.pan_target_x - this.tree.pan_x;
                            let dy = this.tree.pan_target_y - this.tree.pan_y;
                            if dx.abs() < 0.8 && dy.abs() < 0.8 {
                                this.tree.pan_x = this.tree.pan_target_x;
                                this.tree.pan_y = this.tree.pan_target_y;
                                this.tree.pan_animating = false;
                                cx.notify();
                                return false;
                            }
                            this.tree.pan_x += dx * 0.18;
                            this.tree.pan_y += dy * 0.18;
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

        self.tree.pan_animating = false; // user takes control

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
            self.tree.pan_x -= dx;
            self.tree.pan_y -= dy;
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
                self.tree.pan_x -= dx;
                self.tree.pan_y -= dy;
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

        self.tree.pan_animating = false; // user takes control
        // Close any open context menus on a bare tree click.
        if self.tree.spouse_menu_open {
            self.tree.spouse_menu_open = false;
            cx.notify();
        }
        self.tree.dragging = true;
        self.tree.drag_moved = false;
        self.tree.drag_button = Some(event.button);
        self.tree.drag_start_cursor = Some(event.position);
        self.tree.drag_start_pan_x = self.tree.pan_x;
        self.tree.drag_start_pan_y = self.tree.pan_y;
        window.prevent_default();
        cx.notify();
    }

    pub(crate) fn on_tree_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tree.dragging {
            return;
        }
        if event.pressed_button != self.tree.drag_button {
            return;
        }

        let Some(start) = self.tree.drag_start_cursor else {
            return;
        };

        let dx = f32::from(event.position.x - start.x);
        let dy = f32::from(event.position.y - start.y);
        self.tree.pan_x = self.tree.drag_start_pan_x + dx;
        self.tree.pan_y = self.tree.drag_start_pan_y + dy;
        if dx.abs() + dy.abs() > 6.0 {
            self.tree.drag_moved = true;
        }
        cx.notify();
    }

    pub(crate) fn on_tree_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.dragging && (self.tree.drag_button.is_none() || self.tree.drag_button == Some(event.button)) {
            self.tree.dragging = false;
            self.tree.drag_button = None;
            self.tree.drag_start_cursor = None;
            self.tree.drag_moved = false;
            cx.notify();
        }
    }

    pub(crate) fn select_root_from_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.explorer.selected_person_id = Some(person_id.clone());
        self.tree.last_auto_enriched_root = None; // allow re-enrich for new root
        self.load_tree_for_root_async(person_id, true, cx);
        cx.notify();
    }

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

}
