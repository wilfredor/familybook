use gpui::{PathBuilder, Window, canvas, point, prelude::*, px};

use super::tree_helpers::edge_color;
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualNode};
use crate::gui::{CARD_BOT_OFFSET, CARD_TOP_OFFSET, CARD_W, GpuiRoot, V_SPACING};

impl GpuiRoot {
    /// Builds the canvas layer that paints all edge lines and family bracket connectors.
    pub(crate) fn render_tree_canvas_layer(
        &self,
        layout: &Option<GraphLayout>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let zoom_value = self.tree.zoom;
        let zoom_scale = zoom_value.max(0.01);
        let pan_x = self.tree.pan_x;
        let pan_y = self.tree.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let line_width = (1.4 * zoom_scale.sqrt()).clamp(0.8, 3.2);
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
                        skip.insert((ci, *ri));
                        skip.insert((*si, ci));
                        skip.insert((ci, *si));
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

                // Card box dimensions in screen pixels (scaled with zoom).
                let card_half_w = CARD_W * 0.5 * zoom_scale;
                let card_top_offset = CARD_TOP_OFFSET * zoom_scale;
                let node_card_bottom = |_n: &VisualNode| -> f32 { CARD_BOT_OFFSET * zoom_scale };
                let anchor_r = CARD_TOP_OFFSET * zoom_scale;

                let paint_segments = |segs: &[(NodePoint, NodePoint)],
                                      color: gpui::Rgba,
                                      width: f32,
                                      window: &mut Window| {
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

                    let from_center =
                        NodePoint::new(scene_x(from.center.x), scene_y(from.center.y));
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
                    let points = super::tree_helpers::edge_points(
                        edge.role,
                        from_center,
                        to_center,
                        card_top_offset,
                        card_half_w,
                        from_bot,
                        to_bot,
                    );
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

                // Helpers (sample cubic Bézier and paint polyline) used for all brackets
                let sample_cubic = |p0: NodePoint,
                                    p1: NodePoint,
                                    p2: NodePoint,
                                    p3: NodePoint,
                                    steps: usize|
                 -> Vec<NodePoint> {
                    let mut out: Vec<NodePoint> = Vec::with_capacity(steps + 1);
                    for i in 0..=steps {
                        let t = (i as f32) / (steps as f32);
                        let u = 1.0 - t;
                        let x = u * u * u * p0.x
                            + 3.0 * u * u * t * p1.x
                            + 3.0 * u * t * t * p2.x
                            + t * t * t * p3.x;
                        let y = u * u * u * p0.y
                            + 3.0 * u * u * t * p1.y
                            + 3.0 * u * t * t * p2.y
                            + t * t * t * p3.y;
                        out.push(NodePoint::new(x, y));
                    }
                    out
                };
                let paint_polyline =
                    |pts: &Vec<NodePoint>, color: gpui::Rgba, width: f32, window: &mut Window| {
                        if pts.is_empty() {
                            return;
                        }
                        let mut builder = PathBuilder::stroke(px(width));
                        for (idx, p) in pts.iter().enumerate() {
                            let gp = point(px(p.x), px(p.y));
                            if idx == 0 {
                                builder.move_to(gp);
                            } else {
                                builder.line_to(gp);
                            }
                        }
                        if let Ok(path) = builder.build() {
                            window.paint_path(path, color);
                        }
                    };

                // First pass: collect bracket extents (in screen px) so we can resolve horizontal overlaps.
                struct BracketInfo {
                    rx: f32,
                    ry: f32,
                    sx: f32,
                    sy: f32,
                    child_xs: Vec<f32>,
                    root_bottom: f32,
                    spouse_bottom: f32,
                    child_top: f32,
                    base_bracket_y: f32,
                    base_bus_y: f32,
                    mid_x: f32,
                    left_x: f32,
                    right_x: f32,
                }
                let mut bracket_items: Vec<BracketInfo> = Vec::new();
                for (_b_i, (root_idx, spouse_idx, child_indices)) in
                    layout.family_brackets.iter().enumerate()
                {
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

                    let child_nodes: Vec<&VisualNode> = child_indices
                        .iter()
                        .filter_map(|&ci| layout.nodes.get(ci))
                        .collect();
                    if child_nodes.is_empty() {
                        continue;
                    }
                    let child_xs: Vec<f32> =
                        child_nodes.iter().map(|n| scene_x(n.center.x)).collect();
                    let child_cy = child_nodes
                        .iter()
                        .map(|n| scene_y(n.center.y))
                        .next()
                        .unwrap_or(ry + zoom_value * V_SPACING);

                    let root_bottom = ry + node_card_bottom(root_node);
                    let spouse_bottom = sy + node_card_bottom(spouse_node);
                    let child_top = child_cy - anchor_r;
                    // Minimum visible gap for U-bracket/bus (proportional to card offsets).
                    let min_gap_px = CARD_TOP_OFFSET * 0.75; // ~36px
                    let gap = (child_top - root_bottom.max(spouse_bottom)).max(min_gap_px);
                    // Base bracket/bus placement so they clearly sit between parents and children.
                    let base_bracket_y = root_bottom.max(spouse_bottom) + gap * 0.36;
                    let base_bus_y = child_top - gap * 0.24;

                    let mid_x = (rx + sx) / 2.0;
                    // Extend the bus slightly beyond the outer children for visual clarity.
                    let left_x = child_xs.iter().cloned().fold(f32::INFINITY, f32::min) - 12.0;
                    let right_x = child_xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max) + 12.0;

                    bracket_items.push(BracketInfo {
                        rx,
                        ry,
                        sx,
                        sy,
                        child_xs,
                        root_bottom,
                        spouse_bottom,
                        child_top,
                        base_bracket_y,
                        base_bus_y,
                        mid_x,
                        left_x,
                        right_x,
                    });
                }

                // If no brackets, nothing to paint.
                if !bracket_items.is_empty() {
                    // Resolve overlapping horizontal bus spans by assigning each bracket to a vertical "layer".
                    let overlap_buffer_px = 8.0; // required gap between bus spans to avoid visual merging
                    let layer_gap_px = 18.0; // vertical pixels between layers

                    // ---- Compute per-bracket separator boundaries based on midpoints ----
                    // Prevent a bus from extending into its neighbor's domain and visually connecting
                    // unrelated families. We compute midpoints between adjacent bracket mid_x values and clamp
                    // each bracket's left/right bus extents within its mid-domain (with a small margin).
                    let mut order_by_mid: Vec<usize> = (0..bracket_items.len()).collect();
                    order_by_mid.sort_by(|&a, &b| {
                        bracket_items[a]
                            .mid_x
                            .partial_cmp(&bracket_items[b].mid_x)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let mut left_bound: Vec<f32> = vec![f32::NEG_INFINITY; bracket_items.len()];
                    let mut right_bound: Vec<f32> = vec![f32::INFINITY; bracket_items.len()];
                    for (pos, &i) in order_by_mid.iter().enumerate() {
                        let mid = bracket_items[i].mid_x;
                        let prev_mid = if pos == 0 {
                            f32::NEG_INFINITY
                        } else {
                            bracket_items[order_by_mid[pos - 1]].mid_x
                        };
                        let next_mid = if pos + 1 == order_by_mid.len() {
                            f32::INFINITY
                        } else {
                            bracket_items[order_by_mid[pos + 1]].mid_x
                        };
                        left_bound[i] = if prev_mid.is_finite() {
                            (prev_mid + mid) * 0.5
                        } else {
                            f32::NEG_INFINITY
                        };
                        right_bound[i] = if next_mid.is_finite() {
                            (mid + next_mid) * 0.5
                        } else {
                            f32::INFINITY
                        };
                    }
                    // Clamp left/right extents to their mid-domain with a small margin.
                    for i in 0..bracket_items.len() {
                        let margin = overlap_buffer_px;
                        let lb = left_bound[i] + margin;
                        let rb = right_bound[i] - margin;
                        let mut lx = bracket_items[i].left_x.max(lb);
                        let mut rx = bracket_items[i].right_x.min(rb);
                        // ensure a minimum width so small families are still visible
                        let min_half = 8.0;
                        if rx - lx < min_half * 2.0 {
                            let mid = bracket_items[i].mid_x;
                            lx = mid - min_half;
                            rx = mid + min_half;
                        }
                        bracket_items[i].left_x = lx;
                        bracket_items[i].right_x = rx;
                    }

                    // Sort indexes by left_x so we place left-to-right greedily.
                    let mut idxs: Vec<usize> = (0..bracket_items.len()).collect();
                    idxs.sort_by(|&a, &b| {
                        bracket_items[a]
                            .left_x
                            .partial_cmp(&bracket_items[b].left_x)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });

                    let mut layers_last_right: Vec<f32> = Vec::new();
                    let mut assignments: Vec<usize> = vec![0; bracket_items.len()];

                    for &i in &idxs {
                        let item = &bracket_items[i];
                        // Find first layer where this item's left edge doesn't overlap the last right edge.
                        let mut assigned_layer: Option<usize> = None;
                        for (layer_idx, last_r) in layers_last_right.iter_mut().enumerate() {
                            if item.left_x > *last_r + overlap_buffer_px {
                                // place here
                                *last_r = item.right_x;
                                assigned_layer = Some(layer_idx);
                                break;
                            }
                        }
                        let layer_idx = match assigned_layer {
                            Some(l) => l,
                            None => {
                                layers_last_right.push(item.right_x);
                                layers_last_right.len() - 1
                            }
                        };
                        assignments[i] = layer_idx;
                    }

                    // Render brackets in original order using assigned layers.
                    for (i, item) in bracket_items.iter().enumerate() {
                        let layer_idx = assignments[i];
                        // Alternate layers up/down from the baseline for better visual balance.
                        let offset_px = if layer_idx == 0 {
                            0.0
                        } else {
                            let n = ((layer_idx + 1) / 2) as f32;
                            if layer_idx % 2 == 1 {
                                n * layer_gap_px
                            } else {
                                -n * layer_gap_px
                            }
                        };

                        let mut bracket_y = item.base_bracket_y + offset_px;
                        let mut bus_y = item.base_bus_y + offset_px;

                        // Keep bracket_y between parents' bottom and bus_y.
                        // Heavy layering offsets can move bus_y above the parent baseline;
                        // normalize first to avoid invalid clamp ranges.
                        let parent_bottom = item.root_bottom.max(item.spouse_bottom);
                        let min_sep = 6.0;
                        let min_bus_y = parent_bottom + min_sep * 2.0;
                        if bus_y < min_bus_y {
                            bus_y = min_bus_y;
                        }
                        let bracket_min = parent_bottom + min_sep;
                        let bracket_max = bus_y - min_sep;
                        if bracket_min <= bracket_max {
                            bracket_y = bracket_y.clamp(bracket_min, bracket_max);
                        } else {
                            bracket_y = (bracket_min + bracket_max) * 0.5;
                        }

                        // Points for left side (root -> midpoint)
                        let p_root = NodePoint::new(item.rx, item.root_bottom);
                        let p_root_ctrl = NodePoint::new(
                            item.rx,
                            item.root_bottom + (bus_y - parent_bottom) * 0.42,
                        );
                        let p_mid = NodePoint::new(item.mid_x, bracket_y);
                        let p_mid_ctrl_left = NodePoint::new(
                            item.mid_x - (bus_y - parent_bottom) * 0.18,
                            bracket_y - (bus_y - parent_bottom) * 0.12,
                        );
                        let left_curve =
                            sample_cubic(p_root, p_root_ctrl, p_mid_ctrl_left, p_mid, 10);
                        paint_polyline(&left_curve, edge_spouse_color, bracket_w, window);

                        // Points for right side (spouse -> midpoint)
                        let p_spouse = NodePoint::new(item.sx, item.spouse_bottom);
                        let p_spouse_ctrl = NodePoint::new(
                            item.sx,
                            item.spouse_bottom + (bus_y - parent_bottom) * 0.42,
                        );
                        let p_mid_ctrl_right = NodePoint::new(
                            item.mid_x + (bus_y - parent_bottom) * 0.18,
                            bracket_y - (bus_y - parent_bottom) * 0.12,
                        );
                        let right_curve =
                            sample_cubic(p_spouse, p_spouse_ctrl, p_mid_ctrl_right, p_mid, 10);
                        paint_polyline(&right_curve, edge_spouse_color, bracket_w, window);

                        // Curved drop from midpoint to bus
                        let mid_to_bus = sample_cubic(
                            NodePoint::new(item.mid_x, bracket_y),
                            NodePoint::new(item.mid_x, bracket_y + (bus_y - parent_bottom) * 0.12),
                            NodePoint::new(item.mid_x, bus_y - (bus_y - parent_bottom) * 0.08),
                            NodePoint::new(item.mid_x, bus_y),
                            6,
                        );
                        paint_polyline(&mid_to_bus, edge_spouse_child_color, bracket_w, window);

                        // Child connectors.
                        // For single-child families, connect directly from the midpoint to
                        // the child to avoid detached stems.
                        if item.child_xs.len() == 1 {
                            let cx = item.child_xs[0];
                            let single_drop = sample_cubic(
                                NodePoint::new(item.mid_x, bus_y),
                                NodePoint::new(item.mid_x, bus_y + (bus_y - parent_bottom) * 0.12),
                                NodePoint::new(cx, item.child_top - (bus_y - parent_bottom) * 0.12),
                                NodePoint::new(cx, item.child_top),
                                8,
                            );
                            paint_polyline(
                                &single_drop,
                                edge_spouse_child_color,
                                bracket_w,
                                window,
                            );
                        } else {
                            // For multiple children keep each connector inside the bracket domain.
                            for &cx in &item.child_xs {
                                let mut domain_left = item.left_x + 4.0;
                                let mut domain_right = item.right_x - 4.0;
                                if domain_left > domain_right {
                                    let collapsed = (domain_left + domain_right) * 0.5;
                                    domain_left = collapsed;
                                    domain_right = collapsed;
                                }
                                let bus_x = cx.clamp(domain_left, domain_right);
                                if (bus_x - item.mid_x).abs() > 0.5 {
                                    let seg = vec![
                                        NodePoint::new(item.mid_x, bus_y),
                                        NodePoint::new(bus_x, bus_y),
                                    ];
                                    paint_polyline(
                                        &seg,
                                        edge_spouse_child_color,
                                        bracket_w,
                                        window,
                                    );
                                }
                                let drop = sample_cubic(
                                    NodePoint::new(bus_x, bus_y),
                                    NodePoint::new(bus_x, bus_y + (bus_y - parent_bottom) * 0.12),
                                    NodePoint::new(
                                        cx,
                                        item.child_top - (bus_y - parent_bottom) * 0.12,
                                    ),
                                    NodePoint::new(cx, item.child_top),
                                    6,
                                );
                                paint_polyline(&drop, edge_spouse_child_color, bracket_w, window);
                            }
                        }
                    }
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}
