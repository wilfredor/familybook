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

        // Reflow current layout immediately to avoid card overlap when zoom changes.
        if let Some(layout) = &self.tree.layout {
            let mut l = layout.clone();
            crate::gui::views::tree::reflow_graph_layout(&mut l, self.tree.zoom, self.tree.tree_w);
            self.tree.layout = Some(l);
        }
    }
}
