use super::*;

impl GpuiRoot {
    pub(crate) fn on_zoom_in(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_zoom(1.12, None);
        // Zoom should behave like a camera transform over the current layout.
        cx.notify();
    }

    pub(crate) fn on_zoom_out(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_zoom(0.89, None);
        // Zoom should behave like a camera transform over the current layout.
        cx.notify();
    }

    /// Animates the pan so the root node (NodeRole::Root) is centered on screen.
    pub(crate) fn center_on_root(&mut self, cx: &mut Context<Self>) {
        use crate::gui::views::tree_types::NodeRole;
        let Some(layout) = self.visible_layout() else {
            return;
        };
        let Some(root_node) = layout
            .nodes
            .iter()
            .find(|n| matches!(n.role, NodeRole::Root))
        else {
            return;
        };
        let zoom = self.tree.zoom;
        let tx = -root_node.center.x * zoom;
        let ty = -root_node.center.y * zoom;
        self.animate_pan_to(tx, ty, cx);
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
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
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
        })
        .detach();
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
        if self.tree.node_spouse_menu_open.is_some() {
            self.tree.node_spouse_menu_open = None;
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
        if self.tree.dragging
            && (self.tree.drag_button.is_none() || self.tree.drag_button == Some(event.button))
        {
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
        self.debug_tree_action(format!("select_root_from_node person={person_id}"));
        self.load_tree_for_root_async(person_id, true, cx);
        cx.notify();
    }

    /// Selects a person and loads their details without changing the tree root.
    pub(crate) fn select_person_for_view(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.explorer.selected_person_id = Some(person_id.clone());
        self.debug_tree_action(format!("select_person_for_view person={person_id}"));
        self.load_person_detail_for_id(person_id, cx);
        cx.notify();
    }

    /// Arrow-key spatial navigation in the tree: find the closest visible node in the
    /// given cardinal direction and select it, panning the viewport to keep it in view.
    pub(crate) fn navigate_tree_node(&mut self, direction: &str, cx: &mut Context<Self>) {
        let Some(layout) = &self.tree.layout else {
            return;
        };
        let Some(current_id) = &self.explorer.selected_person_id else {
            return;
        };
        let Some(current) = layout.nodes.iter().find(|n| &n.person_id == current_id) else {
            return;
        };
        let cx_cur = current.center.x;
        let cy_cur = current.center.y;

        // Score: project displacement onto the chosen axis; only consider nodes
        // that are strictly in the desired half-plane (primary component positive),
        // then break ties by perpendicular distance.
        let best = layout
            .nodes
            .iter()
            .filter(|n| n.person_id != *current_id)
            .filter_map(|n| {
                let dx = n.center.x - cx_cur;
                let dy = n.center.y - cy_cur;
                let (primary, perp) = match direction {
                    "arrowup" => (-dy, dx.abs()),
                    "arrowdown" => (dy, dx.abs()),
                    "arrowleft" => (-dx, dy.abs()),
                    "arrowright" => (dx, dy.abs()),
                    _ => return None,
                };
                if primary <= 0.0 {
                    return None;
                }
                // Weighted score: favour nodes that are mostly along the primary axis.
                let score = primary - perp * 0.3;
                if score <= 0.0 {
                    return None;
                }
                Some((score, n.person_id.clone(), n.center.x, n.center.y))
            })
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        if let Some((_score, pid, nx, ny)) = best {
            self.explorer.selected_person_id = Some(pid.clone());
            self.load_person_detail_for_id(pid, cx);
            let target_pan_x = -nx * self.tree.zoom;
            let target_pan_y = -ny * self.tree.zoom;
            self.animate_pan_to(target_pan_x, target_pan_y, cx);
        }
    }

    pub(crate) fn set_layout_animated(
        &mut self,
        new_layout: Option<crate::gui::views::tree::GraphLayout>,
        cx: &mut Context<Self>,
    ) {
        // If no layout provided, clear and notify
        if new_layout.is_none() {
            self.tree.layout = None;
            self.tree.layout_prev = None;
            self.tree.layout_target = None;
            self.tree.layout_animating = false;
            cx.notify();
            return;
        }

        let mut target = new_layout.expect("new_layout is Some: None case returned early above");
        // Reflow target layout to avoid card overlaps based on current zoom/tree size.
        crate::gui::views::tree::reflow_graph_layout(&mut target, self.tree.zoom, self.tree.tree_w);
        // Strict invariant mode:
        // 1) cards may never overlap
        // 2) connections may never cross during a transition
        // Interpolating node positions breaks (2) by creating invalid intermediate
        // frames, so tree layout changes snap immediately after reflow.
        self.tree.layout = Some(target);
        self.tree.layout_prev = None;
        self.tree.layout_target = None;
        self.tree.layout_anim_t = 1.0;
        self.tree.layout_animating = false;
        cx.notify();
    }
}
