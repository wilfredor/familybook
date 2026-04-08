use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use gpui::{PathBuilder, Window, point, px};

use super::{FanChartGeometry, FanWorldBounds, FanPalette, FAN_RING_GAP, NodePoint, FanChartStyle};
use super::perf::{fan_perf_enabled, fan_perf_with_stats};
use super::geometry::{
    build_fan_chart_geometry, fan_world_bounds, fan_ring_inner, fan_ring_outer,
    angle_for_slot_boundary, branch_bucket_for_slot,
    sector_polygon_points, arc_polyline_points, circle_polygon_points,
};
use familybook::db::tree::PedigreeTree;

#[derive(Clone)]
struct FanGeometryCacheEntry {
    key: usize,
    geometry: Arc<FanChartGeometry>,
    bounds: FanWorldBounds,
}

thread_local! {
    static FAN_GEOMETRY_CACHE: RefCell<Option<FanGeometryCacheEntry>> = const { RefCell::new(None) };
}

pub(super) fn fan_cached_geometry(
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

pub(super) fn paint_fan_canvas_scene(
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
        use std::f32::consts::PI;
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
