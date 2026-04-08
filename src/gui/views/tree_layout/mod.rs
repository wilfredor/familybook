use std::collections::HashMap;
use std::sync::Arc;

use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};

use super::tree_helpers::{
    dedupe_edges, display_name, family_level_nodes, pedigree_slot_x, person_year_span,
};
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualEdge, VisualNode};
use crate::gui::{CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, H_SPACING, V_SPACING};

mod engine;
mod nodes;

pub(crate) use engine::{layout_from_sources, reflow_graph_layout};
pub(crate) use nodes::insert_node;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;

    use familybook::db::tree::{FamilyTree, PersonSummary};

    fn test_node(person_id: &str, x: f32, y: f32) -> VisualNode {
        VisualNode {
            person_id: person_id.to_string(),
            name: person_id.to_string(),
            center: NodePoint::new(x, y),
            role: NodeRole::Ancestor,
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

    fn test_person(person_id: &str, name: &str) -> PersonSummary {
        PersonSummary {
            person_id: person_id.to_string(),
            name: Some(name.to_string()),
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 0,
            portrait_url: None,
            has_parents: false,
            has_children: false,
            has_spouse: true,
        }
    }

    #[test]
    fn reflow_does_not_panic_on_min_generation_bucket() {
        let mut layout = GraphLayout {
            nodes: vec![
                // Large negative Y saturates generation bucketing to i32::MIN.
                test_node("a", 0.0, -1.0e20),
                test_node("b", 100.0, 0.0),
            ],
            edges: Vec::new(),
            family_brackets: Vec::new(),
            sibling_groups: Vec::new(),
        };

        reflow_graph_layout(&mut layout, 1.0, 1200.0);

        for node in &layout.nodes {
            assert!(node.center.x.is_finite());
            assert!(node.center.y.is_finite());
        }
    }

    #[test]
    fn reflow_separates_overlapping_cards_on_the_same_row() {
        let mut layout = GraphLayout {
            nodes: vec![
                test_node("a", 0.0, 0.0),
                test_node("b", 40.0, 0.0),
                test_node("c", 80.0, 0.0),
            ],
            edges: Vec::new(),
            family_brackets: Vec::new(),
            sibling_groups: Vec::new(),
        };

        reflow_graph_layout(&mut layout, 1.0, 1200.0);

        let mut xs: Vec<f32> = layout.nodes.iter().map(|node| node.center.x).collect();
        xs.sort_by(|left, right| left.total_cmp(right));
        for window in xs.windows(2) {
            assert!(window[1] - window[0] >= CARD_W + 12.0);
        }
    }

    #[test]
    fn reflow_groups_parent_pairs_by_child_order_to_avoid_crossings() {
        let mut layout = GraphLayout {
            nodes: vec![
                test_node("aj", -345.0, -2.0 * V_SPACING),
                test_node("pd", -115.0, -2.0 * V_SPACING),
                test_node("jd", 115.0, -2.0 * V_SPACING),
                test_node("me", 345.0, -2.0 * V_SPACING),
                test_node("justino", -180.0, -V_SPACING),
                test_node("maria_antonia", 180.0, -V_SPACING),
            ],
            edges: Vec::new(),
            family_brackets: vec![(0, 2, vec![4]), (1, 3, vec![5])],
            sibling_groups: Vec::new(),
        };

        reflow_graph_layout(&mut layout, 1.0, 1200.0);

        let mut ordered_ids: Vec<(&str, f32)> = layout
            .nodes
            .iter()
            .filter(|node| matches!(node.person_id.as_str(), "aj" | "pd" | "jd" | "me"))
            .map(|node| (node.person_id.as_str(), node.center.x))
            .collect();
        ordered_ids.sort_by(|left, right| left.1.total_cmp(&right.1));
        let ordered_ids: Vec<&str> = ordered_ids
            .iter()
            .map(|(person_id, _)| *person_id)
            .collect();

        let aj_pos = ordered_ids
            .iter()
            .position(|person_id| *person_id == "aj")
            .unwrap();
        let jd_pos = ordered_ids
            .iter()
            .position(|person_id| *person_id == "jd")
            .unwrap();
        let pd_pos = ordered_ids
            .iter()
            .position(|person_id| *person_id == "pd")
            .unwrap();
        let me_pos = ordered_ids
            .iter()
            .position(|person_id| *person_id == "me")
            .unwrap();

        assert_eq!(aj_pos.abs_diff(jd_pos), 1);
        assert_eq!(pd_pos.abs_diff(me_pos), 1);
        assert!(aj_pos.max(jd_pos) < pd_pos.min(me_pos));
    }

    #[test]
    fn layout_keeps_spouse_edge_when_selected_spouse_is_already_visible() {
        let child = test_person("child", "Child");
        let father = test_person("father", "Father");
        let mother = test_person("mother", "Mother");
        let family_tree = Arc::new(FamilyTree {
            root_person_id: child.person_id.clone(),
            root: child.clone(),
            levels: Vec::new(),
            child_coparent_by_child_id: HashMap::new(),
            preferred_spouse_id: None,
        });

        let mut ancestors_map = HashMap::new();
        ancestors_map.insert(
            child.person_id.clone(),
            vec![father.clone(), mother.clone()],
        );

        let mut spouses_map = HashMap::new();
        spouses_map.insert(father.person_id.clone(), vec![mother.clone()]);

        let layout = layout_from_sources(
            None,
            Some(&family_tree),
            &HashMap::new(),
            &ancestors_map,
            &HashMap::new(),
            &spouses_map,
            &HashMap::new(),
            None,
        )
        .expect("layout");

        let father_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "father")
            .expect("father visible");
        let mother_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "mother")
            .expect("mother visible");

        assert!(layout.edges.iter().any(|edge| {
            matches!(edge.role, EdgeRole::Spouse)
                && ((edge.from == father_idx && edge.to == mother_idx)
                    || (edge.from == mother_idx && edge.to == father_idx))
        }));
    }

    #[test]
    fn layout_keeps_family_bracket_when_selected_spouse_is_already_visible() {
        let child = test_person("child", "Child");
        let father = test_person("father", "Father");
        let mother = test_person("mother", "Mother");
        let half_sibling = test_person("half_sibling", "Half Sibling");
        let family_tree = Arc::new(FamilyTree {
            root_person_id: child.person_id.clone(),
            root: child.clone(),
            levels: Vec::new(),
            child_coparent_by_child_id: HashMap::new(),
            preferred_spouse_id: None,
        });

        let mut ancestors_map = HashMap::new();
        ancestors_map.insert(
            child.person_id.clone(),
            vec![father.clone(), mother.clone()],
        );

        let mut spouses_map = HashMap::new();
        spouses_map.insert(father.person_id.clone(), vec![mother.clone()]);

        let mut couple_children_map = HashMap::new();
        couple_children_map.insert(
            father.person_id.clone(),
            HashMap::from([(mother.person_id.clone(), vec![half_sibling.clone()])]),
        );

        let layout = layout_from_sources(
            None,
            Some(&family_tree),
            &HashMap::new(),
            &ancestors_map,
            &HashMap::new(),
            &spouses_map,
            &couple_children_map,
            None,
        )
        .expect("layout");

        let father_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "father")
            .expect("father visible");
        let mother_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "mother")
            .expect("mother visible");
        let half_sibling_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "half_sibling")
            .expect("shared child visible");

        assert!(
            layout
                .family_brackets
                .iter()
                .any(|(left, right, children)| {
                    ((*left == father_idx && *right == mother_idx)
                        || (*left == mother_idx && *right == father_idx))
                        && children.contains(&half_sibling_idx)
                })
        );
    }

    #[test]
    fn layout_renders_spouse_for_parent_revealed_by_previous_spouse_expansion() {
        let root = test_person("root", "Root");
        let root_spouse = test_person("root_spouse", "Root Spouse");
        let parent = test_person("parent", "Parent");
        let coparent = test_person("coparent", "Coparent");
        let later_spouse = test_person("later_spouse", "Later Spouse");
        let family_tree = Arc::new(FamilyTree {
            root_person_id: root.person_id.clone(),
            root: root.clone(),
            levels: Vec::new(),
            child_coparent_by_child_id: HashMap::new(),
            preferred_spouse_id: None,
        });

        let mut spouses_map = HashMap::new();
        spouses_map.insert(root.person_id.clone(), vec![root_spouse.clone()]);
        spouses_map.insert(parent.person_id.clone(), vec![later_spouse.clone()]);

        let mut ancestors_map = HashMap::new();
        ancestors_map.insert(
            root_spouse.person_id.clone(),
            vec![parent.clone(), coparent.clone()],
        );

        let layout = layout_from_sources(
            None,
            Some(&family_tree),
            &HashMap::new(),
            &ancestors_map,
            &HashMap::new(),
            &spouses_map,
            &HashMap::new(),
            None,
        )
        .expect("layout");

        let parent_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "parent")
            .expect("parent visible");
        let later_spouse_idx = layout
            .nodes
            .iter()
            .position(|node| node.person_id == "later_spouse")
            .expect("later spouse visible");

        assert!(layout.edges.iter().any(|edge| {
            matches!(edge.role, EdgeRole::Spouse)
                && ((edge.from == parent_idx && edge.to == later_spouse_idx)
                    || (edge.from == later_spouse_idx && edge.to == parent_idx))
        }));
    }
}
