// Hit-testing, hover logic, click handlers, and drag state go here.

use crate::gui::{CARD_BOT_OFFSET, CARD_TOP_OFFSET, CARD_W, GpuiRoot};
use crate::gui::views::tree_types::{GraphLayout, NodePoint};

impl GpuiRoot {
    /// Convert a scene-space point (local to the canvas widget) back to
    /// world coordinates using the current pan/zoom state.
    #[allow(dead_code)]
    pub(crate) fn scene_to_world(&self, scene: NodePoint) -> NodePoint {
        let zoom = self.tree.zoom.max(0.01);
        NodePoint::new(
            (scene.x - self.half_w() - self.tree.pan_x) / zoom,
            (scene.y - self.half_h() - self.tree.pan_y) / zoom,
        )
    }

    /// Return the `person_id` of the tree node whose card bounding-box
    /// contains `scene_pt` (scene coordinates), or `None` if the point
    /// does not fall inside any card.
    ///
    /// Card geometry (world-space, centred at `node.center`):
    ///   - width:  CARD_W
    ///   - top:    center.y - CARD_TOP_OFFSET
    ///   - bottom: center.y + CARD_BOT_OFFSET
    #[allow(dead_code)]
    pub(crate) fn hit_test_node<'a>(
        &self,
        layout: &'a GraphLayout,
        scene_pt: NodePoint,
    ) -> Option<&'a str> {
        let world = self.scene_to_world(scene_pt);
        let zoom = self.tree.zoom.max(0.01);
        let half_w = CARD_W * 0.5;
        let top_off = CARD_TOP_OFFSET;
        let bot_off = CARD_BOT_OFFSET;

        // Small hit-expansion (2 px in world units) so edges of cards are
        // easy to click even at low zoom levels.
        let expand = 2.0 / zoom;

        layout.nodes.iter().find_map(|node| {
            let cx = node.center.x;
            let cy = node.center.y;
            if world.x >= cx - half_w - expand
                && world.x <= cx + half_w + expand
                && world.y >= cy - top_off - expand
                && world.y <= cy + bot_off + expand
            {
                Some(node.person_id.as_str())
            } else {
                None
            }
        })
    }
}
