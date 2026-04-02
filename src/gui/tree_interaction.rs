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
        self.load_tree_for_root_async(person_id, true, cx);
        cx.notify();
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

        let mut target = new_layout.unwrap();
        // Reflow target layout to avoid card overlaps based on current zoom/tree size.
        crate::gui::views::tree::reflow_graph_layout(&mut target, self.tree.zoom, self.tree.tree_w);

        let start = self.tree.layout.clone().unwrap_or_else(|| target.clone());
        self.tree.layout_prev = Some(start.clone());
        self.tree.layout_target = Some(target.clone());
        self.tree.layout_anim_t = 0.0;
        self.tree.layout_animating = true;
        // Set immediate layout to start so render has something stable while animating.
        self.tree.layout = Some(start.clone());
        cx.notify();

        let duration_ms: u64 = 220;
        let start_instant = std::time::Instant::now();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    loop {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(16))
                            .await;
                        let elapsed = start_instant.elapsed().as_millis() as u64;
                        let t_raw = (elapsed as f32) / (duration_ms as f32);
                        let t = t_raw.clamp(0.0, 1.0);
                        let ease = 1.0 - (1.0 - t).powf(3.0);
                        let keep_going = this
                            .update(&mut cx, |this, cx| {
                                if !this.tree.layout_animating {
                                    return false;
                                }
                                if let (Some(start), Some(target)) = (
                                    this.tree.layout_prev.as_ref(),
                                    this.tree.layout_target.as_ref(),
                                ) {
                                    this.tree.layout =
                                        Some(this.interpolate_layout(start, target, ease));
                                } else {
                                    this.tree.layout = this.tree.layout_target.clone();
                                }
                                if t >= 1.0 {
                                    this.tree.layout_animating = false;
                                    this.tree.layout_prev = None;
                                    this.tree.layout_target = None;
                                    cx.notify();
                                    return false;
                                }
                                cx.notify();
                                true
                            })
                            .unwrap_or(false);
                        if !keep_going {
                            break;
                        }
                    }
                }
            },
        )
        .detach();
    }

    fn interpolate_layout(
        &self,
        start: &crate::gui::views::tree::GraphLayout,
        end: &crate::gui::views::tree::GraphLayout,
        t: f32,
    ) -> crate::gui::views::tree::GraphLayout {
        let mut start_pos: std::collections::HashMap<String, crate::gui::views::tree::NodePoint> =
            std::collections::HashMap::new();
        for n in &start.nodes {
            start_pos.insert(n.person_id.clone(), n.center);
        }
        let mut nodes = Vec::new();
        for end_node in &end.nodes {
            let pid = &end_node.person_id;
            let s_center = start_pos.get(pid).copied().unwrap_or(end_node.center);
            let x = s_center.x + (end_node.center.x - s_center.x) * t;
            let y = s_center.y + (end_node.center.y - s_center.y) * t;
            let mut node = end_node.clone();
            node.center = crate::gui::views::tree::NodePoint::new(x, y);
            nodes.push(node);
        }
        crate::gui::views::tree::GraphLayout {
            nodes,
            edges: end.edges.clone(),
            family_brackets: end.family_brackets.clone(),
        }
    }
}
