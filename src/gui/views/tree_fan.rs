use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    f32::consts::PI,
    fmt::Write as _,
    hash::{Hash, Hasher},
    sync::{Arc, LazyLock, Mutex, OnceLock},
    time::Instant,
};

use familybook::db::tree::PedigreeTree;
use gpui::{
    Context, PathBuilder, SharedString, Transformation, Window, canvas, div, point, prelude::*, px,
    radians, svg,
};

use super::tree_helpers::{display_name, person_year_span, wrap_name_lines};
use super::tree_types::{FanChartStyle, NodePoint};
use crate::gui::{GpuiRoot, theme::ThemeMode};

const FAN_LEFT_ANGLE: f32 = 7.0 * PI / 6.0;
const FAN_RIGHT_ANGLE: f32 = -PI / 6.0;

/// Global cache: label content hash → SVG bytes for `FamilybookAssets::load`.
pub(crate) static FAN_LABEL_SVG_CACHE: LazyLock<Mutex<HashMap<u64, Vec<u8>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
const FAN_CORE_RADIUS: f32 = 46.0;
const FAN_RING_GAP: f32 = 3.0;
const FAN_SVG_OVERSAMPLE: f32 = 1.6;
const FAN_FONT_FAMILY: &str = "Arial, Helvetica, sans-serif";
const FAN_PERF_LOG_EVERY_FRAMES: u64 = 30;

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

#[derive(Clone)]
struct FanGeometryCacheEntry {
    key: usize,
    geometry: Arc<FanChartGeometry>,
    bounds: FanWorldBounds,
}

#[derive(Debug, Default)]
struct FanPerfStats {
    frame_count: u64,
    frame_render_total_ns: u128,
    frame_render_max_ns: u128,
    geometry_build_count: u64,
    geometry_build_total_ns: u128,
    geometry_build_max_ns: u128,
    geometry_cache_hits: u64,
    geometry_cache_misses: u64,
    max_sector_count: usize,
}

thread_local! {
    static FAN_GEOMETRY_CACHE: RefCell<Option<FanGeometryCacheEntry>> = const { RefCell::new(None) };
    static FAN_PERF_STATS: RefCell<FanPerfStats> = RefCell::new(FanPerfStats::default());
}

fn fan_perf_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| match std::env::var("FAMILYBOOK_FAN_BENCH") {
        Ok(value) => {
            let value = value.trim().to_ascii_lowercase();
            matches!(value.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    })
}

fn fan_perf_with_stats(mut update: impl FnMut(&mut FanPerfStats)) {
    if !fan_perf_enabled() {
        return;
    }
    FAN_PERF_STATS.with(|stats| update(&mut stats.borrow_mut()));
}

fn fan_perf_log_if_needed() {
    if !fan_perf_enabled() {
        return;
    }

    FAN_PERF_STATS.with(|stats_cell| {
        let stats = stats_cell.borrow();
        if stats.frame_count == 0 || stats.frame_count % FAN_PERF_LOG_EVERY_FRAMES != 0 {
            return;
        }

        let frame_avg = stats.frame_render_total_ns as f64 / stats.frame_count as f64 / 1_000_000.0;
        let geom_avg = if stats.geometry_build_count == 0 {
            0.0
        } else {
            stats.geometry_build_total_ns as f64 / stats.geometry_build_count as f64 / 1_000_000.0
        };
        let frame_max = stats.frame_render_max_ns as f64 / 1_000_000.0;
        let geom_max = stats.geometry_build_max_ns as f64 / 1_000_000.0;
        eprintln!(
            "[fan-bench] frames={} frame_avg/max={:.2}/{:.2}ms geom(avg/max/miss)={:.2}/{:.2}/{} hit={} max_sectors={}",
            stats.frame_count,
            frame_avg,
            frame_max,
            geom_avg,
            geom_max,
            stats.geometry_cache_misses,
            stats.geometry_cache_hits,
            stats.max_sector_count,
        );
    });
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
                                if this.person_id_tooltip.as_deref() != Some(hover_key.as_str()) {
                                    this.person_id_tooltip = Some(hover_key.clone());
                                    this.person_id_tooltip_copied = None;
                                    cx.notify();
                                }
                            } else if this.person_id_tooltip.as_deref() == Some(hover_key.as_str())
                            {
                                this.person_id_tooltip = None;
                                this.person_id_tooltip_copied = None;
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
                                if this.person_id_tooltip.as_deref() != Some(hover_key.as_str()) {
                                    this.person_id_tooltip = Some(hover_key.clone());
                                    this.person_id_tooltip_copied = None;
                                    cx.notify();
                                }
                            } else if this.person_id_tooltip.as_deref() == Some(hover_key.as_str())
                            {
                                this.person_id_tooltip = None;
                                this.person_id_tooltip_copied = None;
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
        if self.person_id_tooltip.as_deref() != Some(tooltip_key) {
            return div();
        }

        let theme = &self.theme;
        let mut card = div()
            .max_w(px(280.0))
            .px_2()
            .py_1()
            .rounded(px(theme.tokens.density.radius.md))
            .border_1()
            .border_color(theme.tokens.colors.border.strong)
            .bg(theme.tokens.colors.bg.elevated.opacity(0.98))
            .shadow_md()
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
        let root_height = ((root_lines.len() as f32 * root_line_height * zoom).max(24.0))
            .min(root_height_cap);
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

fn fan_cached_geometry(
    pedigree_key: usize,
    pedigree: &PedigreeTree,
) -> (Arc<FanChartGeometry>, FanWorldBounds) {
    FAN_GEOMETRY_CACHE.with(|cache| {
        if let Some(entry) = cache.borrow().as_ref()
            && entry.key == pedigree_key
        {
            fan_perf_with_stats(|stats| {
                stats.geometry_cache_hits += 1;
            });
            return (entry.geometry.clone(), entry.bounds);
        }

        fan_perf_with_stats(|stats| {
            stats.geometry_cache_misses += 1;
        });
        let build_start = fan_perf_enabled().then(Instant::now);
        let geometry = Arc::new(build_fan_chart_geometry(pedigree));
        let bounds = fan_world_bounds(geometry.as_ref());
        if let Some(start) = build_start {
            let elapsed = start.elapsed().as_nanos();
            fan_perf_with_stats(|stats| {
                stats.geometry_build_count += 1;
                stats.geometry_build_total_ns += elapsed;
                stats.geometry_build_max_ns = stats.geometry_build_max_ns.max(elapsed);
                stats.max_sector_count = stats.max_sector_count.max(geometry.sectors.len());
            });
        }
        *cache.borrow_mut() = Some(FanGeometryCacheEntry {
            key: pedigree_key,
            geometry: geometry.clone(),
            bounds,
        });
        (geometry, bounds)
    })
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn build_fan_chart_svg(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    fan_style: FanChartStyle,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) -> String {
    match fan_style {
        FanChartStyle::Traditional => {
            build_traditional_fan_chart_svg(geometry, bounds, palette, selected_id, path_ids)
        }
        FanChartStyle::FamilySearch => {
            build_familysearch_fan_chart_svg(geometry, bounds, palette, selected_id, path_ids)
        }
    }
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn build_traditional_fan_chart_svg(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) -> String {
    let mut svg = String::new();
    let view_width = bounds.width();
    let view_height = bounds.height();
    let svg_width = (view_width * FAN_SVG_OVERSAMPLE).max(1.0);
    let svg_height = (view_height * FAN_SVG_OVERSAMPLE).max(1.0);

    let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="0 0 {:.2} {:.2}">"#,
        svg_width, svg_height, view_width, view_height
    );

    for ring in 1..=geometry.ancestor_rings {
        let total_slots = 1_u32 << ring;
        let inner_radius = fan_ring_inner(geometry, ring);
        let outer_radius = fan_ring_outer(geometry, ring);
        for slot_index in 0..total_slots {
            let branch_bucket = branch_bucket_for_slot(slot_index, total_slots);
            let start_angle = angle_for_slot_boundary(
                slot_index,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let end_angle = angle_for_slot_boundary(
                slot_index + 1,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let path = sector_svg_path(
                geometry.origin,
                bounds,
                inner_radius,
                outer_radius,
                start_angle,
                end_angle,
            );
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.35"/>"#,
                path,
                palette.branch_backgrounds[branch_bucket],
                palette.branch_strokes[branch_bucket].opacity(0.54),
            );
        }
    }

    for sector in &geometry.sectors {
        let is_selected = selected_id.is_some_and(|selected| selected == sector.person_id.as_str());
        let is_path = path_ids.contains(&sector.person_id);
        let branch_index = sector.branch_bucket.min(3);
        let fill = if is_selected {
            palette.selected_fill
        } else if is_path {
            palette.path_fill
        } else {
            palette.branch_fills[branch_index]
        };
        let stroke = if is_selected {
            palette.selected_stroke
        } else if is_path {
            palette.path_stroke
        } else {
            palette.branch_strokes[branch_index]
        };
        let path = sector_svg_path(
            geometry.origin,
            bounds,
            sector.inner_radius,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        let _ = writeln!(
            svg,
            r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.55"/>"#,
            path, fill, stroke
        );
    }

    let root_center = fan_svg_point(geometry.origin, bounds);
    let _ = writeln!(
        svg,
        r#"  <circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{}" stroke="{}" stroke-width="1.8"/>"#,
        root_center.x,
        root_center.y,
        geometry.core_radius,
        palette.root_fill,
        if selected_id == Some(geometry.root_person_id.as_str()) {
            palette.selected_stroke
        } else if path_ids.contains(&geometry.root_person_id) {
            palette.path_stroke
        } else {
            palette.root_stroke
        },
    );

    push_root_label_svg(&mut svg, geometry, bounds, palette);
    for sector in &geometry.sectors {
        push_sector_label_svg(&mut svg, sector, bounds, palette, selected_id, path_ids);
    }

    svg.push_str("</svg>");
    svg
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn build_familysearch_fan_chart_svg(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) -> String {
    let mut svg = String::new();
    let view_width = bounds.width();
    let view_height = bounds.height();
    let svg_width = (view_width * FAN_SVG_OVERSAMPLE).max(1.0);
    let svg_height = (view_height * FAN_SVG_OVERSAMPLE).max(1.0);

    let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="0 0 {:.2} {:.2}">"#,
        svg_width, svg_height, view_width, view_height
    );

    for ring in 1..=geometry.ancestor_rings {
        let total_slots = 1_u32 << ring;
        let inner_radius = fan_ring_inner(geometry, ring);
        let outer_radius = fan_ring_outer(geometry, ring);
        for slot_index in 0..total_slots {
            let start_angle = angle_for_slot_boundary(
                slot_index,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let end_angle = angle_for_slot_boundary(
                slot_index + 1,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let path = sector_svg_path(
                geometry.origin,
                bounds,
                inner_radius,
                outer_radius,
                start_angle,
                end_angle,
            );
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.15"/>"#,
                path, palette.neutral_fill, palette.separator_stroke,
            );
        }
    }

    for sector in &geometry.sectors {
        let is_selected = selected_id.is_some_and(|selected| selected == sector.person_id.as_str());
        let is_path = path_ids.contains(&sector.person_id);
        let branch_index = sector.branch_bucket.min(3);
        let fill = if is_selected {
            palette.selected_fill
        } else if is_path {
            palette.path_fill
        } else {
            palette.neutral_fill
        };
        let stroke = if is_selected {
            palette.selected_stroke
        } else if is_path {
            palette.path_stroke
        } else {
            palette.separator_stroke
        };
        let path = sector_svg_path(
            geometry.origin,
            bounds,
            sector.inner_radius,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        let _ = writeln!(
            svg,
            r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.2"/>"#,
            path, fill, stroke
        );

        let accent = if is_selected {
            palette.selected_stroke
        } else if is_path {
            palette.path_stroke
        } else {
            palette.branch_strokes[branch_index]
        };
        let arc_path = arc_svg_path(
            geometry.origin,
            bounds,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        let _ = writeln!(
            svg,
            r#"  <path d="{}" fill="none" stroke="{}" stroke-width="2.8" stroke-linecap="round"/>"#,
            arc_path, accent
        );
    }

    push_familysearch_descendant_stub_svg(&mut svg, geometry, bounds, palette);

    let root_center = fan_svg_point(geometry.origin, bounds);
    let _ = writeln!(
        svg,
        r#"  <circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{}" stroke="{}" stroke-width="1.8"/>"#,
        root_center.x,
        root_center.y,
        geometry.core_radius,
        palette.root_fill,
        if selected_id == Some(geometry.root_person_id.as_str()) {
            palette.selected_stroke
        } else if path_ids.contains(&geometry.root_person_id) {
            palette.path_stroke
        } else {
            palette.root_stroke
        },
    );

    push_root_label_svg(&mut svg, geometry, bounds, palette);
    for sector in &geometry.sectors {
        push_sector_label_svg(&mut svg, sector, bounds, palette, selected_id, path_ids);
    }

    svg.push_str("</svg>");
    svg
}

fn paint_fan_canvas_scene(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: FanPalette,
    fan_style: FanChartStyle,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
    zoom: f32,
    origin_x: f32,
    origin_y: f32,
    window: &mut Window,
) {
    let zoom = zoom.max(0.01);
    let to_canvas = |world: NodePoint| {
        point(
            px(origin_x + (world.x - bounds.min.x) * zoom),
            px(origin_y + (world.y - bounds.min.y) * zoom),
        )
    };

    match fan_style {
        FanChartStyle::Traditional => {
            for ring in 1..=geometry.ancestor_rings {
                let total_slots = 1_u32 << ring;
                let inner_radius = fan_ring_inner(geometry, ring);
                let outer_radius = fan_ring_outer(geometry, ring);
                for slot_index in 0..total_slots {
                    let branch_bucket = branch_bucket_for_slot(slot_index, total_slots);
                    let start_angle = angle_for_slot_boundary(
                        slot_index,
                        total_slots,
                        geometry.left_angle,
                        geometry.right_angle,
                    );
                    let end_angle = angle_for_slot_boundary(
                        slot_index + 1,
                        total_slots,
                        geometry.left_angle,
                        geometry.right_angle,
                    );
                    let points = sector_polygon_points(
                        geometry.origin,
                        inner_radius,
                        outer_radius,
                        start_angle,
                        end_angle,
                    );
                    paint_polygon(
                        window,
                        &points,
                        &to_canvas,
                        palette.branch_backgrounds[branch_bucket].into(),
                        Some((
                            palette.branch_strokes[branch_bucket].opacity(0.54).into(),
                            1.35 * zoom,
                        )),
                    );
                }
            }
        }
        FanChartStyle::FamilySearch => {
            for ring in 1..=geometry.ancestor_rings {
                let total_slots = 1_u32 << ring;
                let inner_radius = fan_ring_inner(geometry, ring);
                let outer_radius = fan_ring_outer(geometry, ring);
                for slot_index in 0..total_slots {
                    let start_angle = angle_for_slot_boundary(
                        slot_index,
                        total_slots,
                        geometry.left_angle,
                        geometry.right_angle,
                    );
                    let end_angle = angle_for_slot_boundary(
                        slot_index + 1,
                        total_slots,
                        geometry.left_angle,
                        geometry.right_angle,
                    );
                    let points = sector_polygon_points(
                        geometry.origin,
                        inner_radius,
                        outer_radius,
                        start_angle,
                        end_angle,
                    );
                    paint_polygon(
                        window,
                        &points,
                        &to_canvas,
                        palette.neutral_fill.into(),
                        Some((palette.separator_stroke.into(), 1.15 * zoom)),
                    );
                }
            }
        }
    }

    for sector in &geometry.sectors {
        let is_selected = selected_id.is_some_and(|selected| selected == sector.person_id.as_str());
        let is_path = path_ids.contains(&sector.person_id);
        let branch_index = sector.branch_bucket.min(3);
        let (fill, stroke, stroke_width) = match fan_style {
            FanChartStyle::Traditional => {
                let fill = if is_selected {
                    palette.selected_fill
                } else if is_path {
                    palette.path_fill
                } else {
                    palette.branch_fills[branch_index]
                };
                let stroke = if is_selected {
                    palette.selected_stroke
                } else if is_path {
                    palette.path_stroke
                } else {
                    palette.branch_strokes[branch_index]
                };
                (fill, stroke, 1.55_f32)
            }
            FanChartStyle::FamilySearch => {
                let fill = if is_selected {
                    palette.selected_fill
                } else if is_path {
                    palette.path_fill
                } else {
                    palette.neutral_fill
                };
                let stroke = if is_selected {
                    palette.selected_stroke
                } else if is_path {
                    palette.path_stroke
                } else {
                    palette.separator_stroke
                };
                (fill, stroke, 1.2_f32)
            }
        };
        let points = sector_polygon_points(
            geometry.origin,
            sector.inner_radius,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        paint_polygon(
            window,
            &points,
            &to_canvas,
            fill.into(),
            Some((stroke.into(), stroke_width * zoom)),
        );

        if fan_style == FanChartStyle::FamilySearch {
            let accent = if is_selected {
                palette.selected_stroke
            } else if is_path {
                palette.path_stroke
            } else {
                palette.branch_strokes[branch_index]
            };
            let arc_points = arc_polyline_points(
                geometry.origin,
                sector.outer_radius,
                sector.start_angle,
                sector.end_angle,
            );
            paint_polyline(window, &arc_points, &to_canvas, accent.into(), 2.8 * zoom);
        }
    }

    if fan_style == FanChartStyle::FamilySearch {
        let start_angle = 4.0 * PI / 3.0;
        let end_angle = 5.0 * PI / 3.0;
        let inner_base = geometry.core_radius + 10.0;
        let ring_step = 42.0;

        for ring in 0..2 {
            let inner_radius = inner_base + ring as f32 * ring_step;
            let outer_radius = inner_radius + ring_step - FAN_RING_GAP;
            let total_slots = if ring == 0 { 2 } else { 4 };
            for slot_index in 0..total_slots {
                let start =
                    angle_for_slot_boundary(slot_index, total_slots, end_angle, start_angle);
                let end =
                    angle_for_slot_boundary(slot_index + 1, total_slots, end_angle, start_angle);
                let points =
                    sector_polygon_points(geometry.origin, inner_radius, outer_radius, start, end);
                paint_polygon(
                    window,
                    &points,
                    &to_canvas,
                    palette.descendant_fill.into(),
                    Some((palette.separator_stroke.opacity(0.92).into(), 1.0 * zoom)),
                );
                let outer_arc_points =
                    arc_polyline_points(geometry.origin, outer_radius, start, end);
                paint_polyline(
                    window,
                    &outer_arc_points,
                    &to_canvas,
                    palette.descendant_stroke.into(),
                    2.6 * zoom,
                );
            }
        }
    }

    let root_stroke = if selected_id == Some(geometry.root_person_id.as_str()) {
        palette.selected_stroke
    } else if path_ids.contains(&geometry.root_person_id) {
        palette.path_stroke
    } else {
        palette.root_stroke
    };
    let root_points = circle_polygon_points(geometry.origin, geometry.core_radius, 44);
    paint_polygon(
        window,
        &root_points,
        &to_canvas,
        palette.root_fill.into(),
        Some((root_stroke.into(), 1.8 * zoom)),
    );
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn push_familysearch_descendant_stub_svg(
    svg: &mut String,
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
) {
    let start_angle = 4.0 * PI / 3.0;
    let end_angle = 5.0 * PI / 3.0;
    let inner_base = geometry.core_radius + 10.0;
    let ring_step = 42.0;

    for ring in 0..2 {
        let inner_radius = inner_base + ring as f32 * ring_step;
        let outer_radius = inner_radius + ring_step - FAN_RING_GAP;
        let total_slots = if ring == 0 { 2 } else { 4 };
        for slot_index in 0..total_slots {
            let start = angle_for_slot_boundary(slot_index, total_slots, end_angle, start_angle);
            let end = angle_for_slot_boundary(slot_index + 1, total_slots, end_angle, start_angle);
            let path = sector_svg_path(
                geometry.origin,
                bounds,
                inner_radius,
                outer_radius,
                start,
                end,
            );
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.0"/>"#,
                path,
                palette.descendant_fill,
                palette.separator_stroke.opacity(0.92),
            );
            let outer_arc = arc_svg_path(geometry.origin, bounds, outer_radius, start, end);
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="none" stroke="{}" stroke-width="2.6" stroke-linecap="round"/>"#,
                outer_arc, palette.descendant_stroke,
            );
        }
    }
}

fn push_root_label_svg(
    svg: &mut String,
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
) {
    let center = fan_svg_point(geometry.origin, bounds);
    let root_font = (geometry.core_radius * 0.24).clamp(11.0, 16.0);
    let year_font = (root_font * 0.84).clamp(9.0, 13.0);
    let line_height = root_font * 1.08;

    let mut lines = wrap_name_lines(&geometry.root_name)
        .into_iter()
        .take(2)
        .map(|line| (line, false, root_font))
        .collect::<Vec<_>>();
    if let Some(years) = &geometry.root_years {
        lines.push((years.clone(), true, year_font));
    }

    let total_height = (lines.len().saturating_sub(1) as f32) * line_height;
    for (index, (line, muted, font_size)) in lines.into_iter().enumerate() {
        let y = center.y + index as f32 * line_height - total_height * 0.5;
        let _ = writeln!(
            svg,
            r#"  <text x="{:.2}" y="{:.2}" text-anchor="middle" dominant-baseline="central" font-family="{}" font-size="{:.2}" font-weight="600" fill="{}">{}</text>"#,
            center.x,
            y,
            FAN_FONT_FAMILY,
            font_size,
            if muted {
                palette.muted_text
            } else {
                palette.text
            },
            xml_escape(&line),
        );
    }
}

fn push_sector_label_svg(
    svg: &mut String,
    sector: &FanSectorGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) {
    let Some(metrics) = fan_label_metrics(sector) else {
        return;
    };
    let anchor = fan_svg_point(sector.label_anchor, bounds);
    let label_color = if selected_id == Some(sector.person_id.as_str()) {
        palette.selected_stroke
    } else if path_ids.contains(&sector.person_id) {
        palette.path_text
    } else {
        palette.text
    };
    let lines = fan_sector_text_lines(sector, metrics);
    if lines.is_empty() {
        return;
    }

    let total_height = (lines.len().saturating_sub(1) as f32) * metrics.line_height;
    let _ = writeln!(
        svg,
        r#"  <g transform="translate({:.2} {:.2}) rotate({:.2})">"#,
        anchor.x, anchor.y, metrics.rotation_deg
    );
    for (index, (line, muted, font_size)) in lines.into_iter().enumerate() {
        let y = index as f32 * metrics.line_height - total_height * 0.5;
        let _ = writeln!(
            svg,
            r#"    <text x="0" y="{:.2}" text-anchor="middle" dominant-baseline="central" font-family="{}" font-size="{:.2}" font-weight="600" fill="{}">{}</text>"#,
            y,
            FAN_FONT_FAMILY,
            font_size,
            if muted {
                palette.muted_text
            } else {
                label_color
            },
            xml_escape(&line),
        );
    }
    svg.push_str("  </g>\n");
}

fn fan_sector_text_lines(
    sector: &FanSectorGeometry,
    metrics: FanLabelMetrics,
) -> Vec<(String, bool, f32)> {
    let char_limit = ((metrics.block_width / metrics.font_size) * 2.35)
        .floor()
        .clamp(6.0, 24.0) as usize;
    match metrics.density {
        FanLabelDensity::Hidden => Vec::new(),
        FanLabelDensity::Initials => vec![(
            initials_for_label(&sector.name),
            false,
            (metrics.font_size * 1.06).clamp(10.0, 14.5),
        )],
        FanLabelDensity::Compact => {
            let max_name_lines = if metrics.block_height >= metrics.line_height * 2.35 {
                2
            } else {
                1
            };
            let lines = wrap_name_lines_with_limit(&sector.name, char_limit, max_name_lines);
            if lines.is_empty() {
                vec![(initials_for_label(&sector.name), false, metrics.font_size)]
            } else {
                lines
                    .into_iter()
                    .map(|line| (line, false, metrics.font_size))
                    .collect()
            }
        }
        FanLabelDensity::Full => {
            let max_name_lines = if metrics.block_height >= metrics.line_height * 3.25 {
                3
            } else {
                2
            };
            let name_lines = wrap_name_lines_with_limit(&sector.name, char_limit, max_name_lines);
            let mut lines = name_lines
                .into_iter()
                .map(|line| (line, false, metrics.font_size))
                .collect::<Vec<_>>();
            if metrics.block_height >= metrics.line_height * (max_name_lines as f32 + 1.05)
                && let Some(years) = &sector.years_label
            {
                lines.push((years.clone(), true, metrics.font_size * 0.82));
            }
            lines
        }
    }
}

fn fan_palette(root: &GpuiRoot) -> FanPalette {
    let theme = &root.theme;
    let mode = theme.mode;
    let branch_fill_alpha = match mode {
        ThemeMode::Dark => 0.26,
        ThemeMode::Light => 0.18,
        ThemeMode::Win95 => 0.24,
    };
    let branch_bg_alpha = match mode {
        ThemeMode::Dark => 0.10,
        ThemeMode::Light => 0.07,
        ThemeMode::Win95 => 0.12,
    };
    let branch_stroke_alpha = match mode {
        ThemeMode::Dark => 0.82,
        ThemeMode::Light => 0.70,
        ThemeMode::Win95 => 0.88,
    };

    FanPalette {
        background: match mode {
            ThemeMode::Dark => theme.tokens.colors.bg.app,
            ThemeMode::Light => theme.tokens.colors.bg.surface,
            ThemeMode::Win95 => theme.tokens.colors.bg.panel_muted,
        },
        neutral_fill: theme.tokens.colors.bg.panel.opacity(match mode {
            ThemeMode::Dark => 0.64,
            ThemeMode::Light => 0.78,
            ThemeMode::Win95 => 0.86,
        }),
        separator_stroke: theme.tokens.colors.border.default.opacity(match mode {
            ThemeMode::Dark => 0.66,
            ThemeMode::Light => 0.56,
            ThemeMode::Win95 => 0.82,
        }),
        root_fill: theme.tokens.colors.bg.elevated.opacity(match mode {
            ThemeMode::Dark => 0.98,
            ThemeMode::Light => 0.96,
            ThemeMode::Win95 => 0.98,
        }),
        root_stroke: theme.tokens.colors.border.default.opacity(match mode {
            ThemeMode::Dark => 0.82,
            ThemeMode::Light => 0.68,
            ThemeMode::Win95 => 0.92,
        }),
        text: theme.tokens.colors.text.primary,
        muted_text: theme.tokens.colors.text.muted,
        selected_fill: theme.tokens.colors.bg.selected.opacity(match mode {
            ThemeMode::Dark => 0.46,
            ThemeMode::Light => 0.26,
            ThemeMode::Win95 => 0.38,
        }),
        selected_stroke: theme.tokens.colors.accent.default,
        path_fill: theme.tokens.colors.status.warning.opacity(match mode {
            ThemeMode::Dark => 0.24,
            ThemeMode::Light => 0.18,
            ThemeMode::Win95 => 0.22,
        }),
        path_stroke: theme.tokens.colors.status.warning,
        path_text: theme.tokens.colors.status.warning,
        descendant_fill: theme.tokens.colors.bg.panel.opacity(match mode {
            ThemeMode::Dark => 0.72,
            ThemeMode::Light => 0.84,
            ThemeMode::Win95 => 0.90,
        }),
        descendant_stroke: theme.tokens.colors.accent.default.opacity(match mode {
            ThemeMode::Dark => 0.84,
            ThemeMode::Light => 0.72,
            ThemeMode::Win95 => 0.92,
        }),
        branch_backgrounds: [
            theme.tokens.colors.status.info.opacity(branch_bg_alpha),
            theme.tokens.colors.status.success.opacity(branch_bg_alpha),
            theme.tokens.colors.status.error.opacity(branch_bg_alpha),
            theme.tokens.colors.status.warning.opacity(branch_bg_alpha),
        ],
        branch_fills: [
            theme.tokens.colors.status.info.opacity(branch_fill_alpha),
            theme
                .tokens
                .colors
                .status
                .success
                .opacity(branch_fill_alpha),
            theme.tokens.colors.status.error.opacity(branch_fill_alpha),
            theme
                .tokens
                .colors
                .status
                .warning
                .opacity(branch_fill_alpha),
        ],
        branch_strokes: [
            theme.tokens.colors.status.info.opacity(branch_stroke_alpha),
            theme
                .tokens
                .colors
                .status
                .success
                .opacity(branch_stroke_alpha),
            theme
                .tokens
                .colors
                .status
                .error
                .opacity(branch_stroke_alpha),
            theme
                .tokens
                .colors
                .status
                .warning
                .opacity(branch_stroke_alpha),
        ],
    }
}

fn build_fan_chart_geometry(pedigree: &PedigreeTree) -> FanChartGeometry {
    let ancestor_rings = pedigree.generations.saturating_sub(1);
    let outer_radius = 240.0 + ancestor_rings as f32 * 44.0;
    let origin = NodePoint::new(0.0, outer_radius * 0.56);
    let left_angle = FAN_LEFT_ANGLE;
    let right_angle = FAN_RIGHT_ANGLE;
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

fn fan_world_bounds(geometry: &FanChartGeometry) -> FanWorldBounds {
    let mut bounds = FanWorldBounds {
        min: NodePoint::new(
            geometry.origin.x - geometry.outer_radius - 22.0,
            geometry.origin.y - geometry.outer_radius - 28.0,
        ),
        max: NodePoint::new(
            geometry.origin.x + geometry.outer_radius + 22.0,
            geometry.origin.y + geometry.outer_radius * 0.56 + 28.0,
        ),
    };

    let root_pad = geometry.core_radius * 1.08;
    bounds.min.x = bounds.min.x.min(geometry.origin.x - root_pad);
    bounds.max.x = bounds.max.x.max(geometry.origin.x + root_pad);
    bounds.min.y = bounds.min.y.min(geometry.origin.y - root_pad);
    bounds.max.y = bounds.max.y.max(geometry.origin.y + root_pad);

    for sector in &geometry.sectors {
        let Some(metrics) = fan_label_metrics(sector) else {
            continue;
        };
        let half_w = metrics.axis_width * 0.5 + 6.0;
        let half_h = metrics.axis_height * 0.5 + 6.0;
        bounds.min.x = bounds.min.x.min(sector.label_anchor.x - half_w);
        bounds.max.x = bounds.max.x.max(sector.label_anchor.x + half_w);
        bounds.min.y = bounds.min.y.min(sector.label_anchor.y - half_h);
        bounds.max.y = bounds.max.y.max(sector.label_anchor.y + half_h);
    }

    bounds
}

fn fan_ring_inner(geometry: &FanChartGeometry, ring: u32) -> f32 {
    if ring == 0 || geometry.ancestor_rings == 0 {
        geometry.core_radius
    } else {
        let ring_step = (geometry.outer_radius - geometry.core_radius - FAN_RING_GAP)
            / geometry.ancestor_rings as f32;
        geometry.core_radius + FAN_RING_GAP + (ring - 1) as f32 * ring_step
    }
}

fn fan_ring_outer(geometry: &FanChartGeometry, ring: u32) -> f32 {
    if ring == 0 || geometry.ancestor_rings == 0 {
        geometry.core_radius
    } else {
        let ring_step = (geometry.outer_radius - geometry.core_radius - FAN_RING_GAP)
            / geometry.ancestor_rings as f32;
        geometry.core_radius + FAN_RING_GAP + ring as f32 * ring_step
    }
}

fn angle_for_slot_boundary(
    boundary: u32,
    total_slots: u32,
    left_angle: f32,
    right_angle: f32,
) -> f32 {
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

fn fan_label_metrics(sector: &FanSectorGeometry) -> Option<FanLabelMetrics> {
    let ring_thickness = (sector.outer_radius - sector.inner_radius).max(0.0);
    let arc_span = sector.angle_span.abs() * sector.label_radius;
    if ring_thickness < 14.0 || arc_span < 16.0 {
        return None;
    }

    let density = if arc_span < 22.0 {
        FanLabelDensity::Hidden
    } else if arc_span < 36.0 || ring_thickness < 22.0 {
        FanLabelDensity::Initials
    } else if arc_span < 62.0 {
        FanLabelDensity::Compact
    } else {
        FanLabelDensity::Full
    };
    if density == FanLabelDensity::Hidden {
        return None;
    }

    let font_size = match density {
        FanLabelDensity::Initials => (ring_thickness * 0.34).clamp(10.0, 14.0),
        FanLabelDensity::Compact => (ring_thickness * 0.24).clamp(9.5, 13.0),
        FanLabelDensity::Full => (ring_thickness * 0.22).clamp(9.8, 13.5),
        FanLabelDensity::Hidden => return None,
    };
    let line_height = font_size * 1.08;
    let block_width = match density {
        FanLabelDensity::Initials => (ring_thickness * 0.66).clamp(18.0, 30.0),
        FanLabelDensity::Compact => (ring_thickness * 0.84).clamp(28.0, 54.0),
        FanLabelDensity::Full => (ring_thickness * 0.90).clamp(34.0, 60.0),
        FanLabelDensity::Hidden => return None,
    };
    let block_height = match density {
        FanLabelDensity::Initials => (arc_span * 0.36).clamp(18.0, 26.0),
        FanLabelDensity::Compact => (arc_span * 0.52).clamp(24.0, 58.0),
        FanLabelDensity::Full => (arc_span * 0.64).clamp(30.0, 92.0),
        FanLabelDensity::Hidden => return None,
    };
    let rotation_deg = fan_label_rotation_deg(sector.mid_angle);
    let (axis_width, axis_height) = rotated_box_size(block_width, block_height, rotation_deg);

    Some(FanLabelMetrics {
        density,
        block_width,
        block_height,
        font_size,
        line_height,
        rotation_deg,
        axis_width: axis_width + 8.0,
        axis_height: axis_height + 8.0,
    })
}

fn fan_label_rotation_deg(mid_angle: f32) -> f32 {
    // Keep fan labels upright while following radial wedges from center to outside.
    let mut deg = 180.0 - mid_angle.to_degrees();
    while deg <= -90.0 {
        deg += 180.0;
    }
    while deg > 90.0 {
        deg -= 180.0;
    }
    deg
}

fn rotated_box_size(width: f32, height: f32, rotation_deg: f32) -> (f32, f32) {
    let radians = rotation_deg.to_radians().abs();
    let sin = radians.sin().abs();
    let cos = radians.cos().abs();
    (width * cos + height * sin, width * sin + height * cos)
}

fn paint_polygon(
    window: &mut Window,
    points: &[NodePoint],
    to_canvas: &impl Fn(NodePoint) -> gpui::Point<gpui::Pixels>,
    fill: gpui::Rgba,
    stroke: Option<(gpui::Rgba, f32)>,
) {
    if points.len() < 3 {
        return;
    }

    let mut fill_builder = PathBuilder::fill();
    for (index, point_value) in points.iter().copied().enumerate() {
        let canvas_point = to_canvas(point_value);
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
            let canvas_point = to_canvas(point_value);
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

fn paint_polyline(
    window: &mut Window,
    points: &[NodePoint],
    to_canvas: &impl Fn(NodePoint) -> gpui::Point<gpui::Pixels>,
    color: gpui::Rgba,
    width: f32,
) {
    if points.len() < 2 {
        return;
    }
    let mut builder = PathBuilder::stroke(px(width.max(0.4)));
    for (index, point_value) in points.iter().copied().enumerate() {
        let canvas_point = to_canvas(point_value);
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

fn sector_polygon_points(
    center: NodePoint,
    inner_radius: f32,
    outer_radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> Vec<NodePoint> {
    let arc_len = (outer_radius * (start_angle - end_angle).abs()).max(1.0);
    let steps = ((arc_len / 22.0).ceil() as usize).clamp(5, 24);
    let mut points = sample_arc(center, outer_radius, start_angle, end_angle, steps);
    let mut inner_points = sample_arc(center, inner_radius, end_angle, start_angle, steps);
    points.append(&mut inner_points);
    points
}

fn arc_polyline_points(
    center: NodePoint,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> Vec<NodePoint> {
    let arc_len = (radius * (start_angle - end_angle).abs()).max(1.0);
    let steps = ((arc_len / 22.0).ceil() as usize).clamp(5, 24);
    sample_arc(center, radius, start_angle, end_angle, steps)
}

fn circle_polygon_points(center: NodePoint, radius: f32, steps: usize) -> Vec<NodePoint> {
    let steps = steps.max(16);
    (0..steps)
        .map(|idx| {
            let angle = (idx as f32 / steps as f32) * PI * 2.0;
            polar_point(center, radius, angle)
        })
        .collect()
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn sector_svg_path(
    center: NodePoint,
    bounds: FanWorldBounds,
    inner_radius: f32,
    outer_radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> String {
    let points = sector_polygon_points(center, inner_radius, outer_radius, start_angle, end_angle);
    polygon_svg_path(&points, bounds)
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn arc_svg_path(
    center: NodePoint,
    bounds: FanWorldBounds,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> String {
    let points = arc_polyline_points(center, radius, start_angle, end_angle);
    let mut path = String::new();
    if let Some(first) = points.first().copied() {
        let first = fan_svg_point(first, bounds);
        let _ = write!(path, "M {:.2} {:.2}", first.x, first.y);
        for point_value in &points[1..] {
            let point_value = fan_svg_point(*point_value, bounds);
            let _ = write!(path, " L {:.2} {:.2}", point_value.x, point_value.y);
        }
    }
    path
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn polygon_svg_path(points: &[NodePoint], bounds: FanWorldBounds) -> String {
    let mut path = String::new();
    if let Some(first) = points.first().copied() {
        let first = fan_svg_point(first, bounds);
        let _ = write!(path, "M {:.2} {:.2}", first.x, first.y);
        for point_value in &points[1..] {
            let point_value = fan_svg_point(*point_value, bounds);
            let _ = write!(path, " L {:.2} {:.2}", point_value.x, point_value.y);
        }
        path.push_str(" Z");
    }
    path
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

fn fan_svg_point(point_value: NodePoint, bounds: FanWorldBounds) -> NodePoint {
    NodePoint::new(point_value.x - bounds.min.x, point_value.y - bounds.min.y)
}

fn wrap_name_lines_with_limit(name: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let max_chars = max_chars.max(3);
    let max_lines = max_lines.max(1);
    let parts = name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut index = 0usize;

    for _ in 0..max_lines {
        if index >= parts.len() {
            break;
        }

        let mut line = String::new();
        while index < parts.len() {
            let word = parts[index];
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };

            if candidate.chars().count() <= max_chars {
                line = candidate;
                index += 1;
                continue;
            }

            if line.is_empty() {
                line = ellipsize(word, max_chars);
                index += 1;
            }
            break;
        }

        if !line.is_empty() {
            lines.push(line);
        }
    }

    if index < parts.len()
        && let Some(last) = lines.last_mut()
    {
        *last = ellipsize(last, max_chars);
    }

    lines
}

fn ellipsize(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let mut clipped = text
        .chars()
        .take(max_chars.saturating_sub(1))
        .collect::<String>();
    clipped.push('…');
    clipped
}

fn initials_for_label(name: &str) -> String {
    let mut initials = String::new();
    for part in name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
    {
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

fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

// ── Fan label SVG cache helpers ──────────────────────────────────────────────

/// Stable 64-bit key for a sector's label content.
fn fan_label_cache_key(slot: u32, name: &str, years: Option<&str>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    slot.hash(&mut hasher);
    name.hash(&mut hasher);
    years.hash(&mut hasher);
    Hasher::finish(&hasher)
}

/// Split a full name into (given_names, SURNAME).
/// The last whitespace-separated token is treated as the surname.
fn split_name_for_label(name: &str) -> (Option<String>, String) {
    let mut words: Vec<&str> = name.split_whitespace().collect();
    if words.is_empty() {
        return (None, String::new());
    }
    let surname = words.pop().unwrap().to_uppercase();
    if words.is_empty() {
        (None, surname)
    } else {
        (Some(words.join(" ")), surname)
    }
}

/// Build SVG bytes for a single sector label.
/// The SVG is centred at origin with viewBox = (−bw/2, −bh/2, bw, bh).
/// Lines: [given names (regular)] / [SURNAME (bold)] / [dates (smaller)].
fn build_sector_label_svg(sector: &FanSectorGeometry, metrics: &FanLabelMetrics) -> Vec<u8> {
    let bw = metrics.block_width;
    let bh = metrics.block_height;
    let fs = metrics.font_size;
    let lh = metrics.line_height * 1.1; // slight extra spacing

    struct Line {
        text: String,
        size: f32,
        bold: bool,
    }

    let mut lines: Vec<Line> = Vec::new();

    match metrics.density {
        FanLabelDensity::Initials => {
            let init = initials_for_label(&sector.name);
            lines.push(Line {
                text: init,
                size: (fs * 1.05).clamp(10.0, 15.0),
                bold: false,
            });
        }
        FanLabelDensity::Compact => {
            // One-line abbreviated name: just the surname in caps.
            let (_, surname) = split_name_for_label(&sector.name);
            if !surname.is_empty() {
                lines.push(Line {
                    text: surname,
                    size: fs,
                    bold: true,
                });
            } else {
                let char_limit = ((bw / fs) * 2.2).floor().clamp(6.0, 20.0) as usize;
                let name_lines = wrap_name_lines_with_limit(&sector.name, char_limit, 2);
                for l in name_lines {
                    lines.push(Line {
                        text: l,
                        size: fs,
                        bold: false,
                    });
                }
            }
        }
        FanLabelDensity::Full => {
            let (given, surname) = split_name_for_label(&sector.name);
            let char_limit = ((bw / fs) * 2.2).floor().clamp(6.0, 22.0) as usize;
            if let Some(g) = given.filter(|s| !s.is_empty()) {
                let given_size = (fs * 0.88).max(7.5);
                let wrapped = wrap_name_lines_with_limit(&g, char_limit, 1);
                for l in wrapped {
                    lines.push(Line {
                        text: l,
                        size: given_size,
                        bold: false,
                    });
                }
            }
            if !surname.is_empty() {
                lines.push(Line {
                    text: surname,
                    size: fs,
                    bold: true,
                });
            }
            if let Some(years) = &sector.years_label {
                let date_size = (fs * 0.80).max(7.0);
                // Only add dates if there is still vertical room.
                let used_h = (lines.len() as f32) * lh;
                if bh - used_h >= date_size * 1.2 {
                    lines.push(Line {
                        text: years.clone(),
                        size: date_size,
                        bold: false,
                    });
                }
            }
        }
        FanLabelDensity::Hidden => {}
    }

    if lines.is_empty() {
        return b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec();
    }

    let n = lines.len();
    let total_span = (n.saturating_sub(1)) as f32 * lh;
    let first_y = -total_span * 0.5;

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.2} {:.2} {:.2} {:.2}">"#,
        -bw / 2.0,
        -bh / 2.0,
        bw,
        bh
    );
    for (i, line) in lines.iter().enumerate() {
        let y = first_y + i as f32 * lh;
        let weight = if line.bold { "700" } else { "400" };
        svg.push_str(&format!(
            r#"<text x="0" y="{:.2}" font-family="Helvetica Neue,Arial,sans-serif" font-size="{:.2}" font-weight="{}" text-anchor="middle" dominant-baseline="central">{}</text>"#,
            y,
            line.size,
            weight,
            xml_escape(&line.text)
        ));
    }
    svg.push_str("</svg>");
    svg.into_bytes()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use familybook::db::tree::{PedigreeLevel, PedigreeNode, PedigreeTree, PersonSummary};
    use gpui::rgb;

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
