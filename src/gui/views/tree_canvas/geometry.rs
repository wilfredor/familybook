use std::collections::HashMap;

use crate::gui::V_SPACING;
use crate::gui::views::tree_types::{EdgeRole, GraphLayout, NodePoint};

pub(super) fn bracket_horizontal_extent(mid_x: f32, child_xs: &[f32], padding: f32) -> (f32, f32) {
    let mut left_x = mid_x;
    let mut right_x = mid_x;
    for &child_x in child_xs {
        left_x = left_x.min(child_x);
        right_x = right_x.max(child_x);
    }
    (left_x - padding, right_x + padding)
}

pub(super) fn bracket_arm_curve_points(
    parent_x: f32,
    parent_bottom: f32,
    mid_x: f32,
    bracket_y: f32,
    steps: usize,
) -> Vec<NodePoint> {
    let p0 = NodePoint::new(parent_x, parent_bottom);
    let p1 = NodePoint::new(parent_x, parent_bottom + (bracket_y - parent_bottom) * 0.58);
    let p2 = NodePoint::new(mid_x - (mid_x - parent_x) * 0.38, bracket_y);
    let p3 = NodePoint::new(mid_x, bracket_y);

    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = (i as f32) / (steps as f32);
        let u = 1.0 - t;
        let x =
            u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
        let y =
            u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
        out.push(NodePoint::new(x, y));
    }
    out
}

pub(super) fn strict_layer_offset(layer_idx: usize, layer_count: usize, gap: f32) -> f32 {
    if layer_count <= 1 {
        0.0
    } else {
        (((layer_count - 1) as f32) * 0.5 - layer_idx as f32) * gap
    }
}

pub(super) fn order_pairs_have_inversion(order_pairs: &[(f32, f32)]) -> bool {
    let mut max_bottom_x = f32::NEG_INFINITY;
    for &(_, bottom_x) in order_pairs {
        if bottom_x + 0.01 < max_bottom_x {
            return true;
        }
        max_bottom_x = max_bottom_x.max(bottom_x);
    }
    false
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SharedParentChildBusGroup {
    pub(super) parent_idx: usize,
    pub(super) child_indices: Vec<usize>,
    pub(super) edge_indices: Vec<usize>,
    pub(super) row_key: (i32, i32),
}

pub(super) fn collect_shared_parent_child_bus_groups(
    layout: &GraphLayout,
    bracket_skip_edges: &std::collections::HashSet<(usize, usize)>,
) -> Vec<SharedParentChildBusGroup> {
    let mut grouped: HashMap<(usize, i32), Vec<(usize, usize)>> = HashMap::new();

    for (edge_idx, edge) in layout.edges.iter().enumerate() {
        if !matches!(edge.role, EdgeRole::Child) {
            continue;
        }
        if bracket_skip_edges.contains(&(edge.from, edge.to)) {
            continue;
        }

        let Some(from) = layout.nodes.get(edge.from) else {
            continue;
        };
        let Some(to) = layout.nodes.get(edge.to) else {
            continue;
        };

        let (parent_idx, child_idx, parent_row, child_row) = if from.center.y <= to.center.y {
            (
                edge.from,
                edge.to,
                (from.center.y / V_SPACING).round() as i32,
                (to.center.y / V_SPACING).round() as i32,
            )
        } else {
            (
                edge.to,
                edge.from,
                (to.center.y / V_SPACING).round() as i32,
                (from.center.y / V_SPACING).round() as i32,
            )
        };

        if parent_row == child_row {
            continue;
        }

        grouped
            .entry((parent_idx, child_row))
            .or_default()
            .push((edge_idx, child_idx));
    }

    let mut groups = Vec::new();
    for ((parent_idx, child_row), mut members) in grouped {
        if members.len() < 2 {
            continue;
        }

        members.sort_by(|left, right| {
            layout.nodes[left.1]
                .center
                .x
                .total_cmp(&layout.nodes[right.1].center.x)
                .then_with(|| left.0.cmp(&right.0))
        });

        let parent_row = layout
            .nodes
            .get(parent_idx)
            .map(|node| (node.center.y / V_SPACING).round() as i32)
            .unwrap_or(child_row);
        let row_key = if parent_row <= child_row {
            (parent_row, child_row)
        } else {
            (child_row, parent_row)
        };

        groups.push(SharedParentChildBusGroup {
            parent_idx,
            child_indices: members.iter().map(|(_, child_idx)| *child_idx).collect(),
            edge_indices: members.iter().map(|(edge_idx, _)| *edge_idx).collect(),
            row_key,
        });
    }

    groups.sort_by(|left, right| {
        let left_parent_x = layout
            .nodes
            .get(left.parent_idx)
            .map(|node| node.center.x)
            .unwrap_or_default();
        let right_parent_x = layout
            .nodes
            .get(right.parent_idx)
            .map(|node| node.center.x)
            .unwrap_or_default();
        let left_child_x = left
            .child_indices
            .first()
            .and_then(|idx| layout.nodes.get(*idx))
            .map(|node| node.center.x)
            .unwrap_or(left_parent_x);
        let right_child_x = right
            .child_indices
            .first()
            .and_then(|idx| layout.nodes.get(*idx))
            .map(|node| node.center.x)
            .unwrap_or(right_parent_x);

        left_parent_x
            .total_cmp(&right_parent_x)
            .then_with(|| left_child_x.total_cmp(&right_child_x))
            .then_with(|| left.parent_idx.cmp(&right.parent_idx))
    });
    groups
}

#[cfg(test)]
mod tests {
    use super::{
        bracket_arm_curve_points, bracket_horizontal_extent,
        collect_shared_parent_child_bus_groups, order_pairs_have_inversion, strict_layer_offset,
    };
    use crate::gui::V_SPACING;
    use crate::gui::views::tree_types::{
        EdgeRole, GraphLayout, NodePoint, NodeRole, VisualEdge, VisualNode,
    };

    fn test_node(person_id: &str, x: f32, y: f32, role: NodeRole) -> VisualNode {
        VisualNode {
            person_id: person_id.to_string(),
            name: person_id.to_string(),
            center: NodePoint::new(x, y),
            role,
            is_stub: false,
            gender: None,
            has_portrait: false,
            portrait_url: None,
            years_label: None,
            has_parents: false,
            has_children: false,
            has_spouse: false,
        }
    }

    fn orthogonal_single_child_bracket_segments(
        rx: f32,
        sx: f32,
        root_bottom: f32,
        spouse_bottom: f32,
        mid_x: f32,
        bracket_y: f32,
        bus_y: f32,
        child_x: f32,
        child_top: f32,
    ) -> Vec<(NodePoint, NodePoint)> {
        vec![
            (
                NodePoint::new(rx, root_bottom),
                NodePoint::new(rx, bracket_y),
            ),
            (
                NodePoint::new(rx, bracket_y),
                NodePoint::new(mid_x, bracket_y),
            ),
            (
                NodePoint::new(sx, spouse_bottom),
                NodePoint::new(sx, bracket_y),
            ),
            (
                NodePoint::new(sx, bracket_y),
                NodePoint::new(mid_x, bracket_y),
            ),
            (
                NodePoint::new(mid_x, bracket_y),
                NodePoint::new(mid_x, bus_y),
            ),
            (NodePoint::new(mid_x, bus_y), NodePoint::new(child_x, bus_y)),
            (
                NodePoint::new(child_x, bus_y),
                NodePoint::new(child_x, child_top),
            ),
        ]
    }

    fn proper_axis_aligned_intersection(
        a0: NodePoint,
        a1: NodePoint,
        b0: NodePoint,
        b1: NodePoint,
    ) -> bool {
        let a_vertical = (a0.x - a1.x).abs() < 0.001;
        let b_vertical = (b0.x - b1.x).abs() < 0.001;
        if a_vertical == b_vertical {
            return false;
        }

        let (vertical0, vertical1, horizontal0, horizontal1) = if a_vertical {
            (a0, a1, b0, b1)
        } else {
            (b0, b1, a0, a1)
        };
        let vx = vertical0.x;
        let hy = horizontal0.y;
        let v_top = vertical0.y.min(vertical1.y);
        let v_bottom = vertical0.y.max(vertical1.y);
        let h_left = horizontal0.x.min(horizontal1.x);
        let h_right = horizontal0.x.max(horizontal1.x);

        vx > h_left + 0.001 && vx < h_right - 0.001 && hy > v_top + 0.001 && hy < v_bottom - 0.001
    }

    #[test]
    fn bracket_extent_includes_midpoint_for_single_child() {
        let (left_x, right_x) = bracket_horizontal_extent(120.0, &[280.0], 12.0);

        assert_eq!(left_x, 108.0);
        assert_eq!(right_x, 292.0);
    }

    #[test]
    fn bracket_extent_covers_outer_children_when_midpoint_is_inside_span() {
        let (left_x, right_x) = bracket_horizontal_extent(200.0, &[140.0, 260.0], 12.0);

        assert_eq!(left_x, 128.0);
        assert_eq!(right_x, 272.0);
    }

    #[test]
    fn bracket_arm_curve_stays_inside_horizontal_bounds() {
        let left_to_mid = bracket_arm_curve_points(-115.0, 0.0, -230.0, 96.0, 10);
        let right_to_mid = bracket_arm_curve_points(115.0, 0.0, 230.0, 96.0, 10);

        for point in left_to_mid {
            assert!((-230.0..=-115.0).contains(&point.x));
            assert!((0.0..=96.0).contains(&point.y));
        }

        for point in right_to_mid {
            assert!((115.0..=230.0).contains(&point.x));
            assert!((0.0..=96.0).contains(&point.y));
        }
    }

    #[test]
    fn strict_layer_offset_orders_layers_monotonically() {
        let gap = 40.0;

        assert_eq!(strict_layer_offset(0, 2, gap), 20.0);
        assert_eq!(strict_layer_offset(1, 2, gap), -20.0);
        assert_eq!(strict_layer_offset(0, 3, gap), 40.0);
        assert_eq!(strict_layer_offset(1, 3, gap), 0.0);
        assert_eq!(strict_layer_offset(2, 3, gap), -40.0);
    }

    #[test]
    fn order_pairs_have_inversion_detects_crossed_band_order() {
        assert!(!order_pairs_have_inversion(&[(0.0, 10.0), (20.0, 30.0)]));
        assert!(order_pairs_have_inversion(&[(0.0, 30.0), (20.0, 10.0)]));
    }

    #[test]
    fn shared_parent_child_bus_groups_multi_child_edges_for_one_parent() {
        let layout = GraphLayout {
            nodes: vec![
                test_node("parent", 0.0, 0.0, NodeRole::Root),
                test_node("left", -230.0, V_SPACING, NodeRole::Child),
                test_node("mid", 0.0, V_SPACING, NodeRole::Child),
                test_node("right", 230.0, V_SPACING, NodeRole::Child),
                test_node("other_parent", 460.0, 0.0, NodeRole::Root),
                test_node("only_child", 460.0, V_SPACING, NodeRole::Child),
            ],
            edges: vec![
                VisualEdge {
                    from: 0,
                    to: 1,
                    role: EdgeRole::Child,
                },
                VisualEdge {
                    from: 0,
                    to: 2,
                    role: EdgeRole::Child,
                },
                VisualEdge {
                    from: 0,
                    to: 3,
                    role: EdgeRole::Child,
                },
                VisualEdge {
                    from: 4,
                    to: 5,
                    role: EdgeRole::Child,
                },
            ],
            family_brackets: Vec::new(),
            sibling_groups: Vec::new(),
        };

        let groups = collect_shared_parent_child_bus_groups(&layout, &Default::default());

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].parent_idx, 0);
        assert_eq!(groups[0].child_indices, vec![1, 2, 3]);
        assert_eq!(groups[0].edge_indices, vec![0, 1, 2]);
        assert_eq!(groups[0].row_key, (0, 1));
    }

    #[test]
    fn shared_parent_child_bus_groups_ignore_bracket_replaced_edges() {
        let layout = GraphLayout {
            nodes: vec![
                test_node("root", 0.0, 0.0, NodeRole::Root),
                test_node("spouse", 230.0, 0.0, NodeRole::Spouse),
                test_node("left", -115.0, V_SPACING, NodeRole::Child),
                test_node("right", 115.0, V_SPACING, NodeRole::Child),
            ],
            edges: vec![
                VisualEdge {
                    from: 0,
                    to: 2,
                    role: EdgeRole::Child,
                },
                VisualEdge {
                    from: 0,
                    to: 3,
                    role: EdgeRole::Child,
                },
                VisualEdge {
                    from: 1,
                    to: 2,
                    role: EdgeRole::Child,
                },
                VisualEdge {
                    from: 1,
                    to: 3,
                    role: EdgeRole::Child,
                },
            ],
            family_brackets: vec![(0, 1, vec![2, 3])],
            sibling_groups: Vec::new(),
        };

        let mut bracket_skip = std::collections::HashSet::new();
        bracket_skip.insert((0, 2));
        bracket_skip.insert((2, 0));
        bracket_skip.insert((0, 3));
        bracket_skip.insert((3, 0));
        bracket_skip.insert((1, 2));
        bracket_skip.insert((2, 1));
        bracket_skip.insert((1, 3));
        bracket_skip.insert((3, 1));

        let groups = collect_shared_parent_child_bus_groups(&layout, &bracket_skip);

        assert!(groups.is_empty());
    }

    #[test]
    fn layered_orthogonal_brackets_do_not_cross_when_parent_pairs_interleave() {
        let base_bracket_y = 60.0;
        let base_bus_y = 150.0;
        let gap = 40.0;
        let left_offset = strict_layer_offset(0, 2, gap);
        let right_offset = strict_layer_offset(1, 2, gap);

        let left_segments = orthogonal_single_child_bracket_segments(
            -345.0,
            115.0,
            0.0,
            0.0,
            -115.0,
            base_bracket_y + left_offset,
            base_bus_y + left_offset,
            -180.0,
            220.0,
        );
        let right_segments = orthogonal_single_child_bracket_segments(
            -115.0,
            345.0,
            0.0,
            0.0,
            115.0,
            base_bracket_y + right_offset,
            base_bus_y + right_offset,
            180.0,
            220.0,
        );

        for (a0, a1) in &left_segments {
            for (b0, b1) in &right_segments {
                assert!(!proper_axis_aligned_intersection(*a0, *a1, *b0, *b1));
            }
        }
    }
}
