use std::f32::consts::PI;

use familybook::db::tree::PedigreeTree;
use gpui::{Context, PathBuilder, Window, canvas, div, point, prelude::*, px};

use super::tree_helpers::{display_name, person_year_span, wrap_name_lines};
use super::tree_types::NodePoint;
use crate::gui::{GpuiRoot, theme::ThemeMode};

const FAN_MARGIN_RAD: f32 = 0.02;
const FAN_CORE_RADIUS: f32 = 48.0;
const FAN_RING_GAP: f32 = 3.0;

#[derive(Debug, Clone)]
struct FanChartGeometry {
    origin: NodePoint,
    core_radius: f32,
    outer_radius: f32,
    left_angle: f32,
    right_angle: f32,
    ancestor_rings: u32,
    root_person_id: String,
    root_name: String,
    root_years: Option<String>,
    sectors: Vec<FanSectorGeometry>,
}

#[derive(Debug, Clone)]
struct FanSectorGeometry {
    person_id: String,
    slot: u32,
    branch_bucket: usize,
    name: String,
    years_label: Option<String>,
    start_angle: f32,
    end_angle: f32,
    mid_angle: f32,
    angle_span: f32,
    inner_radius: f32,
    outer_radius: f32,
    label_radius: f32,
    label_anchor: NodePoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FanLabelDensity {
    Hidden,
    Initials,
    Compact,
    Full,
}

#[derive(Debug, Clone, Copy)]
struct FanLabelMetrics {
    density: FanLabelDensity,
    width: f32,
    height: f32,
}

impl GpuiRoot {
    pub(crate) fn render_tree_fan_scene(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let mode = theme.mode;
        let fan_background = match mode {
            ThemeMode::Dark => theme.tokens.colors.bg.app,
            ThemeMode::Light => theme.tokens.colors.bg.surface,
            ThemeMode::Win95 => theme.tokens.colors.bg.panel_muted,
        };
        let tree_w = self.tree.tree_w;
        let tree_h = self.tree.tree_h;

        let Some(pedigree) = self.tree.pedigree.as_deref() else {
            return div()
                .relative()
                .w(px(tree_w))
                .h(px(tree_h))
                .overflow_hidden()
                .bg(fan_background)
                .child(self.render_tree_empty_placeholder(tree_w, tree_h))
                .into_any_element();
        };

        let geometry = build_fan_chart_geometry(pedigree);
        let geometry_for_canvas = geometry.clone();
        let zoom_value = self.tree.zoom;
        let pan_x = self.tree.pan_x;
        let pan_y = self.tree.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let selected_id = self.explorer.selected_person_id.clone();
        let path_ids = self.tree.highlighted_path_ids.clone();
        let selected_id_for_canvas = selected_id.clone();
        let path_ids_for_canvas = path_ids.clone();
        let branch_fill_alpha = match mode {
            ThemeMode::Dark => 0.26,
            ThemeMode::Light => 0.18,
            ThemeMode::Win95 => 0.24,
        };
        let branch_bg_alpha = match mode {
            ThemeMode::Dark => 0.12,
            ThemeMode::Light => 0.08,
            ThemeMode::Win95 => 0.14,
        };
        let root_fill_alpha = match mode {
            ThemeMode::Dark => 0.26,
            ThemeMode::Light => 0.16,
            ThemeMode::Win95 => 0.22,
        };
        let grid_color: gpui::Rgba = theme
            .tokens
            .colors
            .border
            .muted
            .opacity(match mode {
                ThemeMode::Dark => 0.92,
                ThemeMode::Light => 0.78,
                ThemeMode::Win95 => 0.88,
            })
            .into();
        let selected_fill: gpui::Rgba = theme.tokens.colors.bg.selected.into();
        let selected_border: gpui::Rgba = theme.tokens.colors.accent.default.into();
        let primary_text = theme.tokens.colors.text.primary;
        let muted_text = theme.tokens.colors.text.muted;
        let path_text = theme.tokens.colors.status.warning;
        let path_fill: gpui::Rgba = theme
            .tokens
            .colors
            .status
            .warning
            .opacity(match mode {
                ThemeMode::Dark => 0.32,
                ThemeMode::Light => 0.20,
                ThemeMode::Win95 => 0.26,
            })
            .into();
        let path_stroke: gpui::Rgba = theme.tokens.colors.status.warning.into();
        let root_base_fill: gpui::Rgba = theme
            .tokens
            .colors
            .accent
            .default
            .opacity(root_fill_alpha)
            .into();
        let root_base_stroke: gpui::Rgba = theme
            .tokens
            .colors
            .accent
            .default
            .opacity(match mode {
                ThemeMode::Dark => 0.86,
                ThemeMode::Light => 0.72,
                ThemeMode::Win95 => 0.92,
            })
            .into();
        let branch_fills: [gpui::Rgba; 4] = [
            theme.tokens.colors.status.info.opacity(branch_fill_alpha).into(),
            theme.tokens.colors.status.success.opacity(branch_fill_alpha).into(),
            theme.tokens.colors.status.error.opacity(branch_fill_alpha).into(),
            theme.tokens.colors.status.warning.opacity(branch_fill_alpha).into(),
        ];
        let branch_backgrounds: [gpui::Rgba; 4] = [
            theme.tokens.colors.status.info.opacity(branch_bg_alpha).into(),
            theme
                .tokens
                .colors
                .status
                .success
                .opacity(branch_bg_alpha)
                .into(),
            theme.tokens.colors.status.error.opacity(branch_bg_alpha).into(),
            theme
                .tokens
                .colors
                .status
                .warning
                .opacity(branch_bg_alpha)
                .into(),
        ];
        let branch_strokes: [gpui::Rgba; 4] = [
            theme.tokens.colors.status.info.into(),
            theme.tokens.colors.status.success.into(),
            theme.tokens.colors.status.error.into(),
            theme.tokens.colors.status.warning.into(),
        ];
        let root_card_bg = theme.tokens.colors.bg.elevated.opacity(match mode {
            ThemeMode::Dark => 0.94,
            ThemeMode::Light => 0.97,
            ThemeMode::Win95 => 0.98,
        });
        let label_bg = theme.tokens.colors.bg.elevated.opacity(match mode {
            ThemeMode::Dark => 0.95,
            ThemeMode::Light => 0.97,
            ThemeMode::Win95 => 0.99,
        });
        let selected_label_bg = theme.tokens.colors.bg.selected.opacity(match mode {
            ThemeMode::Dark => 0.56,
            ThemeMode::Light => 0.26,
            ThemeMode::Win95 => 0.44,
        });
        let path_label_bg = theme.tokens.colors.status.warning.opacity(match mode {
            ThemeMode::Dark => 0.30,
            ThemeMode::Light => 0.18,
            ThemeMode::Win95 => 0.24,
        });
        let branch_label_borders = [
            theme.tokens.colors.status.info.opacity(match mode {
                ThemeMode::Dark => 0.92,
                ThemeMode::Light => 0.72,
                ThemeMode::Win95 => 0.94,
            }),
            theme.tokens.colors.status.success.opacity(match mode {
                ThemeMode::Dark => 0.92,
                ThemeMode::Light => 0.72,
                ThemeMode::Win95 => 0.94,
            }),
            theme.tokens.colors.status.error.opacity(match mode {
                ThemeMode::Dark => 0.92,
                ThemeMode::Light => 0.72,
                ThemeMode::Win95 => 0.94,
            }),
            theme.tokens.colors.status.warning.opacity(match mode {
                ThemeMode::Dark => 0.92,
                ThemeMode::Light => 0.72,
                ThemeMode::Win95 => 0.94,
            }),
        ];

        let fan_canvas = canvas(
            move |_, _, _| {},
            move |bounds, _, window: &mut Window, _| {
                let origin_x = f32::from(bounds.origin.x);
                let origin_y = f32::from(bounds.origin.y);
                let scene_x = |wx: f32| origin_x + half_w + pan_x + wx * zoom_value;
                let scene_y = |wy: f32| origin_y + half_h + pan_y + wy * zoom_value;
                let center = NodePoint::new(
                    scene_x(geometry_for_canvas.origin.x),
                    scene_y(geometry_for_canvas.origin.y),
                );

                let root_radius_px = geometry_for_canvas.core_radius * zoom_value;
                let root_is_selected = geometry_for_canvas.root_person_id.as_str()
                    == selected_id_for_canvas.as_deref().unwrap_or_default();
                let root_is_path = path_ids_for_canvas.contains(&geometry_for_canvas.root_person_id);
                let root_fill = if root_is_selected {
                    selected_fill
                } else if root_is_path {
                    path_fill
                } else {
                    root_base_fill
                };
                let root_stroke = if root_is_selected {
                    selected_border
                } else if root_is_path {
                    path_stroke
                } else {
                    root_base_stroke
                };
                paint_sector(
                    window,
                    center,
                    0.0,
                    root_radius_px,
                    geometry_for_canvas.left_angle,
                    geometry_for_canvas.right_angle,
                    root_fill,
                    Some(root_stroke),
                    (1.15 * zoom_value.sqrt()).clamp(0.9, 2.4),
                );
                for ring in 1..=geometry_for_canvas.ancestor_rings {
                    let inner_radius = fan_ring_inner(&geometry_for_canvas, ring) * zoom_value;
                    let outer_radius = fan_ring_outer(&geometry_for_canvas, ring) * zoom_value;
                    let total_slots = 1_u32 << ring;
                    for slot_index in 0..total_slots {
                        let branch_bucket = branch_bucket_for_slot(slot_index, total_slots);
                        let branch_index = branch_bucket.min(3);
                        let start_angle = angle_for_slot_boundary(
                            slot_index,
                            total_slots,
                            geometry_for_canvas.left_angle,
                            geometry_for_canvas.right_angle,
                        );
                        let end_angle = angle_for_slot_boundary(
                            slot_index + 1,
                            total_slots,
                            geometry_for_canvas.left_angle,
                            geometry_for_canvas.right_angle,
                        );
                        paint_sector(
                            window,
                            center,
                            inner_radius,
                            outer_radius,
                            start_angle,
                            end_angle,
                            branch_backgrounds[branch_index],
                            Some(with_alpha(branch_strokes[branch_index], 0.42)),
                            (0.75 * zoom_value.sqrt()).clamp(0.55, 1.15),
                        );
                    }
                }

                for sector in &geometry_for_canvas.sectors {
                    let is_selected = selected_id_for_canvas
                        .as_deref()
                        .is_some_and(|selected| selected == sector.person_id.as_str());
                    let is_path = path_ids_for_canvas.contains(&sector.person_id);
                    let branch_index = sector.branch_bucket.min(3);
                    let fill_color = if is_selected {
                        selected_fill
                    } else if is_path {
                        path_fill
                    } else {
                        branch_fills[branch_index]
                    };
                    let stroke_color = if is_selected {
                        selected_border
                    } else if is_path {
                        path_stroke
                    } else {
                        branch_strokes[branch_index]
                    };
                    paint_sector(
                        window,
                        center,
                        sector.inner_radius * zoom_value,
                        sector.outer_radius * zoom_value,
                        sector.start_angle,
                        sector.end_angle,
                        fill_color,
                        Some(stroke_color),
                        (0.9 * zoom_value.sqrt()).clamp(0.75, 1.8),
                    );
                }

                for ring in 1..=geometry_for_canvas.ancestor_rings {
                    let total_slots = 1_u32 << ring;
                    let inner_radius = fan_ring_inner(&geometry_for_canvas, ring) * zoom_value;
                    let outer_radius = fan_ring_outer(&geometry_for_canvas, ring) * zoom_value;
                    for boundary in 0..=total_slots {
                        let angle = angle_for_slot_boundary(
                            boundary,
                            total_slots,
                            geometry_for_canvas.left_angle,
                            geometry_for_canvas.right_angle,
                        );
                        let start = polar_point(center, inner_radius, angle);
                        let end = polar_point(center, outer_radius, angle);
                        paint_line(
                            window,
                            start,
                            end,
                            with_alpha(grid_color, 0.42),
                            (0.65 * zoom_value.sqrt()).clamp(0.55, 1.05),
                        );
                    }
                }
            },
        );

        let root_center = self.world_to_scene(geometry.origin);
        let root_radius_px = geometry.core_radius * zoom_value;
        let (root_width, root_height, root_bottom_gap) = fan_root_card_frame(root_radius_px);
        let root_name_lines = wrap_name_lines(&geometry.root_name);
        let root_name_px = (root_height * 0.24).clamp(8.8, 14.5);
        let root_year_px = (root_height * 0.18).clamp(7.0, 11.0);
        let show_root_second_line = root_height >= 42.0 && root_width >= 92.0 && zoom_value >= 0.66;
        let show_root_years = root_height >= 54.0 && root_width >= 96.0 && zoom_value >= 0.74;
        let root_is_selected = selected_id
            .as_deref()
            .is_some_and(|selected| selected == geometry.root_person_id.as_str());
        let root_is_path = path_ids.contains(&geometry.root_person_id);
        let root_card_border = if root_is_selected {
            theme.tokens.colors.accent.default
        } else if root_is_path {
            theme.tokens.colors.status.warning
        } else {
            theme.tokens.colors.border.default
        };
        let mut scene = div()
            .id("tree-fan-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .track_scroll(&self.scroll_handle)
            .bg(fan_background)
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .child(fan_canvas),
            )
            .on_scroll_wheel(cx.listener(Self::on_tree_scroll))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_down(gpui::MouseButton::Middle, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_down(gpui::MouseButton::Right, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_move(cx.listener(Self::on_tree_mouse_move))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(gpui::MouseButton::Middle, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(gpui::MouseButton::Right, cx.listener(Self::on_tree_mouse_up))
            .child(
                div()
                    .id("tree_fan_root")
                    .absolute()
                    .left(px(root_center.x - root_width * 0.5))
                    .top(px(root_center.y - root_height - root_bottom_gap))
                    .w(px(root_width))
                    .h(px(root_height))
                    .rounded_full()
                    .border_1()
                    .border_color(root_card_border)
                    .bg(root_card_bg)
                    .shadow_sm()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .px_2()
                    .text_center()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.tree.drag_moved {
                            let root = this.explorer.root_person_id.clone();
                            if !root.is_empty() {
                                this.select_root_from_node(root, cx);
                            }
                        }
                    }))
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .truncate()
                            .text_size(px(root_name_px))
                            .text_color(primary_text)
                            .text_center()
                            .child(root_name_lines.first().cloned().unwrap_or_default()),
                    )
                    .when(root_name_lines.len() > 1 && show_root_second_line, |this| {
                        this.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .truncate()
                                .text_size(px(root_name_px))
                                .text_color(primary_text)
                                .text_center()
                                .child(root_name_lines.get(1).cloned().unwrap_or_default()),
                        )
                    })
                    .when(geometry.root_years.is_some() && show_root_years, |this| {
                        this.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .truncate()
                                .text_size(px(root_year_px))
                                .text_color(muted_text)
                                .text_center()
                                .child(geometry.root_years.clone().unwrap_or_default()),
                        )
                    }),
            );

        if self.tree.hand_tool_enabled {
            scene = scene.cursor_move();
        }

        for sector in &geometry.sectors {
            let Some(metrics) = fan_label_metrics(sector, zoom_value) else {
                continue;
            };
            let scene_anchor = self.world_to_scene(sector.label_anchor);
            let density = metrics.density;

            let is_selected = selected_id
                .as_deref()
                .is_some_and(|selected| selected == sector.person_id.as_str());
            let is_path = path_ids.contains(&sector.person_id);
            let branch_index = sector.branch_bucket.min(3);
            let label_width = metrics.width;
            let label_height = metrics.height;
            let name_px = match density {
                FanLabelDensity::Initials => (8.4 * zoom_value).clamp(7.5, 10.5),
                FanLabelDensity::Compact => (8.8 * zoom_value).clamp(7.4, 11.2),
                FanLabelDensity::Full => (9.8 * zoom_value).clamp(7.8, 12.5),
                FanLabelDensity::Hidden => continue,
            };
            let year_px = (8.5 * zoom_value).clamp(7.0, 10.8);
            let name_lines = wrap_name_lines(&sector.name);
            let pid = sector.person_id.clone();
            let label_text = if is_selected {
                theme.tokens.colors.accent.default
            } else if is_path {
                path_text
            } else {
                primary_text
            };
            let label_border = if is_selected {
                theme.tokens.colors.accent.default
            } else if is_path {
                theme.tokens.colors.status.warning
            } else {
                branch_label_borders[branch_index]
            };
            let fill = if is_selected {
                selected_label_bg
            } else if is_path {
                path_label_bg
            } else {
                label_bg
            };

            let mut label = div()
                .id(("tree_fan_label", sector.slot as usize))
                .absolute()
                .left(px(scene_anchor.x - label_width * 0.5))
                .top(px(scene_anchor.y - label_height * 0.5))
                .w(px(label_width))
                .h(px(label_height))
                .px_1()
                .py_0p5()
                .overflow_hidden()
                .rounded(px((label_height * 0.34).clamp(5.0, 11.0)))
                .border_1()
                .border_color(label_border)
                .bg(fill)
                .shadow_sm()
                .cursor_pointer()
                .hover(|this| this.opacity(0.88))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.tree.drag_moved {
                        this.select_root_from_node(pid.clone(), cx);
                    }
                }));

            label = match density {
                FanLabelDensity::Initials => label.child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .truncate()
                        .text_size(px(name_px))
                        .text_color(label_text)
                        .text_center()
                        .child(initials_for_label(&sector.name)),
                ),
                FanLabelDensity::Compact => label.child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .truncate()
                        .text_size(px(name_px))
                        .text_color(label_text)
                        .text_center()
                        .child(name_lines.first().cloned().unwrap_or_default()),
                ),
                FanLabelDensity::Full => {
                    let mut block = label.child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .truncate()
                            .text_size(px(name_px))
                            .text_color(label_text)
                            .text_center()
                            .child(name_lines.first().cloned().unwrap_or_default()),
                    );
                    if let Some(second_line) = name_lines.get(1) {
                        block = block.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .truncate()
                                .text_size(px(name_px))
                                .text_color(label_text)
                                .text_center()
                                .child(second_line.clone()),
                        );
                    }
                    if let Some(years) = &sector.years_label {
                        block = block.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .truncate()
                                .text_size(px(year_px))
                                .text_color(muted_text)
                                .text_center()
                                .child(years.clone()),
                        );
                    }
                    block
                }
                FanLabelDensity::Hidden => label,
            };

            scene = scene.child(label);
        }

        scene.into_any_element()
    }
}

fn build_fan_chart_geometry(pedigree: &PedigreeTree) -> FanChartGeometry {
    let ancestor_rings = pedigree.generations.saturating_sub(1);
    let outer_radius = 250.0 + ancestor_rings as f32 * 40.0;
    let origin = NodePoint::new(0.0, outer_radius * 0.84);
    let left_angle = PI - FAN_MARGIN_RAD;
    let right_angle = FAN_MARGIN_RAD;
    let ring_step = if ancestor_rings == 0 {
        0.0
    } else {
        (outer_radius - FAN_CORE_RADIUS - FAN_RING_GAP) / ancestor_rings as f32
    };

    let sectors = pedigree
        .levels
        .iter()
        .filter(|level| level.generation > 0)
        .flat_map(|level| {
            let total_slots = 1_u32 << level.generation;
            let slot_base = 1_u32 << level.generation;
            level.nodes.iter().map(move |node| {
                let slot_index = node.slot.saturating_sub(slot_base).min(total_slots - 1);
                let start_angle =
                    angle_for_slot_boundary(slot_index, total_slots, left_angle, right_angle);
                let end_angle =
                    angle_for_slot_boundary(slot_index + 1, total_slots, left_angle, right_angle);
                let inner_radius =
                    FAN_CORE_RADIUS + FAN_RING_GAP + (level.generation - 1) as f32 * ring_step;
                let outer_radius =
                    FAN_CORE_RADIUS + FAN_RING_GAP + level.generation as f32 * ring_step;
                let label_radius = inner_radius + (outer_radius - inner_radius) * 0.5;
                let mid_angle = (start_angle + end_angle) * 0.5;
                let branch_bucket = branch_bucket_for_slot(slot_index, total_slots);

                FanSectorGeometry {
                    person_id: node.person_id.clone(),
                    slot: node.slot,
                    branch_bucket,
                    name: display_name(&node.person),
                    years_label: person_year_span(&node.person),
                    start_angle,
                    end_angle,
                    mid_angle,
                    angle_span: start_angle - end_angle,
                    inner_radius,
                    outer_radius,
                    label_radius,
                    label_anchor: polar_point(origin, label_radius, mid_angle),
                }
            })
        })
        .collect();

    FanChartGeometry {
        origin,
        core_radius: FAN_CORE_RADIUS,
        outer_radius,
        left_angle,
        right_angle,
        ancestor_rings,
        root_person_id: pedigree.root.person_id.clone(),
        root_name: display_name(&pedigree.root),
        root_years: person_year_span(&pedigree.root),
        sectors,
    }
}

fn fan_ring_inner(geometry: &FanChartGeometry, ring: u32) -> f32 {
    if ring == 0 || geometry.ancestor_rings == 0 {
        geometry.core_radius
    } else {
        let ring_step =
            (geometry.outer_radius - geometry.core_radius - FAN_RING_GAP) / geometry.ancestor_rings as f32;
        geometry.core_radius + FAN_RING_GAP + (ring - 1) as f32 * ring_step
    }
}

fn fan_ring_outer(geometry: &FanChartGeometry, ring: u32) -> f32 {
    if ring == 0 || geometry.ancestor_rings == 0 {
        geometry.core_radius
    } else {
        let ring_step =
            (geometry.outer_radius - geometry.core_radius - FAN_RING_GAP) / geometry.ancestor_rings as f32;
        geometry.core_radius + FAN_RING_GAP + ring as f32 * ring_step
    }
}

fn angle_for_slot_boundary(boundary: u32, total_slots: u32, left_angle: f32, right_angle: f32) -> f32 {
    if total_slots == 0 {
        return left_angle;
    }
    let clamped = boundary.min(total_slots);
    let span = left_angle - right_angle;
    left_angle - span * (clamped as f32 / total_slots as f32)
}

fn polar_point(center: NodePoint, radius: f32, angle: f32) -> NodePoint {
    NodePoint::new(
        center.x + angle.cos() * radius,
        center.y - angle.sin() * radius,
    )
}

fn branch_bucket_for_slot(slot_index: u32, total_slots: u32) -> usize {
    if total_slots <= 1 {
        0
    } else if total_slots == 2 {
        if slot_index == 0 { 0 } else { 3 }
    } else {
        ((slot_index * 4) / total_slots).min(3) as usize
    }
}

fn fan_label_metrics(sector: &FanSectorGeometry, zoom_value: f32) -> Option<FanLabelMetrics> {
    let band_height = (sector.outer_radius - sector.inner_radius).max(0.0) * zoom_value;
    if band_height < 12.0 {
        return None;
    }

    let horizontal_span = fan_horizontal_span(sector, sector.label_radius * zoom_value);
    let safe_width = (horizontal_span - (band_height * 0.34).clamp(7.0, 18.0)).max(0.0);
    let density = fan_label_density_by_box(safe_width, band_height);
    if density == FanLabelDensity::Hidden {
        return None;
    }

    let width = match density {
        FanLabelDensity::Initials => safe_width.clamp(16.0, 24.0),
        FanLabelDensity::Compact => (safe_width * 0.88).clamp(36.0, 88.0),
        FanLabelDensity::Full => (safe_width * 0.84).clamp(68.0, 126.0),
        FanLabelDensity::Hidden => return None,
    };
    let height = match density {
        FanLabelDensity::Initials => (band_height * 0.42).clamp(14.0, 20.0),
        FanLabelDensity::Compact => (band_height * 0.58).clamp(18.0, 28.0),
        FanLabelDensity::Full => (band_height * 0.72).clamp(24.0, 38.0),
        FanLabelDensity::Hidden => return None,
    };

    Some(FanLabelMetrics {
        density,
        width,
        height,
    })
}

fn fan_label_density_by_box(horizontal_span_px: f32, band_height_px: f32) -> FanLabelDensity {
    if horizontal_span_px < 18.0 || band_height_px < 12.0 {
        FanLabelDensity::Hidden
    } else if horizontal_span_px < 38.0 || band_height_px < 18.0 {
        FanLabelDensity::Initials
    } else if horizontal_span_px < 84.0 || band_height_px < 24.0 {
        FanLabelDensity::Compact
    } else {
        FanLabelDensity::Full
    }
}

fn fan_horizontal_span(sector: &FanSectorGeometry, radius: f32) -> f32 {
    if radius <= 0.0 {
        return 0.0;
    }
    2.0 * radius * (sector.angle_span.abs() * 0.5).sin() * sector.mid_angle.sin().abs()
}

fn fan_root_card_frame(root_radius_px: f32) -> (f32, f32, f32) {
    let width = (root_radius_px * 1.9).clamp(72.0, 164.0);
    let height = (root_radius_px * 1.18).clamp(28.0, 72.0);
    let bottom_gap = (root_radius_px * 0.12).clamp(3.0, 9.0);
    (width, height, bottom_gap)
}

fn with_alpha(mut color: gpui::Rgba, alpha: f32) -> gpui::Rgba {
    color.a = alpha.clamp(0.0, 1.0);
    color
}

fn paint_sector(
    window: &mut Window,
    center: NodePoint,
    inner_radius: f32,
    outer_radius: f32,
    start_angle: f32,
    end_angle: f32,
    fill_color: gpui::Rgba,
    stroke_color: Option<gpui::Rgba>,
    stroke_width: f32,
) {
    if outer_radius <= inner_radius {
        return;
    }

    let arc_len = (outer_radius * (start_angle - end_angle).abs()).max(1.0);
    let steps = ((arc_len / 18.0).ceil() as usize).clamp(8, 36);
    let mut points = sample_arc(center, outer_radius, start_angle, end_angle, steps);
    let mut inner_points = sample_arc(center, inner_radius, end_angle, start_angle, steps);
    points.append(&mut inner_points);
    paint_polygon(window, &points, fill_color, stroke_color, stroke_width);
}

fn paint_polygon(
    window: &mut Window,
    points: &[NodePoint],
    fill_color: gpui::Rgba,
    stroke_color: Option<gpui::Rgba>,
    stroke_width: f32,
) {
    if points.len() < 3 {
        return;
    }

    let mut fill = PathBuilder::fill();
    for (index, point_value) in points.iter().enumerate() {
        let point_value = point(px(point_value.x), px(point_value.y));
        if index == 0 {
            fill.move_to(point_value);
        } else {
            fill.line_to(point_value);
        }
    }
    fill.close();
    if let Ok(path) = fill.build() {
        window.paint_path(path, fill_color);
    }

    if let Some(stroke_color) = stroke_color {
        let mut stroke = PathBuilder::stroke(px(stroke_width));
        for (index, point_value) in points.iter().enumerate() {
            let point_value = point(px(point_value.x), px(point_value.y));
            if index == 0 {
                stroke.move_to(point_value);
            } else {
                stroke.line_to(point_value);
            }
        }
        stroke.close();
        if let Ok(path) = stroke.build() {
            window.paint_path(path, stroke_color);
        }
    }
}

fn paint_line(
    window: &mut Window,
    start: NodePoint,
    end: NodePoint,
    color: gpui::Rgba,
    width: f32,
) {
    let mut builder = PathBuilder::stroke(px(width));
    builder.move_to(point(px(start.x), px(start.y)));
    builder.line_to(point(px(end.x), px(end.y)));
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn sample_arc(
    center: NodePoint,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    steps: usize,
) -> Vec<NodePoint> {
    let mut points = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let t = if steps == 0 {
            0.0
        } else {
            step as f32 / steps as f32
        };
        let angle = start_angle + (end_angle - start_angle) * t;
        points.push(polar_point(center, radius, angle));
    }
    points
}

fn initials_for_label(name: &str) -> String {
    let mut initials = String::new();
    for part in name.split_whitespace().filter(|part| !part.trim().is_empty()) {
        if let Some(ch) = part.chars().next() {
            initials.push(ch.to_ascii_uppercase());
        }
        if initials.len() >= 2 {
            break;
        }
    }
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

#[cfg(test)]
mod tests {
    use familybook::db::tree::{PedigreeLevel, PedigreeNode, PedigreeTree, PersonSummary};

    use super::*;

    fn summary(person_id: &str, name: &str, gender: Option<&str>) -> PersonSummary {
        PersonSummary {
            person_id: person_id.to_string(),
            name: Some(name.to_string()),
            gender: gender.map(str::to_string),
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 0,
            portrait_url: None,
            has_parents: false,
            has_children: false,
        }
    }

    #[test]
    fn fan_geometry_preserves_paternal_and_maternal_sides() {
        let tree = PedigreeTree {
            root_person_id: "root".to_string(),
            root: summary("root", "Root", Some("M")),
            generations: 2,
            levels: vec![
                PedigreeLevel {
                    generation: 0,
                    nodes: vec![PedigreeNode {
                        slot: 1,
                        index: 0,
                        person_id: "root".to_string(),
                        person: summary("root", "Root", Some("M")),
                    }],
                },
                PedigreeLevel {
                    generation: 1,
                    nodes: vec![
                        PedigreeNode {
                            slot: 2,
                            index: 0,
                            person_id: "father".to_string(),
                            person: summary("father", "Father", Some("M")),
                        },
                        PedigreeNode {
                            slot: 3,
                            index: 1,
                            person_id: "mother".to_string(),
                            person: summary("mother", "Mother", Some("F")),
                        },
                    ],
                },
            ],
            edges: Vec::new(),
        };

        let geometry = build_fan_chart_geometry(&tree);
        let father = geometry
            .sectors
            .iter()
            .find(|sector| sector.person_id == "father")
            .unwrap();
        let mother = geometry
            .sectors
            .iter()
            .find(|sector| sector.person_id == "mother")
            .unwrap();

        assert!(father.label_anchor.x < geometry.origin.x);
        assert!(mother.label_anchor.x > geometry.origin.x);
        assert_eq!(father.slot, 2);
        assert_eq!(mother.slot, 3);
    }

    #[test]
    fn fan_geometry_keeps_slot_gaps_in_outer_generations() {
        let tree = PedigreeTree {
            root_person_id: "root".to_string(),
            root: summary("root", "Root", Some("F")),
            generations: 3,
            levels: vec![
                PedigreeLevel {
                    generation: 0,
                    nodes: vec![PedigreeNode {
                        slot: 1,
                        index: 0,
                        person_id: "root".to_string(),
                        person: summary("root", "Root", Some("F")),
                    }],
                },
                PedigreeLevel {
                    generation: 1,
                    nodes: Vec::new(),
                },
                PedigreeLevel {
                    generation: 2,
                    nodes: vec![
                        PedigreeNode {
                            slot: 4,
                            index: 0,
                            person_id: "far_left".to_string(),
                            person: summary("far_left", "Far Left", Some("M")),
                        },
                        PedigreeNode {
                            slot: 7,
                            index: 1,
                            person_id: "far_right".to_string(),
                            person: summary("far_right", "Far Right", Some("F")),
                        },
                    ],
                },
            ],
            edges: Vec::new(),
        };

        let geometry = build_fan_chart_geometry(&tree);
        let far_left = geometry
            .sectors
            .iter()
            .find(|sector| sector.person_id == "far_left")
            .unwrap();
        let far_right = geometry
            .sectors
            .iter()
            .find(|sector| sector.person_id == "far_right")
            .unwrap();

        assert!(far_left.label_anchor.x < geometry.origin.x - 50.0);
        assert!(far_right.label_anchor.x > geometry.origin.x + 50.0);
        assert!(far_left.slot < far_right.slot);
    }

    #[test]
    fn fan_label_metrics_reduce_density_near_chart_edges() {
        let tree = PedigreeTree {
            root_person_id: "root".to_string(),
            root: summary("root", "Root", Some("F")),
            generations: 3,
            levels: vec![
                PedigreeLevel {
                    generation: 0,
                    nodes: vec![PedigreeNode {
                        slot: 1,
                        index: 0,
                        person_id: "root".to_string(),
                        person: summary("root", "Root", Some("F")),
                    }],
                },
                PedigreeLevel {
                    generation: 1,
                    nodes: Vec::new(),
                },
                PedigreeLevel {
                    generation: 2,
                    nodes: vec![
                        PedigreeNode {
                            slot: 4,
                            index: 0,
                            person_id: "edge".to_string(),
                            person: summary("edge", "Edge Ancestor", Some("M")),
                        },
                        PedigreeNode {
                            slot: 5,
                            index: 1,
                            person_id: "inner".to_string(),
                            person: summary("inner", "Inner Ancestor", Some("F")),
                        },
                    ],
                },
            ],
            edges: Vec::new(),
        };

        let geometry = build_fan_chart_geometry(&tree);
        let edge = geometry
            .sectors
            .iter()
            .find(|sector| sector.person_id == "edge")
            .unwrap();
        let inner = geometry
            .sectors
            .iter()
            .find(|sector| sector.person_id == "inner")
            .unwrap();

        let edge_metrics = fan_label_metrics(edge, 1.0).unwrap();
        let inner_metrics = fan_label_metrics(inner, 1.0).unwrap();

        assert!(edge_metrics.width < inner_metrics.width);
        assert_ne!(edge_metrics.density, FanLabelDensity::Full);
        assert_eq!(inner_metrics.density, FanLabelDensity::Full);
    }
}
