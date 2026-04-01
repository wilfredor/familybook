use gpui::{PathBuilder, Window, canvas, point, prelude::*, px};

use crate::gui::{CARD_BOT_OFFSET, CARD_TOP_OFFSET, CARD_W, GpuiRoot, V_SPACING};
use super::tree_helpers::edge_color;
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualNode};

impl GpuiRoot {
    /// Builds the canvas layer that paints all edge lines and family bracket connectors.
    pub(crate) fn render_tree_canvas_layer(&self, layout: &Option<GraphLayout>) -> gpui::AnyElement {
        let theme = &self.theme;
        let zoom_value = self.tree.zoom;
        let pan_x = self.tree.pan_x;
        let pan_y = self.tree.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let line_width = (1.7 * self.tree.zoom).clamp(1.0, 2.6);
        let edge_muted_color: gpui::Rgba = theme.tokens.colors.text.muted.into();
        let edge_cyan_color: gpui::Rgba = theme.tokens.colors.tech.code_inline.into();
        let edge_spouse_color: gpui::Rgba = theme.tokens.colors.accent.default.into();
        let edge_spouse_child_color: gpui::Rgba = theme.tokens.colors.accent.hover.into();

        let layout_for_canvas = layout.clone();

        // Build the set of edges replaced by the U-bracket from layout.family_brackets.
        let bracket_skip_edges: std::collections::HashSet<(usize, usize)> = layout
            .as_ref()
            .map(|lay| {
                let mut skip = std::collections::HashSet::new();
                for (ri, si, children) in &lay.family_brackets {
                    skip.insert((*ri, *si));
                    skip.insert((*si, *ri));
                    for &ci in children {
                        skip.insert((*ri, ci));
                        skip.insert((*si, ci));
                    }
                }
                skip
            })
            .unwrap_or_default();

        canvas(
            move |_, _, _| {},
            move |bounds, _, window, _| {
                let Some(layout) = layout_for_canvas.as_ref() else {
                    return;
                };
                let origin_x = f32::from(bounds.origin.x);
                let origin_y = f32::from(bounds.origin.y);

                let scene_x = |wx: f32| origin_x + half_w + pan_x + wx * zoom_value;
                let scene_y = |wy: f32| origin_y + half_h + pan_y + wy * zoom_value;

                // Fixed card box dimensions (screen pixels, match DOM card constants).
                let card_half_w = CARD_W / 2.0_f32;         // 70px
                let card_top_offset = CARD_TOP_OFFSET;       // 48px above circle center
                let node_card_bottom = |_n: &VisualNode| -> f32 {
                    CARD_BOT_OFFSET                           // 142px below circle center
                };
                let anchor_r = CARD_TOP_OFFSET;

                let paint_segments =
                    |segs: &[(NodePoint, NodePoint)], color: gpui::Rgba, width: f32, window: &mut Window| {
                        for (a, b) in segs {
                            let mut builder = PathBuilder::stroke(px(width));
                            builder.move_to(point(px(a.x), px(a.y)));
                            builder.line_to(point(px(b.x), px(b.y)));
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, color);
                            }
                        }
                    };

                // ── Regular edges (skipping bracket-replaced ones) ──────────
                for edge in &layout.edges {
                    if bracket_skip_edges.contains(&(edge.from, edge.to)) {
                        continue;
                    }
                    let Some(from) = layout.nodes.get(edge.from) else {
                        continue;
                    };
                    let Some(to) = layout.nodes.get(edge.to) else {
                        continue;
                    };

                    let from_center = NodePoint::new(scene_x(from.center.x), scene_y(from.center.y));
                    let to_center = NodePoint::new(scene_x(to.center.x), scene_y(to.center.y));

                    let mut stroke_color = edge_color(edge.role, edge_muted_color, edge_cyan_color);
                    let mut stroke_width = line_width;
                    if matches!(edge.role, EdgeRole::Spouse) {
                        stroke_color = edge_spouse_color;
                        stroke_width = (line_width * 1.35).clamp(1.2, 3.4);
                    } else if matches!(edge.role, EdgeRole::Child)
                        && (matches!(from.role, NodeRole::Spouse)
                            || matches!(to.role, NodeRole::Spouse))
                    {
                        stroke_color = edge_spouse_child_color;
                        stroke_width = (line_width * 1.18).clamp(1.1, 3.0);
                    }

                    let from_bot = node_card_bottom(from);
                    let to_bot = node_card_bottom(to);
                    let points = super::tree_helpers::edge_points(edge.role, from_center, to_center, card_top_offset, card_half_w, from_bot, to_bot);
                    let mut builder = PathBuilder::stroke(px(stroke_width));
                    for (idx, p) in points.iter().enumerate() {
                        let gp = point(px(p.x), px(p.y));
                        if idx == 0 {
                            builder.move_to(gp);
                        } else {
                            builder.line_to(gp);
                        }
                    }
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, stroke_color);
                    }
                }

                // ── Family bracket connectors ───────────────────────────────
                let bracket_w = (line_width * 1.35).clamp(1.2, 3.4);
                for (root_idx, spouse_idx, child_indices) in &layout.family_brackets {
                    let Some(root_node) = layout.nodes.get(*root_idx) else {
                        continue;
                    };
                    let Some(spouse_node) = layout.nodes.get(*spouse_idx) else {
                        continue;
                    };
                    if child_indices.is_empty() {
                        continue;
                    }

                    let rx = scene_x(root_node.center.x);
                    let ry = scene_y(root_node.center.y);
                    let sx = scene_x(spouse_node.center.x);
                    let sy = scene_y(spouse_node.center.y);

                    let child_xs: Vec<f32> = child_indices
                        .iter()
                        .filter_map(|&ci| layout.nodes.get(ci))
                        .map(|n| scene_x(n.center.x))
                        .collect();
                    let child_cy = child_indices
                        .iter()
                        .filter_map(|&ci| layout.nodes.get(ci))
                        .map(|n| scene_y(n.center.y))
                        .next()
                        .unwrap_or(ry + zoom_value * V_SPACING);

                    let root_bottom = ry + node_card_bottom(root_node);
                    let spouse_bottom = sy + node_card_bottom(spouse_node);
                    let child_top = child_cy - anchor_r;
                    let gap = (child_top - root_bottom.max(spouse_bottom)).max(4.0);
                    let bracket_y = root_bottom.max(spouse_bottom) + gap * 0.28;
                    let bus_y = child_top - gap * 0.12;
                    let mid_x = (rx + sx) / 2.0;
                    let left_x = child_xs.iter().cloned().fold(f32::INFINITY, f32::min);
                    let right_x = child_xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);

                    // U-bracket: root_bottom → down to bracket_y → right to sx → up to spouse_bottom
                    paint_segments(
                        &[
                            (NodePoint::new(rx, root_bottom), NodePoint::new(rx, bracket_y)),
                            (NodePoint::new(rx, bracket_y), NodePoint::new(sx, bracket_y)),
                            (NodePoint::new(sx, bracket_y), NodePoint::new(sx, spouse_bottom)),
                        ],
                        edge_spouse_color,
                        bracket_w,
                        window,
                    );
                    // Vertical drop from bracket midpoint to bus.
                    paint_segments(
                        &[(NodePoint::new(mid_x, bracket_y), NodePoint::new(mid_x, bus_y))],
                        edge_spouse_child_color,
                        bracket_w,
                        window,
                    );
                    // Horizontal children bus.
                    paint_segments(
                        &[(
                            NodePoint::new(left_x, bus_y),
                            NodePoint::new(right_x, bus_y),
                        )],
                        edge_spouse_child_color,
                        bracket_w,
                        window,
                    );
                    // Vertical drops to each child.
                    let child_segs: Vec<(NodePoint, NodePoint)> = child_xs
                        .iter()
                        .map(|&cx| {
                            (
                                NodePoint::new(cx, bus_y),
                                NodePoint::new(cx, child_top),
                            )
                        })
                        .collect();
                    paint_segments(&child_segs, edge_spouse_child_color, bracket_w, window);
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}
