use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};
use gpui::{
    Context, IntoElement, MouseButton, ObjectFit, PathBuilder, Window, canvas, div, point,
    prelude::*, px, rgb,
};

use crate::gui::views::person_form::FormContext;
use crate::gui::{
    CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, GpuiRoot, H_SPACING, NAME_LINE_CHARS,
    NAME_MAX_CHARS, NODE_RADIUS, SIDEBAR_WIDTH, V_SPACING, i18n,
};

pub(crate) use super::tree_helpers::*;

pub(crate) fn pick_save_path(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(default_name)
        .save_file()
}

pub(crate) fn format_zoom_percent(zoom: f32) -> String {
    format!("{}%", (zoom * 100.0).round() as i32)
}

pub(crate) fn initials_from_name(name: &str) -> String {
    let mut initials = String::new();
    for part in name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
        .take(2)
    {
        if let Some(ch) = part.chars().next() {
            initials.push(ch.to_ascii_uppercase());
        }
    }
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NodePoint {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl NodePoint {
    pub(crate) const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeRole {
    Root,
    Ancestor,
    Spouse,
    Child,
    Sibling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeRole {
    Parent,
    Spouse,
    Child,
    Sibling,
}

#[derive(Debug, Clone)]
pub(crate) struct VisualNode {
    pub(crate) person_id: String,
    pub(crate) name: String,
    pub(crate) center: NodePoint,
    pub(crate) role: NodeRole,
    pub(crate) is_stub: bool,
    pub(crate) gender: Option<String>,
    pub(crate) has_portrait: bool,
    pub(crate) portrait_url: Option<String>,
    pub(crate) years_label: Option<String>,
    pub(crate) has_parents: bool,
    pub(crate) has_children: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VisualEdge {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) role: EdgeRole,
}

#[derive(Debug, Clone)]
pub(crate) struct GraphLayout {
    pub(crate) nodes: Vec<VisualNode>,
    pub(crate) edges: Vec<VisualEdge>,
    /// Family bracket groups: (root_idx, spouse_idx, child_indices).
    /// Used to draw U-bracket connectors between parents and their children.
    pub(crate) family_brackets: Vec<(usize, usize, Vec<usize>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GenderTone {
    Male,
    Female,
}

impl GpuiRoot {
    pub(crate) fn visible_layout(&self) -> Option<GraphLayout> {
        let layout = self.layout.clone()?;
        if self.collapsed_ancestors_nodes.is_empty() && self.collapsed_children_nodes.is_empty() {
            return Some(layout);
        }
        if layout.nodes.is_empty() {
            return Some(layout);
        }

        let root_idx = layout
            .nodes
            .iter()
            .position(|n| n.person_id == self.root_person_id)
            .or_else(|| layout.nodes.iter().position(|n| n.role == NodeRole::Root))
            .unwrap_or(0);

        let mut hidden = vec![false; layout.nodes.len()];
        let traverse_direction = |start_idx: usize, go_up: bool, hidden: &mut [bool]| {
            if start_idx >= layout.nodes.len() {
                return;
            }
            let mut visited = vec![false; layout.nodes.len()];
            let mut queue = VecDeque::new();
            visited[start_idx] = true;
            queue.push_back(start_idx);

            while let Some(idx) = queue.pop_front() {
                let Some(current) = layout.nodes.get(idx) else {
                    continue;
                };
                let current_y = current.center.y;
                for edge in &layout.edges {
                    if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                        continue;
                    }
                    let other_idx = if edge.from == idx {
                        Some(edge.to)
                    } else if edge.to == idx {
                        Some(edge.from)
                    } else {
                        None
                    };
                    let Some(other_idx) = other_idx else {
                        continue;
                    };
                    if other_idx >= layout.nodes.len() || visited[other_idx] {
                        continue;
                    }
                    // Root is a visibility barrier: never hide it and never traverse through it.
                    if other_idx == root_idx {
                        visited[other_idx] = true;
                        continue;
                    }
                    let Some(other) = layout.nodes.get(other_idx) else {
                        continue;
                    };
                    let follow = if go_up {
                        other.center.y < current_y - 0.1
                    } else {
                        other.center.y > current_y + 0.1
                    };
                    if !follow {
                        continue;
                    }
                    visited[other_idx] = true;
                    hidden[other_idx] = true;
                    queue.push_back(other_idx);
                }
            }
        };

        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.collapsed_ancestors_nodes.contains(&node.person_id) {
                traverse_direction(idx, true, &mut hidden);
            }
            if self.collapsed_children_nodes.contains(&node.person_id) {
                traverse_direction(idx, false, &mut hidden);
            }
        }

        if root_idx < hidden.len() {
            hidden[root_idx] = false;
        }
        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.collapsed_ancestors_nodes.contains(&node.person_id)
                || self.collapsed_children_nodes.contains(&node.person_id)
            {
                hidden[idx] = false;
            }
        }

        let mut kept_edges = Vec::with_capacity(layout.edges.len());
        for edge in &layout.edges {
            if edge.from >= hidden.len() || edge.to >= hidden.len() {
                continue;
            }
            // Keep the direct root<->collapse-anchor edge so anchor nodes never float detached.
            let root_anchor_edge = if edge.from == root_idx {
                layout.nodes.get(edge.to).is_some_and(|n| {
                    self.collapsed_ancestors_nodes.contains(&n.person_id)
                        || self.collapsed_children_nodes.contains(&n.person_id)
                })
            } else if edge.to == root_idx {
                layout.nodes.get(edge.from).is_some_and(|n| {
                    self.collapsed_ancestors_nodes.contains(&n.person_id)
                        || self.collapsed_children_nodes.contains(&n.person_id)
                })
            } else {
                false
            };
            if root_anchor_edge {
                kept_edges.push(*edge);
                continue;
            }
            if hidden[edge.from] || hidden[edge.to] {
                continue;
            }
            kept_edges.push(*edge);
        }

        let mut adjacency = vec![Vec::<usize>::new(); layout.nodes.len()];
        for edge in &kept_edges {
            if edge.from < adjacency.len() && edge.to < adjacency.len() {
                adjacency[edge.from].push(edge.to);
                adjacency[edge.to].push(edge.from);
            }
        }

        let mut reachable = vec![false; layout.nodes.len()];
        let mut queue = VecDeque::new();
        let seed = |idx: usize, reachable: &mut [bool], queue: &mut VecDeque<usize>| {
            if idx < reachable.len() && !reachable[idx] {
                reachable[idx] = true;
                queue.push_back(idx);
            }
        };
        // Keep root component, plus collapse anchors so the clicked node never disappears.
        seed(root_idx, &mut reachable, &mut queue);
        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.collapsed_ancestors_nodes.contains(&node.person_id)
                || self.collapsed_children_nodes.contains(&node.person_id)
            {
                seed(idx, &mut reachable, &mut queue);
            }
        }
        while let Some(idx) = queue.pop_front() {
            for &next in &adjacency[idx] {
                if !reachable[next] {
                    reachable[next] = true;
                    queue.push_back(next);
                }
            }
        }

        let mut remap = vec![usize::MAX; layout.nodes.len()];
        let mut nodes = Vec::new();
        for (idx, node) in layout.nodes.iter().enumerate() {
            if reachable[idx] {
                remap[idx] = nodes.len();
                nodes.push(node.clone());
            }
        }

        let mut edges = Vec::new();
        for edge in kept_edges {
            if edge.from < remap.len()
                && edge.to < remap.len()
                && remap[edge.from] != usize::MAX
                && remap[edge.to] != usize::MAX
            {
                edges.push(VisualEdge {
                    from: remap[edge.from],
                    to: remap[edge.to],
                    role: edge.role,
                });
            }
        }

        // Remap bracket groups through the same node index remapping.
        let family_brackets = layout
            .family_brackets
            .iter()
            .filter_map(|(ri, si, children)| {
                let new_ri = remap.get(*ri).copied().filter(|&x| x != usize::MAX)?;
                let new_si = remap.get(*si).copied().filter(|&x| x != usize::MAX)?;
                let new_ch: Vec<usize> = children
                    .iter()
                    .filter_map(|&ci| remap.get(ci).copied().filter(|&x| x != usize::MAX))
                    .collect();
                if new_ch.is_empty() {
                    None
                } else {
                    Some((new_ri, new_si, new_ch))
                }
            })
            .collect();

        Some(GraphLayout { nodes, edges, family_brackets })
    }

    #[allow(dead_code)]
    pub(crate) fn node_has_visible_relative(&self, person_id: &str, search_above: bool) -> bool {
        let Some(layout) = self.visible_layout() else {
            return false;
        };
        let Some(node_idx) = layout.nodes.iter().position(|n| n.person_id == person_id) else {
            return false;
        };
        let node_y = layout.nodes[node_idx].center.y;
        layout.edges.iter().any(|edge| {
            if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                return false;
            }
            let other_idx = if edge.from == node_idx {
                Some(edge.to)
            } else if edge.to == node_idx {
                Some(edge.from)
            } else {
                None
            };
            let Some(other_idx) = other_idx else {
                return false;
            };
            let Some(other) = layout.nodes.get(other_idx) else {
                return false;
            };
            if search_above {
                other.center.y < node_y - 0.1
            } else {
                other.center.y > node_y + 0.1
            }
        })
    }

    pub(crate) fn node_has_visible_non_root_parent(&self, person_id: &str) -> bool {
        let Some(layout) = self.visible_layout() else {
            return false;
        };
        let Some(node_idx) = layout.nodes.iter().position(|n| n.person_id == person_id) else {
            return false;
        };
        let node_y = layout.nodes[node_idx].center.y;
        layout.edges.iter().any(|edge| {
            if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                return false;
            }
            let other_idx = if edge.from == node_idx {
                Some(edge.to)
            } else if edge.to == node_idx {
                Some(edge.from)
            } else {
                None
            };
            let Some(other_idx) = other_idx else {
                return false;
            };
            let Some(other) = layout.nodes.get(other_idx) else {
                return false;
            };
            other.center.y < node_y - 0.1 && other.person_id != self.root_person_id
        })
    }

    pub(crate) fn node_has_visible_non_root_child(&self, person_id: &str) -> bool {
        let Some(layout) = self.visible_layout() else {
            return false;
        };
        let Some(node_idx) = layout.nodes.iter().position(|n| n.person_id == person_id) else {
            return false;
        };
        let node_y = layout.nodes[node_idx].center.y;
        layout.edges.iter().any(|edge| {
            let other_idx = if edge.from == node_idx {
                Some(edge.to)
            } else if edge.to == node_idx {
                Some(edge.from)
            } else {
                None
            };
            let Some(other_idx) = other_idx else {
                return false;
            };
            let Some(other) = layout.nodes.get(other_idx) else {
                return false;
            };
            other.center.y > node_y + 0.1 && other.person_id != self.root_person_id
        })
    }

    pub(crate) fn render_tree_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = &self.theme;
        let _t = i18n::t(self.lang);
        let vp = window.viewport_size();
        self.tree_w = (f32::from(vp.width) - SIDEBAR_WIDTH).max(100.0);
        self.tree_h = f32::from(vp.height).max(100.0);

        let radius = (NODE_RADIUS * self.zoom).clamp(16.0, 72.0);
        let selected_id = self.selected_person_id.clone();
        let node_stub_color: gpui::Rgba = theme.tokens.colors.bg.hover.into();
        let layout = self.visible_layout();
        let tree_w = self.tree_w;
        let tree_h = self.tree_h;

        // ── Canvas layer (edge lines and bracket connectors) ────────────────
        let canvas_layer = self.render_tree_canvas_layer(&layout);

        // ── Scene container ─────────────────────────────────────────────────
        let mut scene = div()
            .id("tree-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .track_scroll(&self.scroll_handle)
            .bg(theme.tokens.colors.bg.panel)
            .child(canvas_layer)
            .on_scroll_wheel(cx.listener(Self::on_tree_scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_move(cx.listener(Self::on_tree_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::on_tree_mouse_up));

        if self.hand_tool_enabled {
            scene = scene.cursor_move();
        }

        if let Some(layout) = layout.as_ref() {
            // ── Node cards and overlay elements ─────────────────────────────
            let node_elements = self.render_tree_node_cards(
                layout, &selected_id, node_stub_color, radius, cx,
            );
            scene = scene.children(node_elements);

            // ── Spouse picker popup ──────────────────────────────────────────
            if let Some(picker) = self.render_tree_spouse_picker(layout, cx) {
                scene = scene.child(picker);
            }
        } else {
            // ── Empty placeholder ────────────────────────────────────────────
            scene = scene.child(self.render_tree_empty_placeholder(tree_w, tree_h));
        }

        let controls = self.render_tree_controls(window, cx);
        let header = self.render_tree_search_header(cx);
        let selected_info = self.render_tree_selected_info();

        div()
            .size_full()
            .relative()
            .bg(theme.tokens.colors.text.inverse)
            .child(scene)
            .child(header)
            .child(controls)
            .child(selected_info)
    }

    /// Builds the canvas layer that paints all edge lines and family bracket connectors.
    fn render_tree_canvas_layer(&self, layout: &Option<GraphLayout>) -> gpui::AnyElement {
        let theme = &self.theme;
        let zoom_value = self.zoom;
        let pan_x = self.pan_x;
        let pan_y = self.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let line_width = (1.7 * self.zoom).clamp(1.0, 2.6);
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
                    let points = edge_points(edge.role, from_center, to_center, card_top_offset, card_half_w, from_bot, to_bot);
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

    /// Builds the portrait or initials circle element for a single node card.
    fn render_tree_node_circle(
        &self,
        radius: f32,
        border_width: f32,
        border_color: gpui::Hsla,
        role_fill: gpui::Rgba,
        initials: String,
        portrait_path: Option<&str>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        if let Some(path) = portrait_path {
            let arc_path: std::sync::Arc<std::path::Path> =
                std::sync::Arc::from(std::path::Path::new(path));
            // Outer ring: border only.
            // Image uses object_fit::Fill so new_bounds == bounds exactly,
            // allowing rounded_full on the img to produce a perfect circle mask.
            let inner = (radius - border_width).max(0.0);
            div()
                .w(px(radius * 2.0))
                .h(px(radius * 2.0))
                .rounded_full()
                .border(px(border_width))
                .border_color(border_color)
                .flex_shrink_0()
                .child(
                    gpui::img(arc_path)
                        .w(px(inner * 2.0))
                        .h(px(inner * 2.0))
                        .rounded_full()
                        .object_fit(ObjectFit::Fill),
                )
                .into_any_element()
        } else {
            div()
                .w(px(radius * 2.0))
                .h(px(radius * 2.0))
                .rounded_full()
                .bg(role_fill)
                .border(px(border_width))
                .border_color(border_color)
                .flex()
                .justify_center()
                .items_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.primary)
                .child(initials)
                .into_any_element()
        }
    }

    /// Builds the ↑ (expand parents) and ↓ (expand children) overlay buttons for a node.
    /// Returns `(expand_up_element, expand_down_element)`.
    fn render_tree_node_expand_buttons(
        &self,
        node_idx: usize,
        node: &VisualNode,
        layout: &GraphLayout,
        center: NodePoint,
        pid: &str,
        cx: &mut Context<Self>,
    ) -> (Option<gpui::AnyElement>, Option<gpui::AnyElement>) {
        let theme = &self.theme;
        if self.zoom < 0.52 {
            return (None, None);
        }

        let node_has_parents = node.has_parents;
        let node_has_children = node.has_children;
        let node_y = node.center.y;
        let mut parents_in_layout = false;
        let mut children_in_layout = false;
        let mut non_root_parent_in_layout = false;
        for edge in &layout.edges {
            if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                continue;
            }
            let other_idx = if edge.from == node_idx {
                Some(edge.to)
            } else if edge.to == node_idx {
                Some(edge.from)
            } else {
                None
            };
            let Some(other_idx) = other_idx else {
                continue;
            };
            let Some(other_node) = layout.nodes.get(other_idx) else {
                continue;
            };
            if other_node.center.y < node_y - 0.1 {
                parents_in_layout = true;
                if other_node.person_id != self.root_person_id {
                    non_root_parent_in_layout = true;
                }
            } else if other_node.center.y > node_y + 0.1 {
                children_in_layout = true;
            }
        }

        let ancestors_expanded = self.expanded_ancestors.contains(pid);
        let children_node_expanded = self.expanded_children_nodes.contains(pid);
        let parents_collapsed = self.collapsed_ancestors_nodes.contains(pid);
        let children_collapsed = self.collapsed_children_nodes.contains(pid);
        let ancestors_active = ancestors_expanded || (parents_in_layout && !parents_collapsed);
        let children_active = children_node_expanded || (children_in_layout && !children_collapsed);

        // Hide ↑ when the only visible parent is the current root and there
        // is no expanded/collapsed ancestor branch to toggle.
        let show_expand_up = node_has_parents
            && (ancestors_expanded
                || parents_collapsed
                || !parents_in_layout
                || non_root_parent_in_layout);
        let show_expand_down = node_has_children;

        let expand_up_el = if show_expand_up {
            let pid_expand_up = pid.to_string();
            let exp_up_id = gpui::SharedString::from(format!("node-eu-{node_idx}"));
            let (up_bg, up_fg) = if ancestors_active {
                (
                    theme.tokens.colors.status.warning,
                    theme.tokens.colors.bg.app,
                )
            } else {
                (
                    theme.tokens.colors.bg.panel,
                    theme.tokens.colors.status.warning,
                )
            };
            // ↑ button centered on the card's top edge.
            Some(
                div()
                    .id(exp_up_id)
                    .absolute()
                    .left(px(center.x - 9.0))
                    .top(px(center.y - CARD_TOP_OFFSET - 9.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(up_bg)
                    .border_1()
                    .border_color(theme.tokens.colors.status.warning)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(up_fg)
                    .cursor_pointer()
                    .hover(|h| h.opacity(0.8))
                    .child("↑")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.expand_parents_from(pid_expand_up.clone(), cx);
                        }),
                    )
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };

        let expand_dn_el = if show_expand_down {
            let pid_expand_down = pid.to_string();
            let exp_dn_id = gpui::SharedString::from(format!("node-ed-{node_idx}"));
            let (dn_bg, dn_fg) = if children_active {
                (
                    theme.tokens.colors.status.success,
                    theme.tokens.colors.bg.app,
                )
            } else {
                (
                    theme.tokens.colors.bg.panel,
                    theme.tokens.colors.status.success,
                )
            };
            // ↓ button centered on the card's bottom edge.
            Some(
                div()
                    .id(exp_dn_id)
                    .absolute()
                    .left(px(center.x - 9.0))
                    .top(px(center.y + CARD_BOT_OFFSET - 9.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(dn_bg)
                    .border_1()
                    .border_color(theme.tokens.colors.status.success)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(dn_fg)
                    .cursor_pointer()
                    .hover(|h| h.opacity(0.8))
                    .child("↓")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.expand_children_from(pid_expand_down.clone(), cx);
                        }),
                    )
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };

        (expand_up_el, expand_dn_el)
    }

    /// Builds the bottom action row ("+" toggle, "↔" siblings) and the inline add-member
    /// dropdown menu for a node card. Returns `(btn_row, Some(menu_div))` when the menu
    /// is open, or `(btn_row, None)` otherwise.
    fn render_tree_node_action_row(
        &self,
        node_idx: usize,
        node: &VisualNode,
        pid: &str,
        is_menu_open: bool,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, Option<gpui::AnyElement>) {
        let theme = &self.theme;
        let node_has_parents = node.has_parents;
        let siblings_expanded = self.expanded_siblings.contains(pid);
        let pid_add_toggle = pid.to_string();
        let pid_siblings = pid.to_string();

        let add_toggle_id = gpui::SharedString::from(format!("node-add-{node_idx}"));
        let exp_sib_id = gpui::SharedString::from(format!("node-sib-{node_idx}"));

        // Bottom action row: "+" menu toggle and "↔" siblings
        let btn_row = div()
            .mt_1()
            .flex()
            .gap_1()
            .justify_center()
            .child({
                let d = div()
                    .id(add_toggle_id)
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .hover(|h| {
                        h.bg(theme.tokens.colors.bg.selected)
                            .text_color(theme.tokens.colors.text.primary)
                    });
                let d = if is_menu_open {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.text.primary)
                } else {
                    d.text_color(theme.tokens.colors.text.muted)
                };
                d.child(if is_menu_open { "✕" } else { "+" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if this.node_add_menu_open.as_deref() == Some(pid_add_toggle.as_str()) {
                            this.node_add_menu_open = None;
                        } else {
                            this.node_add_menu_open = Some(pid_add_toggle.clone());
                        }
                        cx.notify();
                    }))
            })
            .when(node_has_parents, |row| {
                let d = div()
                    .id(exp_sib_id)
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer();
                let d = if siblings_expanded {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.tech.code_inline)
                        .hover(|h| {
                            h.bg(theme.tokens.colors.bg.hover)
                                .text_color(theme.tokens.colors.tech.code_inline)
                        })
                } else {
                    d.text_color(theme.tokens.colors.tech.code_inline)
                        .hover(|h| {
                            h.bg(theme.tokens.colors.bg.selected)
                                .text_color(theme.tokens.colors.tech.code_inline)
                        })
                };
                row.child(d.child("↔").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_siblings_for_node(pid_siblings.clone(), cx);
                })))
            })
            .into_any_element();

        // Inline dropdown menu — only rendered when open for this node
        let menu_el = if is_menu_open {
            let pid_son = pid.to_string();
            let pid_dau = pid.to_string();
            let pid_fat = pid.to_string();
            let pid_mot = pid.to_string();
            let pid_spouse = pid.to_string();

            Some(
                div()
                    .mt_0p5()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .p_1()
                    // + Hijo
                    .child(
                        div()
                            .id(("node-son", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.success)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.status.success)
                            })
                            .child("↓ Add son")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsSonOf(pid_son.clone()), cx);
                            })),
                    )
                    // + Hija
                    .child(
                        div()
                            .id(("node-dau", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.success)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.status.success)
                            })
                            .child("↓ Add daughter")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsDaughterOf(pid_dau.clone()), cx);
                            })),
                    )
                    // + Padre
                    .child(
                        div()
                            .id(("node-fat", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.text.primary)
                            })
                            .child("↑ Add father")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsFatherOf(pid_fat.clone()), cx);
                            })),
                    )
                    // + Madre
                    .child(
                        div()
                            .id(("node-mot", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.tech.code_inline)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.text.primary)
                            })
                            .child("↑ Add mother")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsMotherOf(pid_mot.clone()), cx);
                            })),
                    )
                    // + Spouse
                    .child(
                        div()
                            .id(("node-sp", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.accent.hover)
                            })
                            .child("+ Add spouse")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsSpouseOf(pid_spouse.clone()), cx);
                            })),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        (btn_row, menu_el)
    }

    /// Iterates over all layout nodes and builds the full list of card + overlay elements.
    fn render_tree_node_cards(
        &self,
        layout: &GraphLayout,
        selected_id: &Option<String>,
        node_stub_color: gpui::Rgba,
        radius: f32,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let theme = &self.theme;
        let mut node_elements = Vec::with_capacity(layout.nodes.len());
        let mut open_menu_element: Option<gpui::AnyElement> = None;

        for (node_idx, node) in layout.nodes.iter().enumerate() {
            let center = self.world_to_scene(node.center);
            let is_selected = selected_id
                .as_deref()
                .is_some_and(|selected| selected == node.person_id.as_str());
            let gender_border_color = match node.gender.as_deref() {
                Some("F") | Some("f") => gpui::rgb(0xe879a8),
                Some("M") | Some("m") => gpui::rgb(0x5a9fd4),
                _ => theme.tokens.colors.text.secondary.into(),
            };
            let border_color: gpui::Hsla = if is_selected {
                theme.tokens.colors.accent.default
            } else {
                gender_border_color.into()
            };
            let border_width = if is_selected { 3.0_f32 } else { 2.0_f32 };
            let initials = initials_from_name(&node.name);
            let lines = wrap_name_lines(&node.name);
            let role_fill = node_fill(
                node.role,
                node.is_stub,
                node.gender.as_deref(),
                node.has_portrait,
                node_stub_color,
            );
            let pid = node.person_id.clone();

            let portrait_path_str: Option<String> = node
                .portrait_url
                .as_deref()
                .filter(|p| std::path::Path::new(p).exists())
                .map(str::to_string);

            let circle = self.render_tree_node_circle(
                radius,
                border_width,
                border_color,
                role_fill,
                initials,
                portrait_path_str.as_deref(),
            );

            // Card: fixed size, accent bar at top (gender/selection color) + border.
            let accent_bar = div()
                .w_full()
                .h(px(4.0))
                .rounded_t(px(5.0))
                .bg(border_color);
            let mut card = div()
                .id(("node", node_idx))
                .absolute()
                .left(px(center.x - CARD_W * 0.5))
                .top(px(center.y - CARD_TOP_OFFSET))
                .w(px(CARD_W))
                .h(px(CARD_H))
                .flex()
                .flex_col()
                .items_center()
                .rounded(px(6.0))
                .border_1()
                .border_color(border_color)
                .bg(theme.tokens.colors.bg.panel)
                .shadow_sm()
                .child(accent_bar)
                .child(div().h(px(6.0)))
                .child(circle);

            if self.zoom >= 0.52 {
                let mut name_block = div()
                    .mt_1()
                    .px_2()
                    .py_0p5()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .text_center()
                            .child(lines.first().cloned().unwrap_or_default()),
                    );
                if let Some(second) = lines.get(1) {
                    name_block = name_block.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .text_center()
                            .child(second.clone()),
                    );
                }
                if let Some(years) = &node.years_label {
                    name_block = name_block.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .text_center()
                            .child(years.clone()),
                    );
                }
                card = card.child(name_block);
            }

            {
                let pid_click = pid.clone();
                card = card.on_click(cx.listener(move |this, _, _, cx| {
                    if !this.drag_moved {
                        this.select_root_from_node(pid_click.clone(), cx);
                    }
                }));
            }

            // ♥ button in top-left corner — only on the ACTIVE spouse's card
            // (or the first visible spouse when showing all), and only when
            // there are multiple possible spouses to choose from.
            if matches!(node.role, NodeRole::Spouse) {
                let all_spouses_count = self.family_tree.as_ref()
                    .map(|f| family_level_nodes(f, "spouse").len())
                    .unwrap_or(0);
                let is_active_spouse = match &self.active_spouse_id {
                    Some(id) => id == &node.person_id,
                    None => layout.nodes.iter()
                        .find(|n| matches!(n.role, NodeRole::Spouse))
                        .is_some_and(|first| first.person_id == node.person_id),
                };
                if all_spouses_count > 1 && is_active_spouse {
                    let menu_open_now = self.spouse_menu_open;
                    let btn_x = center.x - CARD_W / 2.0 + 3.0;
                    let btn_y = center.y - CARD_TOP_OFFSET + 7.0;
                    let heart_id = gpui::SharedString::from(format!("spouse-heart-{node_idx}"));
                    let heart = div()
                        .id(heart_id)
                        .absolute()
                        .left(px(btn_x))
                        .top(px(btn_y))
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.tokens.colors.accent.default)
                        .bg(if menu_open_now {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.0))
                        .text_color(if menu_open_now {
                            theme.tokens.colors.text.inverse
                        } else {
                            theme.tokens.colors.accent.default
                        })
                        .cursor_pointer()
                        .hover(|h| h.opacity(0.8))
                        .child("♥")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.spouse_menu_open = !this.spouse_menu_open;
                            cx.notify();
                        }));
                    node_elements.push(heart.into_any_element());
                }
            }

            // Action buttons — visible at zoom >= 0.52
            let is_menu_open = self.node_add_menu_open.as_deref() == Some(pid.as_str());

            // ↑ / ↓ expand buttons: built as standalone scene elements so they
            // are siblings of the card (not children), ensuring hit-testing works even
            // though they overlap the circle's edge from outside the card bounds.
            let (expand_up_el, expand_dn_el) = self.render_tree_node_expand_buttons(
                node_idx, node, layout, center, &pid, cx,
            );

            if self.zoom >= 0.52 {
                let (btn_row, menu_el) =
                    self.render_tree_node_action_row(node_idx, node, &pid, is_menu_open, cx);
                card = card.child(btn_row);
                if let Some(menu) = menu_el {
                    card = card.child(menu);
                }
            }

            if is_menu_open {
                open_menu_element = Some(card.into_any_element());
            } else {
                node_elements.push(card.into_any_element());
            }
            // Push expand buttons as independent scene elements so they are not
            // clipped by the card's hit-test bounds.
            if let Some(el) = expand_up_el {
                node_elements.push(el);
            }
            if let Some(el) = expand_dn_el {
                node_elements.push(el);
            }
        }
        // Render the node with an open menu last so it appears on top of all other nodes.
        if let Some(el) = open_menu_element {
            node_elements.push(el);
        }

        node_elements
    }

    /// Builds the spouse picker context menu popup, or returns `None` when it should not be shown.
    fn render_tree_spouse_picker(
        &self,
        layout: &GraphLayout,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let theme = &self.theme;
        if !self.spouse_menu_open {
            return None;
        }
        let family = self.family_tree.as_ref()?;
        let all_spouses: Vec<_> = family_level_nodes(family, "spouse").iter().cloned().collect();
        if all_spouses.len() <= 1 {
            return None;
        }

        // Position near the active spouse node (or first spouse)
        let anchor_node = layout.nodes.iter().find(|n| matches!(n.role, NodeRole::Spouse));
        let menu_x = anchor_node
            .map(|n| self.world_to_scene(n.center).x - CARD_W / 2.0 + 3.0)
            .unwrap_or(80.0);
        let menu_y = anchor_node
            .map(|n| self.world_to_scene(n.center).y - CARD_TOP_OFFSET + 28.0)
            .unwrap_or(100.0);

        let mut menu = div()
            .absolute()
            .left(px(menu_x))
            .top(px(menu_y))
            .w(px(180.0))
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(px(5.0))
            .shadow_md()
            .py_1();

        // "All spouses" option
        let all_active = self.active_spouse_id.is_none();
        menu = menu.child(
            div()
                .id("spouse-menu-all")
                .px_2()
                .py_1()
                .text_xs()
                .cursor_pointer()
                .text_color(if all_active {
                    theme.tokens.colors.accent.default
                } else {
                    theme.tokens.colors.text.secondary
                })
                .when(all_active, |d| d.bg(theme.tokens.colors.bg.selected))
                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                .child(if all_active { "✓ Todas las parejas" } else { "Todas las parejas" })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_active_spouse(None, cx);
                })),
        );

        for (sp_idx, sp) in all_spouses.iter().enumerate() {
            let sp_pid = sp.person_id.clone();
            let sp_name = sp.name.as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| sp.person_id.clone());
            let is_active = self.active_spouse_id.as_deref() == Some(sp_pid.as_str());
            let label = if is_active { format!("✓ {sp_name}") } else { sp_name };
            menu = menu.child(
                div()
                    .id(("spouse-menu-item", sp_idx))
                    .px_2()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if is_active {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.text.secondary
                    })
                    .when(is_active, |d| d.bg(theme.tokens.colors.bg.selected))
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_active_spouse(Some(sp_pid.clone()), cx);
                    })),
            );
        }

        Some(menu.into_any_element())
    }

    /// Builds the centered placeholder shown when there is no tree data to display.
    fn render_tree_empty_placeholder(&self, tree_w: f32, tree_h: f32) -> gpui::AnyElement {
        let theme = &self.theme;
        div()
            .absolute()
            .top(px(tree_h * 0.5 - 14.0))
            .left(px(tree_w * 0.5 - 180.0))
            .w(px(360.0))
            .text_center()
            .text_sm()
            .text_color(theme.tokens.colors.text.muted)
            .child("No tree data to display")
            .into_any_element()
    }

    fn render_tree_controls(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let fullscreen = window.is_fullscreen();
        let zoom_percent = format_zoom_percent(self.zoom);

        div()
            .absolute()
            .top(px(12.0))
            .right(px(12.0))
            .p_2()
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(theme.tokens.colors.bg.app)
            .shadow_sm()
            .opacity(0.18)
            .hover(|h| h.opacity(1.0))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("zoom_out")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_sm()
                            .child("-")
                            .on_click(cx.listener(Self::on_zoom_out)),
                    )
                    .child(
                        div()
                            .id("zoom_in")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_sm()
                            .child("+")
                            .on_click(cx.listener(Self::on_zoom_in)),
                    )
                    .child(
                        div()
                            .id("zoom_reset")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(zoom_percent)
                            .on_click(cx.listener(Self::on_zoom_reset)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("toggle_hand")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .when(self.hand_tool_enabled, |this| {
                                this.bg(theme.tokens.colors.bg.selected)
                            })
                            .when(!self.hand_tool_enabled, |this| {
                                this.bg(theme.tokens.colors.bg.panel)
                            })
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Mano")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.hand_tool_enabled = !this.hand_tool_enabled;
                                if !this.hand_tool_enabled {
                                    this.dragging = false;
                                    this.drag_button = None;
                                    this.drag_start_cursor = None;
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("toggle_fullscreen")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(if fullscreen {
                                "Salir pantalla completa"
                            } else {
                                "Pantalla completa"
                            })
                            .on_click(cx.listener(|_, _, window, cx| {
                                window.toggle_fullscreen();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("print_tree")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Imprimir")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.print_tree() {
                                    this.set_error(format!("print tree: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save_svg")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Save SVG")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.export_svg() {
                                    this.set_error(format!("exportar svg: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save_pdf")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Save PDF")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.export_pdf() {
                                    this.set_error(format!("exportar pdf: {err:#}"));
                                }
                                cx.notify();
                            })),
                    ),
        ).into_any_element()
    }

    fn render_tree_search_header(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let tree_search_query = self.tree_search_input.read(cx).content().trim().to_string();
        let tree_search_matches =
            find_person_lookup_matches(&self.person_lookup, &tree_search_query, 6);
        let tree_search_input = self.tree_search_input.clone();
        // Minimal search panel — just the input and autocomplete results.
        // The container is nearly transparent; fully opaque when hovered or
        // when results are open (so the dropdown remains readable).
        let has_results = !tree_search_matches.is_empty();
        let search_open = !tree_search_query.is_empty();
        let search_opacity: f32 = if search_open { 1.0 } else { 0.35 };
        let mut header = div()
            .absolute()
            .top(px(12.0))
            .left(px(12.0))
            .w(px(220.0))
            .flex()
            .flex_col()
            .gap_0p5()
            .opacity(search_opacity)
            .hover(|h| h.opacity(1.0))
            .child(tree_search_input.clone());

        if self.tree_loading {
            header = header.child(
                div()
                    .px_1()
                    .text_xs()
                    .text_color(theme.tokens.colors.status.warning)
                    .child("Cargando..."),
            );
        }

        if has_results {
            let mut matches_list = div()
                .mt_0p5()
                .flex()
                .flex_col()
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .bg(theme.tokens.colors.bg.app)
                .shadow_sm()
                .rounded(px(4.0));
            for (idx, person) in tree_search_matches.iter().enumerate() {
                let pid = person.person_id.clone();
                let label = person
                    .name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| pid.clone());
                matches_list = matches_list.child(
                    div()
                        .id(("tree_search_match", idx))
                        .px_2()
                        .py_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_root_from_node(pid.clone(), cx);
                        })),
                );
            }
            header = header.child(matches_list);
        }
        header.into_any_element()
    }

    fn render_tree_selected_info(
        &self,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        // Selected person info panel (bottom left)
        if let Some(pid) = &self.selected_person_id {
            let person_name = self
                .person_detail
                .as_ref()
                .filter(|d| &d.person.person_id == pid)
                .and_then(|d| d.person.name.clone())
                .or_else(|| {
                    self.person_lookup
                        .iter()
                        .find(|p| &p.person_id == pid)
                        .and_then(|p| p.name.clone())
                })
                .unwrap_or_else(|| pid.clone());
            let lifespan = self
                .person_detail
                .as_ref()
                .filter(|d| &d.person.person_id == pid)
                .and_then(|d| d.person.lifespan.clone())
                .unwrap_or_default();
            div()
                .absolute()
                .bottom(px(12.0))
                .left(px(12.0))
                .p_2()
                .border_1()
                .border_color(theme.tokens.colors.accent.default)
                .bg(theme.tokens.colors.bg.selected)
                .text_xs()
                .text_color(theme.tokens.colors.text.inverse)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(person_name),
                )
                .when(!lifespan.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(lifespan),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        }
    }
}
