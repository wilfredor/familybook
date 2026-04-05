use gpui::{Context, PathBuilder, canvas, div, point, prelude::*, px};

use super::tree_helpers::{display_name, person_year_span};
use crate::gui::{GpuiRoot, i18n};

// ── Layout constants ──────────────────────────────────────────────────────────
const CARD_W: f32 = 140.0;
const CARD_H: f32 = 48.0;
const COL_SLOT: f32 = 160.0; // horizontal slot width per leaf
const ROW_H: f32 = 110.0; // vertical spacing between generations

// ── Layout computation ────────────────────────────────────────────────────────

/// Compute (world_x_center, world_y_center) for each node index.
fn compute_layout(
    nodes: &[familybook::db::tree::DescendantNode],
) -> Vec<(f32, f32)> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }

    // Post-order: compute subtree leaf-count for each node.
    // Nodes are in BFS order so reversing gives children before parents.
    let mut leaf_count = vec![0usize; n];
    for i in (0..n).rev() {
        leaf_count[i] = if nodes[i].child_indices.is_empty() {
            1
        } else {
            nodes[i].child_indices.iter().map(|&c| leaf_count[c]).sum()
        };
    }

    let mut positions = vec![(0.0f32, 0.0f32); n];
    // x_left[i] = leftmost leaf slot available for node i's subtree
    let mut x_left = vec![0.0f32; n];

    // BFS to assign positions (pre-order)
    let mut queue = std::collections::VecDeque::new();
    // Root centered at 0
    x_left[0] = -(leaf_count[0] as f32 - 1.0) * COL_SLOT * 0.5;
    queue.push_back(0usize);

    while let Some(idx) = queue.pop_front() {
        // This node's center x = x_left[idx] + (leaf_count[idx]-1)*slot*0.5
        let cx = x_left[idx] + (leaf_count[idx] as f32 - 1.0) * COL_SLOT * 0.5;
        let cy = nodes[idx].generation as f32 * ROW_H;
        positions[idx] = (cx, cy);

        // Distribute children left-to-right
        let mut child_x_cursor = x_left[idx];
        for &child_idx in &nodes[idx].child_indices {
            x_left[child_idx] = child_x_cursor;
            child_x_cursor += leaf_count[child_idx] as f32 * COL_SLOT;
            queue.push_back(child_idx);
        }
    }

    positions
}

// ── Connector paint ───────────────────────────────────────────────────────────

fn paint_desc_connectors(
    nodes: &[familybook::db::tree::DescendantNode],
    positions: &[(f32, f32)],
    zoom: f32,
    pan_x: f32,
    pan_y: f32,
    half_w: f32,
    half_h: f32,
    origin_x: f32,
    origin_y: f32,
    color: gpui::Rgba,
    window: &mut gpui::Window,
) {
    let wx_to_px = |wx: f32| origin_x + half_w + pan_x + wx * zoom;
    let wy_to_py = |wy: f32| origin_y + half_h + pan_y + wy * zoom;
    let card_h = CARD_H * zoom;
    let mid_gap = (ROW_H * zoom - card_h) * 0.5; // vertical gap between card bottom and next row top

    for (idx, node) in nodes.iter().enumerate() {
        if node.child_indices.is_empty() {
            continue;
        }
        let (wx, wy) = positions[idx];
        let parent_cx = wx_to_px(wx);
        let parent_bot = wy_to_py(wy) + card_h * 0.5;
        let elbow_y = parent_bot + mid_gap;

        for &child_idx in &node.child_indices {
            let (cwx, cwy) = positions[child_idx];
            let child_cx = wx_to_px(cwx);
            let child_top = wy_to_py(cwy) - card_h * 0.5;

            // Vertical stem down from parent
            let mut pb = PathBuilder::stroke(px(1.5));
            pb.move_to(point(px(parent_cx), px(parent_bot)));
            pb.line_to(point(px(parent_cx), px(elbow_y)));
            // Horizontal to child
            pb.line_to(point(px(child_cx), px(elbow_y)));
            // Vertical stem to child
            pb.line_to(point(px(child_cx), px(child_top)));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
    }
}

// ── Renderer ──────────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_tree_descendants_scene(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tree_w = self.tree.tree_w;
        let tree_h = self.tree.tree_h;
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        let Some(desc) = self.tree.descendants.as_deref() else {
            return div()
                .relative()
                .w(px(tree_w))
                .h(px(tree_h))
                .overflow_hidden()
                .bg(theme.tokens.colors.bg.panel)
                .child(self.render_tree_empty_placeholder(tree_w, tree_h))
                .into_any_element();
        };

        if desc.nodes.is_empty() {
            return div()
                .relative()
                .w(px(tree_w))
                .h(px(tree_h))
                .overflow_hidden()
                .bg(theme.tokens.colors.bg.panel)
                .child(self.render_tree_empty_placeholder(tree_w, tree_h))
                .into_any_element();
        }

        let positions = compute_layout(&desc.nodes);
        let zoom = self.tree.zoom.max(0.01);
        let pan_x = self.tree.pan_x;
        let pan_y = self.tree.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let selected_id = self.explorer.selected_person_id.clone();

        // Colors
        let bg_panel = theme.tokens.colors.bg.panel;
        let card_bg = theme.tokens.colors.bg.elevated;
        let card_border = theme.tokens.colors.border.default;
        let card_radius = px(theme.tokens.density.radius.md);
        let text_primary = theme.tokens.colors.text.primary;
        let text_muted = theme.tokens.colors.text.muted;
        let accent = theme.tokens.colors.accent.default;
        let male_color: gpui::Rgba = theme.tokens.colors.status.info.into();
        let female_color: gpui::Rgba = theme.tokens.colors.status.error.into();
        let connector_color: gpui::Rgba = theme.tokens.colors.border.strong.into();
        let name_size = (11.0 * zoom).clamp(8.0, 17.0);
        let years_size = (9.0 * zoom).clamp(7.0, 13.0);
        let border_bar_w = (3.5 * zoom).clamp(2.0, 6.0);
        let show_text = zoom >= 0.45;
        let show_years = zoom >= 0.58;
        let scaled_card_w = CARD_W * zoom;
        let scaled_card_h = CARD_H * zoom;

        // Canvas connector layer
        let nodes_for_canvas = desc.nodes.clone();
        let positions_for_canvas = positions.clone();
        let canvas_layer = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                paint_desc_connectors(
                    &nodes_for_canvas,
                    &positions_for_canvas,
                    zoom,
                    pan_x,
                    pan_y,
                    half_w,
                    half_h,
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    connector_color,
                    window,
                );
            },
        );

        let wx_to_sx = |wx: f32| half_w + pan_x + wx * zoom;
        let wy_to_sy = |wy: f32| half_h + pan_y + wy * zoom;

        let mut scene = div()
            .id("tree-desc-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .bg(bg_panel)
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .child(canvas_layer),
            )
            .on_scroll_wheel(cx.listener(Self::on_tree_scroll))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(Self::on_tree_mouse_down),
            )
            .on_mouse_down(
                gpui::MouseButton::Middle,
                cx.listener(Self::on_tree_mouse_down),
            )
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(Self::on_tree_mouse_down),
            )
            .on_mouse_move(cx.listener(Self::on_tree_mouse_move))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(
                gpui::MouseButton::Middle,
                cx.listener(Self::on_tree_mouse_up),
            )
            .on_mouse_up(
                gpui::MouseButton::Right,
                cx.listener(Self::on_tree_mouse_up),
            );

        // Generation label: "↓ Descendants" badge at the top
        let _ = t; // suppress unused warning

        for (idx, node) in desc.nodes.iter().enumerate() {
            let (wx, wy) = positions[idx];
            let sx = wx_to_sx(wx) - scaled_card_w * 0.5;
            let sy = wy_to_sy(wy) - scaled_card_h * 0.5;

            let name = display_name(&node.person);
            let years = person_year_span(&node.person);
            let gender = node.person.gender.as_deref().unwrap_or("");
            let person_id = node.person.person_id.clone();
            let is_selected = selected_id.as_deref() == Some(&person_id);

            let bar_color = match gender {
                "M" => male_color,
                "F" => female_color,
                _ => connector_color,
            };

            let card = div()
                .id(("desc_card", idx))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(scaled_card_w))
                .h(px(scaled_card_h))
                .bg(card_bg)
                .border_1()
                .border_color(if is_selected { accent } else { card_border })
                .rounded(card_radius)
                .overflow_hidden()
                .cursor_pointer()
                .flex()
                .flex_row()
                .on_click({
                    let pid = person_id.clone();
                    cx.listener(move |this, _, _, cx| {
                        use crate::gui::messages::AppMessage;
                        this.handle_message(AppMessage::SelectPerson(pid.clone()), cx);
                    })
                })
                .child(
                    // Gender colour bar on the left
                    div()
                        .w(px(border_bar_w))
                        .h_full()
                        .bg(gpui::Hsla::from(bar_color)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .px(px(5.0 * zoom))
                        .py(px(3.0 * zoom))
                        .gap(px(1.5 * zoom))
                        .child(if show_text {
                            div()
                                .text_size(px(name_size))
                                .text_color(text_primary)
                                .font_weight(if is_selected {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .overflow_hidden()
                                .child(name)
                                .into_any_element()
                        } else {
                            div().into_any_element()
                        })
                        .child(if show_years {
                            if let Some(y) = years {
                                div()
                                    .text_size(px(years_size))
                                    .text_color(text_muted)
                                    .child(y)
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            }
                        } else {
                            div().into_any_element()
                        }),
                );

            scene = scene.child(card);
        }

        scene.into_any_element()
    }
}
