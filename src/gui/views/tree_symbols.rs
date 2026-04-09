use std::collections::HashSet;

use gpui::{Context, PathBuilder, Window, canvas, div, point, prelude::*, px};

use super::tree_helpers::{edge_points, gender_tone, wrap_name_lines};
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualNode};
use crate::gui::GpuiRoot;

struct LegendEntry {
    symbol: &'static str,
    label_es: &'static str,
    label_en: &'static str,
}

const SYMBOL_RADIUS_WORLD: f32 = 22.0;

#[derive(Clone, Copy)]
enum PedigreeSymbolShape {
    Square,
    Circle,
    Diamond,
}

#[derive(Clone, Copy)]
struct SymbolPalette {
    background: gpui::Hsla,
    fill: gpui::Hsla,
    stub_fill: gpui::Hsla,
    stroke: gpui::Hsla,
    selected: gpui::Hsla,
    path: gpui::Hsla,
    text: gpui::Hsla,
    muted_text: gpui::Hsla,
    connector: gpui::Rgba,
    spouse_connector: gpui::Rgba,
    sibling_connector: gpui::Rgba,
    deceased: gpui::Rgba,
    proband: gpui::Rgba,
}

#[derive(Clone, Copy)]
struct SymbolFamilyBracketGeometry {
    couple_left: NodePoint,
    couple_right: NodePoint,
    child_drop_start: NodePoint,
    child_drop_end: NodePoint,
    bus_left: NodePoint,
    bus_right: NodePoint,
    child_bus_y: f32,
    child_top_y: f32,
}

impl GpuiRoot {
    pub(crate) fn render_tree_symbol_scene(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tree_w = self.tree.tree_w;
        let tree_h = self.tree.tree_h;
        let theme = &self.theme;
        let palette = symbol_palette(self);
        let selected_id = self.explorer.selected_person_id.clone();
        let path_ids = self.tree.highlighted_path_ids.clone();
        let layout = self.visible_layout();

        let Some(layout_ref) = layout.as_ref() else {
            return div()
                .relative()
                .w(px(tree_w))
                .h(px(tree_h))
                .overflow_hidden()
                .bg(palette.background)
                .child(self.render_tree_empty_placeholder(tree_w, tree_h))
                .into_any_element();
        };

        let zoom_scale = self.tree.zoom.max(0.01);
        let symbol_radius = (SYMBOL_RADIUS_WORLD * zoom_scale).clamp(12.0, 40.0);
        let label_w = (118.0 * zoom_scale).clamp(86.0, 180.0);
        let label_gap = (8.0 * zoom_scale).clamp(5.0, 16.0);
        let name_text_px = (11.0 * zoom_scale).clamp(8.0, 18.0);
        let years_text_px = (10.0 * zoom_scale).clamp(7.0, 16.0);
        let show_labels = zoom_scale >= 0.48;
        let show_years = zoom_scale >= 0.62;

        let layout_for_canvas = layout.clone();
        let canvas_palette = palette;
        let canvas_selected = selected_id.clone();
        let canvas_path_ids = path_ids.clone();
        let pan_x = self.tree.pan_x;
        let pan_y = self.tree.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let zoom_value = self.tree.zoom;

        let mut scene = div()
            .id("tree-symbol-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .track_scroll(&self.scroll_handle)
            .bg(palette.background)
            .child(canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let Some(layout) = layout_for_canvas.as_ref() else {
                        return;
                    };
                    paint_symbol_chart_canvas(
                        layout,
                        canvas_palette,
                        canvas_selected.as_deref(),
                        &canvas_path_ids,
                        zoom_value,
                        pan_x,
                        pan_y,
                        half_w,
                        half_h,
                        f32::from(bounds.origin.x),
                        f32::from(bounds.origin.y),
                        window,
                    );
                },
            ))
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

        for (node_idx, node) in layout_ref.nodes.iter().enumerate() {
            let scene_center = self.world_to_scene(node.center);
            let sx = scene_center.x.round();
            let sy = scene_center.y.round();
            let hit_w = label_w.max(symbol_radius * 2.0 + 18.0);
            let extra_label_h = if show_labels {
                if show_years {
                    54.0 * zoom_scale
                } else {
                    36.0 * zoom_scale
                }
            } else {
                0.0
            };
            let hit_h = symbol_radius * 2.0 + label_gap + extra_label_h + 8.0;
            let pid = node.person_id.clone();
            let mut hit = div()
                .id(("tree_symbol_hit", node_idx))
                .absolute()
                .left(px(sx - hit_w * 0.5))
                .top(px(sy - symbol_radius - 6.0))
                .w(px(hit_w))
                .h(px(hit_h))
                .cursor_pointer()
                .hover(|hover| hover.bg(theme.tokens.colors.bg.hover.opacity(0.035)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.tree.drag_moved {
                        this.select_root_from_node(pid.clone(), cx);
                    }
                }));

            if show_labels {
                let is_selected = selected_id.as_deref() == Some(node.person_id.as_str());
                let is_on_path = path_ids.contains(&node.person_id);
                let text_color = if is_selected {
                    palette.selected
                } else if is_on_path {
                    palette.path
                } else {
                    palette.text
                };
                let label_lines = wrap_name_lines(&node.name);
                let mut label = div()
                    .absolute()
                    .left(px((hit_w - label_w) * 0.5))
                    .top(px(symbol_radius * 2.0 + label_gap))
                    .w(px(label_w))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .text_center();

                if let Some(first) = label_lines.first() {
                    label = label.child(
                        div()
                            .text_size(px(name_text_px))
                            .text_color(text_color)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(first.clone()),
                    );
                }
                if let Some(second) = label_lines.get(1) {
                    label = label.child(
                        div()
                            .text_size(px(name_text_px))
                            .text_color(text_color)
                            .child(second.clone()),
                    );
                }
                if show_years && let Some(years) = node.years_label.as_ref() {
                    label = label.child(
                        div()
                            .text_size(px(years_text_px))
                            .text_color(palette.muted_text)
                            .child(years.clone()),
                    );
                }
                hit = hit.child(label);
            }

            scene = scene.child(hit);
        }

        scene = scene.child(render_pedigree_legend(&self.lang, &palette, tree_h, theme.reduce_effects, theme));

        scene.into_any_element()
    }
}

fn paint_symbol_chart_canvas(
    layout: &GraphLayout,
    palette: SymbolPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
    zoom_value: f32,
    pan_x: f32,
    pan_y: f32,
    half_w: f32,
    half_h: f32,
    origin_x: f32,
    origin_y: f32,
    window: &mut Window,
) {
    let zoom_scale = zoom_value.max(0.01);
    let symbol_radius = (SYMBOL_RADIUS_WORLD * zoom_scale).clamp(12.0, 40.0);
    let line_width = (1.35 * zoom_scale.sqrt()).clamp(0.9, 3.0);
    let scene_x = |wx: f32| origin_x + half_w + pan_x + wx * zoom_value;
    let scene_y = |wy: f32| origin_y + half_h + pan_y + wy * zoom_value;

    let mut bracket_skip_edges = HashSet::new();
    for (ri, si, children) in &layout.family_brackets {
        bracket_skip_edges.insert((*ri, *si));
        bracket_skip_edges.insert((*si, *ri));
        for &ci in children {
            bracket_skip_edges.insert((*ri, ci));
            bracket_skip_edges.insert((ci, *ri));
            bracket_skip_edges.insert((*si, ci));
            bracket_skip_edges.insert((ci, *si));
        }
    }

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
        let color = match edge.role {
            EdgeRole::Parent | EdgeRole::Child => palette.connector,
            EdgeRole::Spouse => palette.spouse_connector,
            EdgeRole::Sibling => palette.sibling_connector,
        };
        let width = match edge.role {
            EdgeRole::Spouse => line_width * 1.18,
            EdgeRole::Sibling => line_width,
            EdgeRole::Parent | EdgeRole::Child => line_width,
        };
        let points = match edge.role {
            EdgeRole::Spouse => {
                let (start, end) =
                    symbol_horizontal_connector_points(from_center, to_center, symbol_radius);
                vec![start, end]
            }
            _ => edge_points(
                edge.role,
                from_center,
                to_center,
                symbol_radius,
                symbol_radius,
                symbol_radius,
                symbol_radius,
                false,
            ),
        };
        paint_polyline_points(window, &points, color, width);
    }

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
            .filter_map(|&idx| layout.nodes.get(idx))
            .collect();
        if child_nodes.is_empty() {
            continue;
        }

        let child_xs = child_nodes
            .iter()
            .map(|node| scene_x(node.center.x))
            .collect::<Vec<_>>();
        let child_y = child_nodes
            .first()
            .map(|node| scene_y(node.center.y))
            .unwrap_or(ry + 80.0 * zoom_scale);

        let geometry = symbol_family_bracket_geometry(
            NodePoint::new(rx, ry),
            NodePoint::new(sx, sy),
            &child_xs,
            child_y,
            symbol_radius,
            zoom_scale,
        );

        paint_polyline_points(
            window,
            &[geometry.couple_left, geometry.couple_right],
            palette.spouse_connector,
            line_width * 1.12,
        );
        paint_polyline_points(
            window,
            &[geometry.child_drop_start, geometry.child_drop_end],
            palette.connector,
            line_width,
        );
        paint_polyline_points(
            window,
            &[geometry.bus_left, geometry.bus_right],
            palette.connector,
            line_width,
        );
        for child_x in child_xs {
            paint_polyline_points(
                window,
                &[
                    NodePoint::new(child_x, geometry.child_bus_y),
                    NodePoint::new(child_x, geometry.child_top_y),
                ],
                palette.connector,
                line_width,
            );
        }
    }

    // Sibling groups without visible parents: horizontal bus + vertical stubs
    for group in &layout.sibling_groups {
        let group_nodes: Vec<&VisualNode> = group
            .iter()
            .filter_map(|&gi| layout.nodes.get(gi))
            .collect();
        if group_nodes.len() < 2 {
            continue;
        }
        let mut xs: Vec<f32> = group_nodes.iter().map(|n| scene_x(n.center.x)).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        let sibling_y = group_nodes
            .first()
            .map(|n| scene_y(n.center.y))
            .unwrap_or(0.0);
        let bus_y = sibling_y - symbol_radius * 1.2;
        let left_x = xs[0];
        let right_x = *xs.last().expect("xs is non-empty: populated from group_nodes in the same iteration");
        let mid_x = (left_x + right_x) * 0.5;
        let stem_len = symbol_radius * 0.9;

        paint_polyline_points(
            window,
            &[
                NodePoint::new(left_x, bus_y),
                NodePoint::new(right_x, bus_y),
            ],
            palette.sibling_connector,
            line_width,
        );
        paint_polyline_points(
            window,
            &[
                NodePoint::new(mid_x, bus_y),
                NodePoint::new(mid_x, bus_y - stem_len),
            ],
            palette.sibling_connector,
            line_width,
        );
        for &cx in &xs {
            paint_polyline_points(
                window,
                &[
                    NodePoint::new(cx, bus_y),
                    NodePoint::new(cx, sibling_y - symbol_radius),
                ],
                palette.sibling_connector,
                line_width,
            );
        }
    }

    for node in &layout.nodes {
        let center = NodePoint::new(scene_x(node.center.x), scene_y(node.center.y));
        let shape = symbol_shape_for(node);
        let polygon = symbol_polygon_points(center, symbol_radius, shape);
        let is_selected = selected_id == Some(node.person_id.as_str());
        let is_on_path = path_ids.contains(&node.person_id);
        let fill = if is_selected {
            palette.selected.opacity(0.18).into()
        } else if is_on_path {
            palette.path.opacity(0.14).into()
        } else if node.is_stub {
            palette.stub_fill.into()
        } else {
            palette.fill.into()
        };
        let stroke = if is_selected {
            palette.selected.into()
        } else if is_on_path {
            palette.path.into()
        } else {
            palette.stroke.into()
        };
        let stroke_width = if is_selected || is_on_path {
            line_width * 1.3
        } else {
            line_width
        };
        paint_polygon_points(window, &polygon, fill, Some((stroke, stroke_width)));

        if symbol_node_is_deceased(node) {
            let slash = [
                NodePoint::new(
                    center.x - symbol_radius * 0.82,
                    center.y + symbol_radius * 0.82,
                ),
                NodePoint::new(
                    center.x + symbol_radius * 0.82,
                    center.y - symbol_radius * 0.82,
                ),
            ];
            paint_polyline_points(window, &slash, palette.deceased, line_width * 1.25);
        }

        if matches!(node.role, NodeRole::Root) {
            paint_proband_arrow(window, center, symbol_radius, palette.proband, line_width);
        }
    }
}

fn symbol_palette(root: &GpuiRoot) -> SymbolPalette {
    let theme = &root.theme;
    SymbolPalette {
        background: theme.tokens.colors.bg.app,
        fill: theme.tokens.colors.bg.elevated.opacity(0.96),
        stub_fill: theme.tokens.colors.bg.panel_muted.opacity(0.94),
        stroke: theme.tokens.colors.border.strong,
        selected: theme.tokens.colors.accent.default,
        path: theme.tokens.colors.status.warning,
        text: theme.tokens.colors.text.primary,
        muted_text: theme.tokens.colors.text.muted,
        connector: theme.tokens.colors.text.muted.into(),
        spouse_connector: theme.tokens.colors.border.strong.into(),
        sibling_connector: theme.tokens.colors.tech.code_inline.into(),
        deceased: theme.tokens.colors.text.secondary.into(),
        proband: theme.tokens.colors.accent.default.into(),
    }
}

fn symbol_horizontal_connector_points(
    from_center: NodePoint,
    to_center: NodePoint,
    radius: f32,
) -> (NodePoint, NodePoint) {
    let couple_y = (from_center.y + to_center.y) * 0.5;
    if from_center.x <= to_center.x {
        (
            NodePoint::new(from_center.x + radius, couple_y),
            NodePoint::new(to_center.x - radius, couple_y),
        )
    } else {
        (
            NodePoint::new(from_center.x - radius, couple_y),
            NodePoint::new(to_center.x + radius, couple_y),
        )
    }
}

fn symbol_family_bracket_geometry(
    left_parent_center: NodePoint,
    right_parent_center: NodePoint,
    child_xs: &[f32],
    child_center_y: f32,
    symbol_radius: f32,
    zoom_scale: f32,
) -> SymbolFamilyBracketGeometry {
    let (couple_left, couple_right) =
        symbol_horizontal_connector_points(left_parent_center, right_parent_center, symbol_radius);
    let couple_y = couple_left.y;
    let child_top_y = child_center_y - symbol_radius;
    let gap = (child_top_y - couple_y).max(24.0 * zoom_scale);
    let child_bus_y = child_top_y - gap * 0.28;
    let mid_x = (left_parent_center.x + right_parent_center.x) * 0.5;
    let left_x = child_xs.iter().copied().fold(f32::INFINITY, f32::min);
    let right_x = child_xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);

    // Bus must always span from min(children, mid_x) to max(children, mid_x)
    // so the vertical drop always lands on the horizontal bus.
    let bus_left_x = left_x.min(mid_x);
    let bus_right_x = right_x.max(mid_x);

    SymbolFamilyBracketGeometry {
        couple_left,
        couple_right,
        child_drop_start: NodePoint::new(mid_x, couple_y),
        child_drop_end: NodePoint::new(mid_x, child_bus_y),
        bus_left: NodePoint::new(bus_left_x, child_bus_y),
        bus_right: NodePoint::new(bus_right_x, child_bus_y),
        child_bus_y,
        child_top_y,
    }
}

fn symbol_shape_for(node: &VisualNode) -> PedigreeSymbolShape {
    match gender_tone(node.gender.as_deref()) {
        Some(super::tree_types::GenderTone::Male) => PedigreeSymbolShape::Square,
        Some(super::tree_types::GenderTone::Female) => PedigreeSymbolShape::Circle,
        _ => PedigreeSymbolShape::Diamond,
    }
}

fn symbol_node_is_deceased(node: &VisualNode) -> bool {
    node.years_label
        .as_deref()
        .and_then(|label| label.rsplit_once('-'))
        .map(|(_, tail)| {
            let tail = tail.trim();
            !tail.is_empty() && tail != "…" && tail != "..."
        })
        .unwrap_or(false)
}

fn symbol_polygon_points(
    center: NodePoint,
    radius: f32,
    shape: PedigreeSymbolShape,
) -> Vec<NodePoint> {
    match shape {
        PedigreeSymbolShape::Square => vec![
            NodePoint::new(center.x - radius, center.y - radius),
            NodePoint::new(center.x + radius, center.y - radius),
            NodePoint::new(center.x + radius, center.y + radius),
            NodePoint::new(center.x - radius, center.y + radius),
        ],
        PedigreeSymbolShape::Diamond => vec![
            NodePoint::new(center.x, center.y - radius * 1.06),
            NodePoint::new(center.x + radius * 1.06, center.y),
            NodePoint::new(center.x, center.y + radius * 1.06),
            NodePoint::new(center.x - radius * 1.06, center.y),
        ],
        PedigreeSymbolShape::Circle => {
            let steps = 24usize;
            let mut points = Vec::with_capacity(steps);
            for step in 0..steps {
                let t = step as f32 / steps as f32;
                let angle = std::f32::consts::TAU * t;
                points.push(NodePoint::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                ));
            }
            points
        }
    }
}

fn paint_proband_arrow(
    window: &mut Window,
    center: NodePoint,
    radius: f32,
    color: gpui::Rgba,
    width: f32,
) {
    let shaft = [
        NodePoint::new(center.x - radius * 2.0, center.y + radius * 0.15),
        NodePoint::new(center.x - radius * 0.92, center.y + radius * 0.15),
    ];
    paint_polyline_points(window, &shaft, color, width);
    let arrow_head = vec![
        NodePoint::new(center.x - radius * 0.92, center.y + radius * 0.15),
        NodePoint::new(center.x - radius * 1.3, center.y - radius * 0.10),
        NodePoint::new(center.x - radius * 1.3, center.y + radius * 0.40),
    ];
    paint_polygon_points(window, &arrow_head, color, Some((color, width.max(0.8))));
}

fn paint_polygon_points(
    window: &mut Window,
    points: &[NodePoint],
    fill: gpui::Rgba,
    stroke: Option<(gpui::Rgba, f32)>,
) {
    if points.len() < 3 {
        return;
    }

    let mut fill_builder = PathBuilder::fill();
    for (index, point_value) in points.iter().copied().enumerate() {
        let canvas_point = point(px(point_value.x), px(point_value.y));
        if index == 0 {
            fill_builder.move_to(canvas_point);
        } else {
            fill_builder.line_to(canvas_point);
        }
    }
    fill_builder.close();
    if let Ok(path) = fill_builder.build() {
        window.paint_path(path, fill);
    }

    if let Some((stroke_color, stroke_width)) = stroke {
        let mut stroke_builder = PathBuilder::stroke(px(stroke_width.max(0.4)));
        for (index, point_value) in points.iter().copied().enumerate() {
            let canvas_point = point(px(point_value.x), px(point_value.y));
            if index == 0 {
                stroke_builder.move_to(canvas_point);
            } else {
                stroke_builder.line_to(canvas_point);
            }
        }
        stroke_builder.close();
        if let Ok(path) = stroke_builder.build() {
            window.paint_path(path, stroke_color);
        }
    }
}

fn render_pedigree_legend(
    lang: &crate::gui::i18n::Lang,
    palette: &SymbolPalette,
    _tree_h: f32,
    reduce_effects: bool,
    theme: &crate::gui::theme::AppTheme,
) -> gpui::AnyElement {
    use gpui::FontWeight;

    const ENTRIES: &[LegendEntry] = &[
        LegendEntry { symbol: "□", label_es: "Hombre",         label_en: "Male" },
        LegendEntry { symbol: "○", label_es: "Mujer",          label_en: "Female" },
        LegendEntry { symbol: "◇", label_es: "Género desconocido", label_en: "Unknown gender" },
        LegendEntry { symbol: "∕", label_es: "Fallecido/a",    label_en: "Deceased" },
        LegendEntry { symbol: "→", label_es: "Caso índice",    label_en: "Proband" },
    ];

    let is_es = *lang == crate::gui::i18n::Lang::Es;
    let title = if is_es { "Leyenda" } else { "Legend" };
    let bg: gpui::Hsla = palette.background.opacity(0.88);
    let border: gpui::Rgba = palette.stroke.into();
    let text: gpui::Hsla = palette.text;
    let muted: gpui::Hsla = palette.muted_text;
    let sym_color: gpui::Hsla = palette.stroke;

    let mut rows = div()
        .flex()
        .flex_col()
        .gap_1();

    for entry in ENTRIES {
        let label = if is_es { entry.label_es } else { entry.label_en };
        rows = rows.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .w(px(16.0))
                        .text_size(px(13.0))
                        .text_color(sym_color)
                        .font_weight(FontWeight::BOLD)
                        .child(entry.symbol),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(muted)
                        .child(label),
                ),
        );
    }

    div()
        .absolute()
        .right(px(16.0))
        .bottom(px(40.0))
        .px_3()
        .py_2()
        .rounded(theme.corner(7.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .when(!reduce_effects, |d| d.shadow_sm())
        .child(
            div()
                .text_size(px(11.0))
                .text_color(text)
                .font_weight(FontWeight::SEMIBOLD)
                .mb_1()
                .child(title),
        )
        .child(rows)
        .into_any_element()
}

fn paint_polyline_points(window: &mut Window, points: &[NodePoint], color: gpui::Rgba, width: f32) {
    if points.len() < 2 {
        return;
    }
    let mut builder = PathBuilder::stroke(px(width.max(0.4)));
    for (index, point_value) in points.iter().copied().enumerate() {
        let canvas_point = point(px(point_value.x), px(point_value.y));
        if index == 0 {
            builder.move_to(canvas_point);
        } else {
            builder.line_to(canvas_point);
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_node(gender: Option<&str>, years_label: Option<&str>) -> VisualNode {
        VisualNode {
            person_id: "p".to_string(),
            name: "Person".to_string(),
            center: NodePoint::new(0.0, 0.0),
            role: NodeRole::Ancestor,
            is_stub: false,
            gender: gender.map(str::to_string),
            has_portrait: false,
            portrait_url: None,
            years_label: years_label.map(str::to_string),
            has_parents: false,
            has_children: false,
            has_spouse: false,
        }
    }

    #[test]
    fn symbol_shape_matches_standard_gender_symbols() {
        assert!(matches!(
            symbol_shape_for(&test_node(Some("M"), None)),
            PedigreeSymbolShape::Square
        ));
        assert!(matches!(
            symbol_shape_for(&test_node(Some("male"), None)),
            PedigreeSymbolShape::Square
        ));
        assert!(matches!(
            symbol_shape_for(&test_node(Some("F"), None)),
            PedigreeSymbolShape::Circle
        ));
        assert!(matches!(
            symbol_shape_for(&test_node(Some("female"), None)),
            PedigreeSymbolShape::Circle
        ));
        assert!(matches!(
            symbol_shape_for(&test_node(None, None)),
            PedigreeSymbolShape::Diamond
        ));
    }

    #[test]
    fn deceased_detection_uses_known_death_half_of_year_span() {
        assert!(symbol_node_is_deceased(&test_node(
            Some("F"),
            Some("1900-1950")
        )));
        assert!(symbol_node_is_deceased(&test_node(
            Some("F"),
            Some("…-1950")
        )));
        assert!(!symbol_node_is_deceased(&test_node(
            Some("F"),
            Some("1900-…")
        )));
    }

    #[test]
    fn family_bracket_keeps_couple_line_horizontal_at_symbol_midpoint() {
        let geometry = symbol_family_bracket_geometry(
            NodePoint::new(-40.0, -120.0),
            NodePoint::new(40.0, -120.0),
            &[0.0],
            0.0,
            20.0,
            1.0,
        );

        assert_eq!(geometry.couple_left.y, -120.0);
        assert_eq!(geometry.couple_right.y, -120.0);
        assert_eq!(geometry.child_drop_start.y, -120.0);
        assert!(geometry.child_bus_y > geometry.child_drop_start.y);
        assert!(geometry.child_top_y > geometry.child_bus_y);
    }
}
