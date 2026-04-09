use std::{
    collections::{HashMap, HashSet},
    f32::consts::PI,
    sync::{Arc, LazyLock, Mutex},
    time::Instant,
};

use gpui::{
    Context, SharedString, Transformation, canvas, div, prelude::*, px,
    radians, svg,
};

use super::tree_helpers::{display_name, person_year_span, wrap_name_lines};
use super::tree_types::{FanChartStyle, NodePoint};
use crate::gui::{GpuiRoot, theme::ThemeMode};

mod geometry;
mod svg_builder;
mod painter;
mod perf;

use geometry::fan_label_metrics;
use perf::{fan_perf_enabled, fan_perf_with_stats, fan_perf_log_if_needed};
use svg_builder::{fan_label_cache_key, build_sector_label_svg, fan_palette};
use painter::{fan_cached_geometry, paint_fan_canvas_scene};

const FAN_LEFT_ANGLE: f32 = 7.0 * PI / 6.0;
const FAN_RIGHT_ANGLE: f32 = -PI / 6.0;

/// Global cache: label content hash → SVG bytes for `FamilybookAssets::load`.
pub(crate) static FAN_LABEL_SVG_CACHE: LazyLock<Mutex<HashMap<u64, Vec<u8>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
const FAN_CORE_RADIUS: f32 = 46.0;
const FAN_RING_GAP: f32 = 3.0;
const FAN_SVG_OVERSAMPLE: f32 = 1.6;
const FAN_FONT_FAMILY: &str = "Arial, Helvetica, sans-serif";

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
    block_width: f32,
    block_height: f32,
    font_size: f32,
    line_height: f32,
    rotation_deg: f32,
    axis_width: f32,
    axis_height: f32,
}

#[derive(Debug, Clone, Copy)]
struct FanWorldBounds {
    min: NodePoint,
    max: NodePoint,
}

impl FanWorldBounds {
    fn width(self) -> f32 {
        self.max.x - self.min.x
    }

    fn height(self) -> f32 {
        self.max.y - self.min.y
    }
}

#[derive(Debug, Clone, Copy)]
struct FanPalette {
    background: gpui::Hsla,
    neutral_fill: gpui::Hsla,
    separator_stroke: gpui::Hsla,
    root_fill: gpui::Hsla,
    root_stroke: gpui::Hsla,
    text: gpui::Hsla,
    muted_text: gpui::Hsla,
    selected_fill: gpui::Hsla,
    selected_stroke: gpui::Hsla,
    path_fill: gpui::Hsla,
    path_stroke: gpui::Hsla,
    path_text: gpui::Hsla,
    descendant_fill: gpui::Hsla,
    descendant_stroke: gpui::Hsla,
    branch_backgrounds: [gpui::Hsla; 4],
    branch_fills: [gpui::Hsla; 4],
    branch_strokes: [gpui::Hsla; 4],
}

impl GpuiRoot {
    pub(crate) fn render_tree_fan_scene(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let render_start = fan_perf_enabled().then(Instant::now);
        let tree_w = self.tree.tree_w;
        let tree_h = self.tree.tree_h;
        let palette = fan_palette(self);
        let fan_style = self.tree.fan_chart_style;

        let Some(pedigree_arc) = self.tree.pedigree.as_ref() else {
            return div()
                .relative()
                .w(px(tree_w))
                .h(px(tree_h))
                .overflow_hidden()
                .bg(palette.background)
                .child(self.render_tree_empty_placeholder(tree_w, tree_h))
                .into_any_element();
        };

        let pedigree = pedigree_arc.as_ref();
        let pedigree_ptr = Arc::as_ptr(pedigree_arc) as usize;
        let (geometry, bounds) = fan_cached_geometry(pedigree_ptr, pedigree);
        let selected_id = self.explorer.selected_person_id.as_deref();
        let path_ids = &self.tree.highlighted_path_ids;

        let scene_origin = self.world_to_scene(bounds.min);
        let scene_width = bounds.width() * self.tree.zoom;
        let scene_height = bounds.height() * self.tree.zoom;
        let root_center = self.world_to_scene(geometry.origin);
        let root_hit_size = geometry.core_radius * self.tree.zoom * 1.72;
        let root_hover_key = format!("fan-root-{}", geometry.root_person_id);
        let theme = &self.theme;

        let label_layer =
            self.build_fan_labels_layer(geometry.as_ref(), bounds, &palette, selected_id, path_ids);
        let canvas_geometry = geometry.clone();
        let canvas_path_ids = path_ids.clone();
        let canvas_selected = selected_id.map(str::to_string);
        let canvas_zoom = self.tree.zoom;
        let canvas_layer = canvas(
            move |_, _, _| {},
            move |canvas_bounds, _, window, _| {
                let origin_x = f32::from(canvas_bounds.origin.x);
                let origin_y = f32::from(canvas_bounds.origin.y);
                paint_fan_canvas_scene(
                    canvas_geometry.as_ref(),
                    bounds,
                    palette,
                    fan_style,
                    canvas_selected.as_deref(),
                    &canvas_path_ids,
                    canvas_zoom,
                    origin_x,
                    origin_y,
                    window,
                );
            },
        )
        .w(px(scene_width))
        .h(px(scene_height));

        let scene_surface = div()
            .absolute()
            .left(px(scene_origin.x))
            .top(px(scene_origin.y))
            .w(px(scene_width))
            .h(px(scene_height))
            .child(canvas_layer)
            .child(label_layer);

        let mut scene = div()
            .id("tree-fan-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .track_scroll(&self.scroll_handle)
            .bg(palette.background)
            .child(scene_surface)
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
            )
            .child(
                div()
                    .id("tree_fan_root_hotspot")
                    .absolute()
                    .left(px(root_center.x - root_hit_size * 0.5))
                    .top(px(root_center.y - root_hit_size * 0.5))
                    .w(px(root_hit_size))
                    .h(px(root_hit_size))
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover.opacity(0.06)))
                    .on_hover(cx.listener({
                        let hover_key = root_hover_key.clone();
                        move |this, hovered, _, cx| {
                            if *hovered {
                                if this.layout.person_id_tooltip.as_deref() != Some(hover_key.as_str()) {
                                    this.layout.person_id_tooltip = Some(hover_key.clone());
                                    this.layout.person_id_tooltip_copied = None;
                                    cx.notify();
                                }
                            } else if this.layout.person_id_tooltip.as_deref() == Some(hover_key.as_str())
                            {
                                this.layout.person_id_tooltip = None;
                                this.layout.person_id_tooltip_copied = None;
                                cx.notify();
                            }
                        }
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.tree.drag_moved {
                            let root = this.explorer.root_person_id.clone();
                            if !root.is_empty() {
                                this.select_root_from_node(root, cx);
                            }
                        }
                    }))
                    .child(
                        self.fan_person_hover_card(
                            &root_hover_key,
                            &geometry.root_name,
                            geometry.root_years.as_deref(),
                            &geometry.root_person_id,
                        )
                        .absolute()
                        .left(px(0.0))
                        .top(px(root_hit_size + 6.0)),
                    ),
            );

        for sector in &geometry.sectors {
            let Some(metrics) = fan_label_metrics(sector) else {
                continue;
            };
            let scene_anchor = self.world_to_scene(sector.label_anchor);
            let width = metrics.axis_width * self.tree.zoom;
            let height = metrics.axis_height * self.tree.zoom;
            let pid = sector.person_id.clone();
            let hover_key = format!("fan-person-{}", sector.person_id);
            let full_name = sector.name.clone();
            let years = sector.years_label.clone();
            let tooltip_pid = sector.person_id.clone();

            scene = scene.child(
                div()
                    .id(("tree_fan_label_hotspot", sector.slot as usize))
                    .absolute()
                    .left(px(scene_anchor.x - width * 0.5))
                    .top(px(scene_anchor.y - height * 0.5))
                    .w(px(width))
                    .h(px(height))
                    .cursor_pointer()
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover.opacity(0.04)))
                    .on_hover(cx.listener({
                        let hover_key = hover_key.clone();
                        move |this, hovered, _, cx| {
                            if *hovered {
                                if this.layout.person_id_tooltip.as_deref() != Some(hover_key.as_str()) {
                                    this.layout.person_id_tooltip = Some(hover_key.clone());
                                    this.layout.person_id_tooltip_copied = None;
                                    cx.notify();
                                }
                            } else if this.layout.person_id_tooltip.as_deref() == Some(hover_key.as_str())
                            {
                                this.layout.person_id_tooltip = None;
                                this.layout.person_id_tooltip_copied = None;
                                cx.notify();
                            }
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.tree.drag_moved {
                            this.select_root_from_node(pid.clone(), cx);
                        }
                    }))
                    .child(
                        self.fan_person_hover_card(
                            &hover_key,
                            &full_name,
                            years.as_deref(),
                            &tooltip_pid,
                        )
                        .absolute()
                        .left(px(0.0))
                        .top(px(height + 4.0)),
                    ),
            );
        }

        if let Some(start) = render_start {
            let elapsed = start.elapsed().as_nanos();
            fan_perf_with_stats(|stats| {
                stats.frame_count += 1;
                stats.frame_render_total_ns += elapsed;
                stats.frame_render_max_ns = stats.frame_render_max_ns.max(elapsed);
            });
            fan_perf_log_if_needed();
        }

        scene.into_any_element()
    }

    fn fan_person_hover_card(
        &self,
        tooltip_key: &str,
        name: &str,
        years: Option<&str>,
        person_id: &str,
    ) -> gpui::Div {
        if self.layout.person_id_tooltip.as_deref() != Some(tooltip_key) {
            return div();
        }

        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let mut card = div()
            .max_w(px(280.0))
            .px_2()
            .py_1()
            .rounded(theme.corner(theme.tokens.density.radius.md))
            .border_1()
            .border_color(theme.tokens.colors.border.strong)
            .bg(theme.tokens.colors.bg.elevated.opacity(0.98))
            .when(!reduce_fx, |d| d.shadow_md())
            .flex()
            .flex_col()
            .gap_0p5()
            .text_xs()
            .line_height(theme.line_height_tight());

        if theme.mode == ThemeMode::Win95 {
            card = card.rounded(px(0.0));
        }

        card = card.child(
            div()
                .text_color(theme.tokens.colors.text.primary)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(name.to_string()),
        );

        if let Some(years) = years.filter(|value| !value.trim().is_empty()) {
            card = card.child(
                div()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(years.to_string()),
            );
        }

        card.child(
            div()
                .text_color(theme.tokens.colors.text.disabled)
                .child(person_id.to_string()),
        )
    }

    fn build_fan_labels_layer(
        &self,
        geometry: &FanChartGeometry,
        bounds: FanWorldBounds,
        palette: &FanPalette,
        selected_id: Option<&str>,
        path_ids: &HashSet<String>,
    ) -> gpui::Div {
        let zoom = self.tree.zoom.max(0.01);
        let root_label_color = if selected_id == Some(geometry.root_person_id.as_str()) {
            palette.selected_stroke
        } else if path_ids.contains(&geometry.root_person_id) {
            palette.path_text
        } else {
            palette.text
        };

        let root_font = (geometry.core_radius * 0.24).clamp(11.0, 16.0);
        let year_font = (root_font * 0.84).clamp(9.0, 13.0);
        let root_line_height = root_font * 1.08;
        let mut root_lines = wrap_name_lines(&geometry.root_name)
            .into_iter()
            .take(2)
            .map(|line| (line, false, root_font))
            .collect::<Vec<_>>();
        if let Some(years) = &geometry.root_years {
            root_lines.push((years.clone(), true, year_font));
        }

        let root_x = (geometry.origin.x - bounds.min.x) * zoom;
        let root_y = (geometry.origin.y - bounds.min.y) * zoom;
        // Cap to ~80 % of the diameter so text never touches the circle border.
        let root_width = (geometry.core_radius * 1.6 * zoom).max(60.0);
        // Same cap vertically — inscribe text inside the circle with a small inset.
        let root_height_cap = (geometry.core_radius * 1.4 * zoom).max(24.0);
        let root_height =
            ((root_lines.len() as f32 * root_line_height * zoom).max(24.0)).min(root_height_cap);
        let mut layer = div()
            .absolute()
            .left(px(0.0))
            .top(px(0.0))
            .size_full()
            .child(
                root_lines.into_iter().fold(
                    div()
                        .absolute()
                        .left(px(root_x - root_width * 0.5))
                        .top(px(root_y - root_height * 0.5))
                        .w(px(root_width))
                        .h(px(root_height))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .text_center()
                        .line_height(px((root_line_height * zoom).max(8.0))),
                    |label, (line, muted, font_size)| {
                        label.child(
                            div()
                                .w_full()
                                .text_center()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px((font_size * zoom).clamp(8.0, 28.0)))
                                .text_color(if muted {
                                    palette.muted_text
                                } else {
                                    root_label_color
                                })
                                .child(line),
                        )
                    },
                ),
            );

        // Pre-populate the SVG label cache for all sectors before building elements.
        // The lock is released before the GPUI paint phase calls FamilybookAssets::load.
        {
            let mut cache = FAN_LABEL_SVG_CACHE
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            for sector in &geometry.sectors {
                let Some(metrics) = fan_label_metrics(sector) else {
                    continue;
                };
                let key =
                    fan_label_cache_key(sector.slot, &sector.name, sector.years_label.as_deref());
                if !cache.contains_key(&key) {
                    cache.insert(key, build_sector_label_svg(sector, &metrics));
                }
            }
        }

        for sector in &geometry.sectors {
            let Some(metrics) = fan_label_metrics(sector) else {
                continue;
            };

            let label_color = if selected_id == Some(sector.person_id.as_str()) {
                palette.selected_stroke
            } else if path_ids.contains(&sector.person_id) {
                palette.path_text
            } else {
                palette.text
            };

            let anchor_x = (sector.label_anchor.x - bounds.min.x) * zoom;
            let anchor_y = (sector.label_anchor.y - bounds.min.y) * zoom;
            // SVG element uses the pre-rotation block dimensions; GPUI rotates the sprite
            // around the element center (= label_anchor), achieving radial text orientation.
            let bw = (metrics.block_width * zoom).max(8.0);
            let bh = (metrics.block_height * zoom).max(8.0);
            let rotation_rad = metrics.rotation_deg.to_radians();

            let key = fan_label_cache_key(sector.slot, &sector.name, sector.years_label.as_deref());
            let label_elem = svg()
                .path(SharedString::from(format!("fan-labels/{key}")))
                .with_transformation(Transformation::rotate(radians(rotation_rad)))
                .id(("fan_label_svg", sector.slot as usize))
                .absolute()
                .left(px(anchor_x - bw * 0.5))
                .top(px(anchor_y - bh * 0.5))
                .w(px(bw))
                .h(px(bh))
                .text_color(label_color);
            layer = layer.child(label_elem);
        }

        layer
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use familybook::db::tree::{PedigreeLevel, PedigreeNode, PedigreeTree, PersonSummary};
    use gpui::rgb;

    use super::*;
    use super::geometry::{build_fan_chart_geometry, fan_world_bounds, fan_label_metrics, fan_label_rotation_deg};
    use super::svg_builder::{build_fan_chart_svg, fan_label_cache_key, build_sector_label_svg, split_name_for_label};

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
            has_spouse: false,
        }
    }

    fn test_palette() -> FanPalette {
        let neutral = gpui::Hsla::from(rgb(0xD6D8DE));
        let branch = gpui::Hsla::from(rgb(0x6B8AF7));
        FanPalette {
            background: gpui::Hsla::from(rgb(0xFFFFFF)),
            neutral_fill: neutral,
            separator_stroke: gpui::Hsla::from(rgb(0xBDC1CC)),
            root_fill: gpui::Hsla::from(rgb(0xF8F9FC)),
            root_stroke: gpui::Hsla::from(rgb(0x80879A)),
            text: gpui::Hsla::from(rgb(0x111827)),
            muted_text: gpui::Hsla::from(rgb(0x6B7280)),
            selected_fill: gpui::Hsla::from(rgb(0xDDEAFE)),
            selected_stroke: gpui::Hsla::from(rgb(0x2563EB)),
            path_fill: gpui::Hsla::from(rgb(0xFEF3C7)),
            path_stroke: gpui::Hsla::from(rgb(0xF59E0B)),
            path_text: gpui::Hsla::from(rgb(0xB45309)),
            descendant_fill: gpui::Hsla::from(rgb(0xF1F3F8)),
            descendant_stroke: gpui::Hsla::from(rgb(0x8B5CF6)),
            branch_backgrounds: [neutral; 4],
            branch_fills: [neutral; 4],
            branch_strokes: [branch; 4],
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
    fn fan_geometry_uses_open_lower_gap() {
        let tree = PedigreeTree {
            root_person_id: "root".to_string(),
            root: summary("root", "Root", Some("F")),
            generations: 1,
            levels: vec![PedigreeLevel {
                generation: 0,
                nodes: vec![PedigreeNode {
                    slot: 1,
                    index: 0,
                    person_id: "root".to_string(),
                    person: summary("root", "Root", Some("F")),
                }],
            }],
            edges: Vec::new(),
        };

        let geometry = build_fan_chart_geometry(&tree);
        assert!(geometry.left_angle > PI);
        assert!(geometry.right_angle < 0.0);
        assert!(geometry.left_angle - geometry.right_angle > PI);
    }

    #[test]
    fn fan_label_rotation_points_text_outward() {
        let top = fan_label_rotation_deg(PI / 2.0);
        let left = fan_label_rotation_deg(5.0 * PI / 6.0);
        let right = fan_label_rotation_deg(PI / 6.0);

        assert!((top - 90.0).abs() < f32::EPSILON);
        assert!(left > 0.0);
        assert!(right < 0.0);
    }

    #[test]
    fn familysearch_svg_variant_adds_open_arc_accents_and_stub() {
        let tree = PedigreeTree {
            root_person_id: "root".to_string(),
            root: summary("root", "Root Person", Some("F")),
            generations: 2,
            levels: vec![
                PedigreeLevel {
                    generation: 0,
                    nodes: vec![PedigreeNode {
                        slot: 1,
                        index: 0,
                        person_id: "root".to_string(),
                        person: summary("root", "Root Person", Some("F")),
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
        let bounds = fan_world_bounds(&geometry);
        let palette = test_palette();
        let empty_path = HashSet::new();

        let traditional = build_fan_chart_svg(
            &geometry,
            bounds,
            &palette,
            FanChartStyle::Traditional,
            None,
            &empty_path,
        );
        let familysearch = build_fan_chart_svg(
            &geometry,
            bounds,
            &palette,
            FanChartStyle::FamilySearch,
            None,
            &empty_path,
        );

        assert_ne!(traditional, familysearch);
        assert!(
            familysearch.matches("fill=\"none\"").count()
                > traditional.matches("fill=\"none\"").count()
        );
        assert!(familysearch.matches("stroke-width=\"2.6\"").count() >= 2);
    }

    // ── Label helpers ────────────────────────────────────────────────────────

    #[test]
    fn split_name_single_word_becomes_uppercase_surname() {
        let (given, surname) = split_name_for_label("García");
        assert_eq!(given, None);
        assert_eq!(surname, "GARCÍA");
    }

    #[test]
    fn split_name_two_words_separates_given_and_surname() {
        let (given, surname) = split_name_for_label("María López");
        assert_eq!(given, Some("María".to_string()));
        assert_eq!(surname, "LÓPEZ");
    }

    #[test]
    fn split_name_multiple_words_groups_given_names() {
        let (given, surname) = split_name_for_label("José Francisco García López");
        assert_eq!(given, Some("José Francisco García".to_string()));
        assert_eq!(surname, "LÓPEZ");
    }

    #[test]
    fn split_name_empty_returns_empty() {
        let (given, surname) = split_name_for_label("");
        assert_eq!(given, None);
        assert_eq!(surname, "");
    }

    #[test]
    fn fan_label_cache_key_is_stable_for_same_inputs() {
        let k1 = fan_label_cache_key(5, "José García", Some("1945-2020"));
        let k2 = fan_label_cache_key(5, "José García", Some("1945-2020"));
        assert_eq!(k1, k2);
    }

    #[test]
    fn fan_label_cache_key_differs_on_different_names() {
        let k1 = fan_label_cache_key(5, "José García", None);
        let k2 = fan_label_cache_key(5, "Ana García", None);
        assert_ne!(k1, k2);
    }

    #[test]
    fn fan_label_cache_key_differs_on_different_slots() {
        let k1 = fan_label_cache_key(2, "Root", None);
        let k2 = fan_label_cache_key(3, "Root", None);
        assert_ne!(k1, k2);
    }

    fn make_full_density_sector(name: &str, years: Option<&str>) -> FanSectorGeometry {
        // Create a sector large enough to trigger Full density.
        FanSectorGeometry {
            person_id: "p1".to_string(),
            slot: 2,
            branch_bucket: 0,
            name: name.to_string(),
            years_label: years.map(str::to_string),
            start_angle: FAN_LEFT_ANGLE,
            end_angle: FAN_LEFT_ANGLE - PI / 3.0,
            mid_angle: FAN_LEFT_ANGLE - PI / 6.0,
            angle_span: PI / 3.0,
            inner_radius: 60.0,
            outer_radius: 130.0,
            label_radius: 95.0,
            label_anchor: NodePoint::new(0.0, 0.0),
        }
    }

    #[test]
    fn build_sector_label_svg_produces_valid_xml() {
        let sector = make_full_density_sector("María García López", Some("1952-2018"));
        let metrics = fan_label_metrics(&sector).expect("sector should produce metrics");
        let bytes = build_sector_label_svg(&sector, &metrics);
        let svg = std::str::from_utf8(&bytes).expect("valid UTF-8");
        assert!(svg.starts_with("<svg"), "must start with <svg");
        assert!(svg.ends_with("</svg>"), "must end with </svg>");
        assert!(svg.contains("text-anchor=\"middle\""));
    }

    #[test]
    fn build_sector_label_svg_uppercase_surname_is_bold() {
        let sector = make_full_density_sector("Juan García", Some("1960-2020"));
        let metrics = fan_label_metrics(&sector).expect("sector should produce metrics");
        let svg = String::from_utf8(build_sector_label_svg(&sector, &metrics)).unwrap();
        // SURNAME (last word uppercased) must appear with font-weight 700.
        assert!(
            svg.contains("GARCÍA") && svg.contains("font-weight=\"700\""),
            "SURNAME should be bold in SVG"
        );
    }

    #[test]
    fn build_sector_label_svg_escapes_xml_special_chars() {
        let sector = make_full_density_sector("Jean-Pierre D'Arc & Co", None);
        let metrics = fan_label_metrics(&sector).expect("sector should produce metrics");
        let svg = String::from_utf8(build_sector_label_svg(&sector, &metrics)).unwrap();
        assert!(
            !svg.contains('&') || svg.contains("&amp;") || svg.contains("&apos;"),
            "raw & or ' must be XML-escaped"
        );
    }

    #[test]
    fn fan_label_rotation_upper_sector_is_near_vertical() {
        // A sector at the top of the fan (mid_angle ≈ PI/2) should get ~90° rotation.
        let deg = fan_label_rotation_deg(PI / 2.0);
        assert!(
            (deg - 90.0).abs() < 1.0,
            "top sector rotation should be ~90°, got {deg}"
        );
    }

    #[test]
    fn fan_label_rotation_stays_within_readable_range() {
        // All label rotations must stay in (−90, 90] so text is never upside-down.
        for i in 0..=36 {
            let angle = (i as f32 / 36.0) * 2.0 * PI;
            let deg = fan_label_rotation_deg(angle);
            assert!(
                deg > -90.0 && deg <= 90.0,
                "rotation {deg}° out of range for angle={angle}"
            );
        }
    }
}
