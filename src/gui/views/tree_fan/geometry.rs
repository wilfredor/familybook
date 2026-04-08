use std::f32::consts::PI;

use familybook::db::tree::PedigreeTree;

use super::{
    FanChartGeometry, FanSectorGeometry, FanLabelDensity, FanLabelMetrics,
    FanWorldBounds, NodePoint,
    FAN_CORE_RADIUS, FAN_RING_GAP, FAN_LEFT_ANGLE, FAN_RIGHT_ANGLE,
    display_name, person_year_span,
};

pub(super) fn build_fan_chart_geometry(pedigree: &PedigreeTree) -> FanChartGeometry {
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

pub(super) fn fan_world_bounds(geometry: &FanChartGeometry) -> FanWorldBounds {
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

pub(super) fn fan_ring_inner(geometry: &FanChartGeometry, ring: u32) -> f32 {
    if ring == 0 || geometry.ancestor_rings == 0 {
        geometry.core_radius
    } else {
        let ring_step = (geometry.outer_radius - geometry.core_radius - FAN_RING_GAP)
            / geometry.ancestor_rings as f32;
        geometry.core_radius + FAN_RING_GAP + (ring - 1) as f32 * ring_step
    }
}

pub(super) fn fan_ring_outer(geometry: &FanChartGeometry, ring: u32) -> f32 {
    if ring == 0 || geometry.ancestor_rings == 0 {
        geometry.core_radius
    } else {
        let ring_step = (geometry.outer_radius - geometry.core_radius - FAN_RING_GAP)
            / geometry.ancestor_rings as f32;
        geometry.core_radius + FAN_RING_GAP + ring as f32 * ring_step
    }
}

pub(super) fn angle_for_slot_boundary(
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

pub(super) fn branch_bucket_for_slot(slot_index: u32, total_slots: u32) -> usize {
    if total_slots <= 1 {
        0
    } else if total_slots == 2 {
        if slot_index == 0 { 0 } else { 3 }
    } else {
        ((slot_index * 4) / total_slots).min(3) as usize
    }
}

pub(super) fn fan_label_metrics(sector: &FanSectorGeometry) -> Option<FanLabelMetrics> {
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

pub(super) fn fan_label_rotation_deg(mid_angle: f32) -> f32 {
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

pub(super) fn sector_polygon_points(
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

pub(super) fn arc_polyline_points(
    center: NodePoint,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> Vec<NodePoint> {
    let arc_len = (radius * (start_angle - end_angle).abs()).max(1.0);
    let steps = ((arc_len / 22.0).ceil() as usize).clamp(5, 24);
    sample_arc(center, radius, start_angle, end_angle, steps)
}

pub(super) fn circle_polygon_points(center: NodePoint, radius: f32, steps: usize) -> Vec<NodePoint> {
    let steps = steps.max(16);
    (0..steps)
        .map(|idx| {
            let angle = (idx as f32 / steps as f32) * PI * 2.0;
            polar_point(center, radius, angle)
        })
        .collect()
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
pub(super) fn sector_svg_path(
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
pub(super) fn arc_svg_path(
    center: NodePoint,
    bounds: FanWorldBounds,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> String {
    use std::fmt::Write as _;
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
    use std::fmt::Write as _;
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

pub(super) fn fan_svg_point(point_value: NodePoint, bounds: FanWorldBounds) -> NodePoint {
    NodePoint::new(point_value.x - bounds.min.x, point_value.y - bounds.min.y)
}
