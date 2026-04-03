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
        let curved_edges = self.tree.curved_edges;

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
                let card_bottom_px = CARD_BOT_OFFSET * zoom_scale;
                let anchor_r = CARD_TOP_OFFSET * zoom_scale;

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

                    let from_bot = card_bottom_px;
                    let to_bot = card_bottom_px;
                    let points = super::tree_helpers::edge_points(
                        edge.role,
                        from_center,
                        to_center,
                        card_top_offset,
                        card_half_w,
                        from_bot,
                        to_bot,
                        curved_edges,
                    );
                    if !curved_edges && points.len() > 2 {
                        // Draw orthogonal segments independently so "Rectas"
                        // doesn't inherit rounded polyline joins.
                        for seg in points.windows(2) {
                            let mut builder = PathBuilder::stroke(px(stroke_width));
                            builder.move_to(point(px(seg[0].x), px(seg[0].y)));
                            builder.line_to(point(px(seg[1].x), px(seg[1].y)));
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, stroke_color);
                            }
                        }
                    } else {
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
                    |pts: &[NodePoint], color: gpui::Rgba, width: f32, window: &mut Window| {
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
                let paint_segments =
                    |pts: &[NodePoint], color: gpui::Rgba, width: f32, window: &mut Window| {
                        if pts.len() < 2 {
                            return;
                        }
                        for seg in pts.windows(2) {
                            let mut builder = PathBuilder::stroke(px(width));
                            builder.move_to(point(px(seg[0].x), px(seg[0].y)));
                            builder.line_to(point(px(seg[1].x), px(seg[1].y)));
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, color);
                            }
                        }
                    };

                // First pass: collect bracket extents (in screen px) so we can resolve horizontal overlaps.
                struct BracketInfo {
                    rx: f32,
                    sx: f32,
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

                    let root_bottom = ry + card_bottom_px;
                    let spouse_bottom = sy + card_bottom_px;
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
                        sx,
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
                        if curved_edges {
                            let left_curve =
                                sample_cubic(p_root, p_root_ctrl, p_mid_ctrl_left, p_mid, 10);
                            paint_polyline(&left_curve, edge_spouse_color, bracket_w, window);
                        } else {
                            let left_poly = vec![
                                NodePoint::new(item.rx, item.root_bottom),
                                NodePoint::new(item.rx, bracket_y),
                                NodePoint::new(item.mid_x, bracket_y),
                            ];
                            paint_segments(&left_poly, edge_spouse_color, bracket_w, window);
                        }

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
                        if curved_edges {
                            let right_curve =
                                sample_cubic(p_spouse, p_spouse_ctrl, p_mid_ctrl_right, p_mid, 10);
                            paint_polyline(&right_curve, edge_spouse_color, bracket_w, window);
                        } else {
                            let right_poly = vec![
                                NodePoint::new(item.sx, item.spouse_bottom),
                                NodePoint::new(item.sx, bracket_y),
                                NodePoint::new(item.mid_x, bracket_y),
                            ];
                            paint_segments(&right_poly, edge_spouse_color, bracket_w, window);
                        }

                        // Curved drop from midpoint to bus
                        if curved_edges {
                            let mid_to_bus = sample_cubic(
                                NodePoint::new(item.mid_x, bracket_y),
                                NodePoint::new(
                                    item.mid_x,
                                    bracket_y + (bus_y - parent_bottom) * 0.12,
                                ),
                                NodePoint::new(item.mid_x, bus_y - (bus_y - parent_bottom) * 0.08),
                                NodePoint::new(item.mid_x, bus_y),
                                6,
                            );
                            paint_polyline(&mid_to_bus, edge_spouse_child_color, bracket_w, window);
                        } else {
                            let mid_to_bus = vec![
                                NodePoint::new(item.mid_x, bracket_y),
                                NodePoint::new(item.mid_x, bus_y),
                            ];
                            paint_segments(&mid_to_bus, edge_spouse_child_color, bracket_w, window);
                        }

                        // Child connectors.
                        // For single-child families, connect directly from the midpoint to
                        // the child to avoid detached stems.
                        if item.child_xs.len() == 1 {
                            let cx = item.child_xs[0];
                            if curved_edges {
                                let vertical_span = (item.child_top - bus_y).abs().max(1.0);
                                let dx = cx - item.mid_x;
                                let bow = if dx.abs() < 12.0 {
                                    0.0
                                } else {
                                    dx.signum() * (dx.abs() * 0.18).clamp(2.0, 6.0)
                                };
                                let single_drop = sample_cubic(
                                    NodePoint::new(item.mid_x, bus_y),
                                    NodePoint::new(item.mid_x + bow, bus_y + vertical_span * 0.38),
                                    NodePoint::new(cx, item.child_top - vertical_span * 0.28),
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
                                let single_drop = vec![
                                    NodePoint::new(item.mid_x, bus_y),
                                    NodePoint::new(cx, bus_y),
                                    NodePoint::new(cx, item.child_top),
                                ];
                                paint_segments(
                                    &single_drop,
                                    edge_spouse_child_color,
                                    bracket_w,
                                    window,
                                );
                            }
                        } else {
                            // For multiple children use a shared horizontal bus and
                            // drop one connector per child. This is visually cleaner
                            // than drawing one branch from midpoint to each child.
                            let child_min_x =
                                item.child_xs.iter().cloned().fold(f32::INFINITY, f32::min);
                            let child_max_x = item
                                .child_xs
                                .iter()
                                .cloned()
                                .fold(f32::NEG_INFINITY, f32::max);
                            // Use child span as canonical bus domain. Mid-domain clamps can
                            // clip outer children and create irregular fan-out lines.
                            let mut domain_left = child_min_x - 10.0;
                            let mut domain_right = child_max_x + 10.0;
                            if domain_left > domain_right {
                                let collapsed = (domain_left + domain_right) * 0.5;
                                domain_left = collapsed;
                                domain_right = collapsed;
                            }
                            // Keep the bus connected to the midpoint trunk.
                            domain_left = domain_left.min(item.mid_x);
                            domain_right = domain_right.max(item.mid_x);

                            // Use per-child anchors directly (clamped to domain) to keep
                            // sibling connectors visually ordered and predictable.
                            let bus_anchor_by_child_idx: Vec<f32> = item
                                .child_xs
                                .iter()
                                .map(|&cx| cx.clamp(domain_left, domain_right))
                                .collect();

                            let mut bus_left = item.mid_x;
                            let mut bus_right = item.mid_x;
                            for &ax in &bus_anchor_by_child_idx {
                                bus_left = bus_left.min(ax);
                                bus_right = bus_right.max(ax);
                            }
                            let bus = vec![
                                NodePoint::new(bus_left, bus_y),
                                NodePoint::new(bus_right, bus_y),
                            ];
                            paint_segments(&bus, edge_spouse_child_color, bracket_w, window);

                            for (child_idx, &cx) in item.child_xs.iter().enumerate() {
                                let bus_x = bus_anchor_by_child_idx[child_idx];
                                if curved_edges {
                                    let vertical_span = (item.child_top - bus_y).abs().max(1.0);
                                    let dx = cx - bus_x;
                                    let bow = if dx.abs() < 10.0 {
                                        0.0
                                    } else {
                                        dx.signum() * (dx.abs() * 0.20).clamp(1.8, 5.5)
                                    };
                                    let drop = sample_cubic(
                                        NodePoint::new(bus_x, bus_y),
                                        NodePoint::new(bus_x + bow, bus_y + vertical_span * 0.38),
                                        NodePoint::new(cx, item.child_top - vertical_span * 0.28),
                                        NodePoint::new(cx, item.child_top),
                                        6,
                                    );
                                    paint_polyline(
                                        &drop,
                                        edge_spouse_child_color,
                                        bracket_w,
                                        window,
                                    );
                                } else {
                                    let drop = if (bus_x - cx).abs() <= 0.5 {
                                        vec![
                                            NodePoint::new(bus_x, bus_y),
                                            NodePoint::new(cx, item.child_top),
                                        ]
                                    } else {
                                        vec![
                                            NodePoint::new(bus_x, bus_y),
                                            NodePoint::new(bus_x, item.child_top),
                                            NodePoint::new(cx, item.child_top),
                                        ]
                                    };
                                    paint_segments(
                                        &drop,
                                        edge_spouse_child_color,
                                        bracket_w,
                                        window,
                                    );
                                }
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
