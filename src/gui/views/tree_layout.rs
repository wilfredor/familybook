use std::collections::HashMap;
use std::sync::Arc;

use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};

use crate::gui::{H_SPACING, V_SPACING, CARD_W, CARD_H, CARD_TOP_OFFSET, CARD_BOT_OFFSET};
use super::tree_helpers::{
    dedupe_edges, display_name, family_level_nodes, person_year_span, pedigree_slot_x,
};
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualEdge, VisualNode};

pub(crate) fn layout_from_sources(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
    siblings_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    ancestors_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    children_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    active_spouse_id: Option<&str>,
) -> Option<GraphLayout> {
    let root = pedigree
        .as_ref()
        .map(|tree| tree.root.clone())
        .or_else(|| family_tree.as_ref().map(|tree| tree.root.clone()))?;

    let mut nodes = Vec::new();
    let mut node_index_by_id: HashMap<String, usize> = HashMap::new();
    let mut slot_person_by_id: HashMap<u32, String> = HashMap::new();
    let mut edges = Vec::new();

    let root_idx = insert_node(
        &mut nodes,
        &mut node_index_by_id,
        &root,
        NodePoint::new(0.0, 0.0),
        NodeRole::Root,
    );

    if let Some(pedigree) = pedigree {
        let max_gen = pedigree.generations;
        for level in &pedigree.levels {
            for node in level.nodes.iter() {
                let x = pedigree_slot_x(node.slot, level.generation, max_gen);
                let y = -(level.generation as f32) * V_SPACING;
                let role = if node.person.person_id == root.person_id {
                    NodeRole::Root
                } else {
                    NodeRole::Ancestor
                };
                let index = insert_node(
                    &mut nodes,
                    &mut node_index_by_id,
                    &node.person,
                    NodePoint::new(x, y),
                    role,
                );
                slot_person_by_id.insert(node.slot, nodes[index].person_id.clone());
            }
        }

        for edge in &pedigree.edges {
            let Some(from_id) = slot_person_by_id.get(&edge.from) else {
                continue;
            };
            let Some(to_id) = slot_person_by_id.get(&edge.to) else {
                continue;
            };
            let Some(from_idx) = node_index_by_id.get(from_id).copied() else {
                continue;
            };
            let Some(to_idx) = node_index_by_id.get(to_id).copied() else {
                continue;
            };
            if from_idx != to_idx {
                edges.push(VisualEdge {
                    from: from_idx,
                    to: to_idx,
                    role: EdgeRole::Parent,
                });
            }
        }
    }

    let mut family_brackets: Vec<(usize, usize, Vec<usize>)> = Vec::new();
    let mut spouse_ids = Vec::new();
    let mut spouse_x_by_id: HashMap<String, f32> = HashMap::new();
    if let Some(family) = family_tree {
        let all_spouses = family_level_nodes(family, "spouse");
        // Show only the active spouse, or all if active_spouse_id is None.
        let spouses: Vec<&PersonSummary> = if let Some(active_id) = active_spouse_id {
            all_spouses.iter().filter(|s| s.person_id == active_id).collect()
        } else {
            all_spouses.iter().collect()
        };

        for (idx, spouse) in spouses.iter().enumerate() {
            let x = (idx as f32 + 1.0) * H_SPACING;
            let spouse_idx = insert_node(
                &mut nodes,
                &mut node_index_by_id,
                spouse,
                NodePoint::new(x, 0.0),
                NodeRole::Spouse,
            );
            let spouse_id = nodes[spouse_idx].person_id.clone();
            spouse_x_by_id.insert(spouse_id.clone(), x);
            spouse_ids.push(spouse_id);
            if spouse_idx != root_idx {
                edges.push(VisualEdge {
                    from: root_idx,
                    to: spouse_idx,
                    role: EdgeRole::Spouse,
                });
            }
        }

        let children = family_level_nodes(family, "child");
        let mut children_by_spouse: HashMap<Option<String>, Vec<&PersonSummary>> = HashMap::new();
        let mut root_only_children: Vec<&PersonSummary> = Vec::new();

        for child in children {
            let spouse_key = family
                .child_coparent_by_child_id
                .get(&child.person_id)
                .cloned()
                .filter(|spouse_id| spouse_x_by_id.contains_key(spouse_id));
            // Skip children whose coparent's branch is currently hidden.
            if let Some(coparent) = spouse_key.as_deref() {
                if let Some(active_id) = active_spouse_id {
                    if coparent != active_id {
                        continue;
                    }
                }
            }
            if let Some(spouse_id) = spouse_key.clone() {
                children_by_spouse
                    .entry(Some(spouse_id))
                    .or_default()
                    .push(child);
            } else {
                root_only_children.push(child);
            }
        }
        if !root_only_children.is_empty() {
            children_by_spouse.insert(None, root_only_children);
        }

        let mut groups: Vec<(Option<String>, f32, Vec<&PersonSummary>)> = Vec::new();
        for spouse_id in &spouse_ids {
            if let Some(children_for_spouse) = children_by_spouse.remove(&Some(spouse_id.clone())) {
                let spouse_x = spouse_x_by_id.get(spouse_id).copied().unwrap_or(H_SPACING);
                let anchor_x = spouse_x * 0.5; // midpoint between root(0) and spouse
                groups.push((Some(spouse_id.clone()), anchor_x, children_for_spouse));
            }
        }
        if let Some(mut root_children) = children_by_spouse.remove(&None) {
            // Prefer root-only children on the left side when spouse groups exist
            // so spouse-associated children remain visually near their marriage.
            let root_anchor_x = if groups.is_empty() {
                0.0
            } else {
                -H_SPACING * 0.7
            };
            groups.push((None, root_anchor_x, std::mem::take(&mut root_children)));
        }

        groups.sort_by(|a, b| a.1.total_cmp(&b.1));
        let child_step = H_SPACING * 0.86;
        for (spouse_id, anchor_x, grouped_children) in groups {
            let total = grouped_children.len().max(1);
            let span = (total.saturating_sub(1) as f32) * child_step;
            // If this group has a spouse, record a bracket group.
            let bracket_sp_idx = spouse_id
                .as_deref()
                .and_then(|sp_id| node_index_by_id.get(sp_id).copied())
                .filter(|&sp_idx| sp_idx != root_idx);
            let mut bracket_children: Vec<usize> = Vec::new();
            for (idx, child) in grouped_children.iter().enumerate() {
                let x = anchor_x + idx as f32 * child_step - span / 2.0;
                let child_idx = insert_node(
                    &mut nodes,
                    &mut node_index_by_id,
                    child,
                    NodePoint::new(x, V_SPACING),
                    NodeRole::Child,
                );
                if bracket_sp_idx.is_some() {
                    bracket_children.push(child_idx);
                } else if child_idx != root_idx {
                    edges.push(VisualEdge {
                        from: root_idx,
                        to: child_idx,
                        role: EdgeRole::Child,
                    });
                }
            }
            if let Some(sp_idx) = bracket_sp_idx {
                if !bracket_children.is_empty() {
                    family_brackets.push((root_idx, sp_idx, bracket_children));
                }
            }
        }
    }

    // Add sibling nodes for any person whose siblings have been expanded
    for (expanded_pid, sibling_list) in siblings_map {
        if let Some(&node_idx) = node_index_by_id.get(expanded_pid) {
            let center_x = nodes[node_idx].center.x;
            let center_y = nodes[node_idx].center.y;
            for (sib_offset, sibling) in sibling_list.iter().enumerate() {
                // Place siblings to the left of the expanded node
                let x = center_x - (sib_offset as f32 + 1.0) * H_SPACING;
                let sib_idx = insert_node(
                    &mut nodes,
                    &mut node_index_by_id,
                    sibling,
                    NodePoint::new(x, center_y),
                    NodeRole::Sibling,
                );
                if sib_idx != node_idx {
                    edges.push(VisualEdge {
                        from: node_idx,
                        to: sib_idx,
                        role: EdgeRole::Sibling,
                    });
                }
            }
        }
    }

    // Add parent nodes for any person whose ancestors (↑) have been expanded.
    // We snapshot only existing node indices to avoid reading nodes mutably while inserting.
    let ancestor_entries: Vec<(String, Vec<PersonSummary>)> = ancestors_map
        .iter()
        .filter(|(pid, _)| node_index_by_id.contains_key(*pid))
        .map(|(pid, list)| (pid.clone(), list.clone()))
        .collect();
    for (expanded_pid, parent_list) in ancestor_entries {
        if let Some(&node_idx) = node_index_by_id.get(&expanded_pid) {
            let center_x = nodes[node_idx].center.x;
            let center_y = nodes[node_idx].center.y;
            let total = parent_list.len().max(1);
            let span = (total.saturating_sub(1) as f32) * H_SPACING;
            for (i, parent) in parent_list.iter().enumerate() {
                let x = center_x + i as f32 * H_SPACING - span / 2.0;
                let y = center_y - V_SPACING;
                let par_idx = insert_node(
                    &mut nodes,
                    &mut node_index_by_id,
                    parent,
                    NodePoint::new(x, y),
                    NodeRole::Ancestor,
                );
                if par_idx != node_idx {
                    edges.push(VisualEdge {
                        from: node_idx,
                        to: par_idx,
                        role: EdgeRole::Parent,
                    });
                }
            }
        }
    }

    // Add child nodes for any person whose children (↓) have been expanded.
    let children_entries: Vec<(String, Vec<PersonSummary>)> = children_map
        .iter()
        .filter(|(pid, _)| node_index_by_id.contains_key(*pid))
        .map(|(pid, list)| (pid.clone(), list.clone()))
        .collect();
    for (expanded_pid, child_list) in children_entries {
        if let Some(&node_idx) = node_index_by_id.get(&expanded_pid) {
            let center_x = nodes[node_idx].center.x;
            let center_y = nodes[node_idx].center.y;
            let total = child_list.len().max(1);
            let span = (total.saturating_sub(1) as f32) * H_SPACING;
            for (i, child) in child_list.iter().enumerate() {
                let x = center_x + i as f32 * H_SPACING - span / 2.0;
                let y = center_y + V_SPACING;
                let child_idx = insert_node(
                    &mut nodes,
                    &mut node_index_by_id,
                    child,
                    NodePoint::new(x, y),
                    NodeRole::Child,
                );
                if child_idx != node_idx {
                    edges.push(VisualEdge {
                        from: node_idx,
                        to: child_idx,
                        role: EdgeRole::Child,
                    });
                }
            }
        }
    }

    dedupe_edges(&mut edges);

    Some(GraphLayout { nodes, edges, family_brackets })
}

pub(crate) fn insert_node(
    nodes: &mut Vec<VisualNode>,
    index: &mut HashMap<String, usize>,
    person: &PersonSummary,
    center: NodePoint,
    role: NodeRole,
) -> usize {
    if let Some(existing_idx) = index.get(&person.person_id).copied() {
        if let Some(existing) = nodes.get_mut(existing_idx) {
            if role_priority(role) > role_priority(existing.role) {
                existing.role = role;
            }
            if role == NodeRole::Root {
                existing.center = center;
            }
            if existing.gender.is_none() && person.gender.is_some() {
                existing.gender = person.gender.clone();
            }
            if !existing.has_portrait && person.portrait_url.is_some() {
                existing.has_portrait = true;
                existing.portrait_url = person.portrait_url.clone();
            }
            if existing.years_label.is_none() {
                existing.years_label = person_year_span(person);
            }
            existing.has_parents |= person.has_parents;
            existing.has_children |= person.has_children;
        }
        return existing_idx;
    }

    let person_id = person.person_id.clone();
    let node = VisualNode {
        person_id: person_id.clone(),
        name: display_name(person),
        center,
        role,
        is_stub: person.is_stub == 1,
        gender: person.gender.clone(),
        has_portrait: person.portrait_url.is_some(),
        portrait_url: person.portrait_url.clone(),
        years_label: person_year_span(person),
        has_parents: person.has_parents,
        has_children: person.has_children,
    };
    let idx = nodes.len();
    nodes.push(node);
    index.insert(person_id, idx);
    idx
}

const fn role_priority(role: NodeRole) -> u8 {
    match role {
        NodeRole::Root => 4,
        NodeRole::Child => 3,
        NodeRole::Spouse => 2,
        NodeRole::Ancestor => 1,
        NodeRole::Sibling => 1,
    }
}

pub(crate) fn reflow_graph_layout(layout: &mut GraphLayout, zoom: f32, _tree_w: f32) {
    // Ensure non-overlapping card rectangles for nodes whose vertical extents overlap.
    if zoom <= 0.0 {
        return;
    }
    let padding_px: f32 = 12.0;
    let needed_gap_world = (CARD_W + padding_px) / zoom;
    let needed_v_gap_world = (CARD_H + padding_px) / zoom;

    // Group rows by near-equal y to measure row gaps and scale vertically if needed.
    let y_thresh = V_SPACING * 0.45;
    let mut rows: Vec<f32> = Vec::new();
    for n in layout.nodes.iter() {
        let y = n.center.y;
        let mut placed = false;
        for gy in rows.iter_mut() {
            if (*gy - y).abs() <= y_thresh {
                // average to stabilize the representative row y
                *gy = (*gy + y) * 0.5;
                placed = true;
                break;
            }
        }
        if !placed {
            rows.push(y);
        }
    }

    if rows.len() > 1 {
        rows.sort_by(|a, b| a.total_cmp(b));
        let mut min_row_gap = f32::INFINITY;
        for i in 0..(rows.len() - 1) {
            let gap = rows[i + 1] - rows[i];
            if gap < min_row_gap {
                min_row_gap = gap;
            }
        }
        if min_row_gap < needed_v_gap_world {
            // scale rows apart around the vertical center so cards don't overlap vertically
            let center_y = rows.iter().sum::<f32>() / (rows.len() as f32);
            let scale = needed_v_gap_world / min_row_gap;
            for node in layout.nodes.iter_mut() {
                node.center.y = center_y + (node.center.y - center_y) * scale;
            }
        }
    }

    // Recompute vertical extents after any vertical scaling
    let n = layout.nodes.len();
    if n <= 1 {
        return;
    }
    let top_off_world = CARD_TOP_OFFSET / zoom;
    let bot_off_world = CARD_BOT_OFFSET / zoom;
    let mut y_top = vec![0.0f32; n];
    let mut y_bot = vec![0.0f32; n];
    for (i, node) in layout.nodes.iter().enumerate() {
        y_top[i] = node.center.y - top_off_world;
        y_bot[i] = node.center.y + bot_off_world;
    }

    // For each connected vertically-overlapping component, spread horizontally if needed
    let mut visited = vec![false; n];
    for i in 0..n {
        if visited[i] {
            continue;
        }
        let mut stack = vec![i];
        visited[i] = true;
        let mut comp = Vec::new();
        while let Some(cur) = stack.pop() {
            comp.push(cur);
            for j in 0..n {
                if !visited[j] {
                    // check vertical overlap using recomputed extents
                    if !(y_bot[cur] < y_top[j] || y_bot[j] < y_top[cur]) {
                        visited[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if comp.len() <= 1 {
            continue;
        }
        comp.sort_by(|&a, &b| layout.nodes[a].center.x.total_cmp(&layout.nodes[b].center.x));
        let mut min_gap = f32::INFINITY;
        for k in 0..(comp.len() - 1) {
            let a = comp[k];
            let b = comp[k + 1];
            let gap = layout.nodes[b].center.x - layout.nodes[a].center.x;
            if gap < min_gap {
                min_gap = gap;
            }
        }
        if min_gap >= needed_gap_world {
            continue;
        }
        let k_count = comp.len() as f32;
        let center_x = comp.iter().map(|&idx| layout.nodes[idx].center.x).sum::<f32>() / k_count;
        let total_span = (k_count - 1.0) * needed_gap_world;
        let start_x = center_x - total_span / 2.0;
        for (pos, &idx) in comp.iter().enumerate() {
            layout.nodes[idx].center.x = start_x + pos as f32 * needed_gap_world;
        }
    }
}
