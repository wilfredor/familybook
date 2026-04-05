use std::collections::HashMap;
use std::sync::Arc;

use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};

use super::tree_helpers::{
    dedupe_edges, display_name, family_level_nodes, pedigree_slot_x, person_year_span,
};
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualEdge, VisualNode};
use crate::gui::{CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, H_SPACING, V_SPACING};

pub(crate) fn layout_from_sources(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
    siblings_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    ancestors_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    children_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    spouses_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    couple_children_map: &HashMap<
        String,
        HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    >,
    active_spouse_id: Option<&str>,
) -> Option<GraphLayout> {
    layout_from_sources_with_slot_positions(
        pedigree,
        family_tree,
        siblings_map,
        ancestors_map,
        children_map,
        spouses_map,
        couple_children_map,
        active_spouse_id,
        pedigree_slot_x,
    )
}

fn layout_from_sources_with_slot_positions(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
    siblings_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    ancestors_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    children_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    spouses_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    couple_children_map: &HashMap<
        String,
        HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    >,
    active_spouse_id: Option<&str>,
    pedigree_x_for_slot: fn(u32, u32, u32) -> f32,
) -> Option<GraphLayout> {
    let root = pedigree
        .as_ref()
        .map(|tree| tree.root.clone())
        .or_else(|| family_tree.as_ref().map(|tree| tree.root.clone()))?;

    let mut nodes = Vec::new();
    let mut node_index_by_id: HashMap<String, usize> = HashMap::new();
    let mut slot_person_by_id: HashMap<u32, String> = HashMap::new();
    let mut edges = Vec::new();
    let mut family_brackets: Vec<(usize, usize, Vec<usize>)> = Vec::new();

    let root_idx = insert_node(
        &mut nodes,
        &mut node_index_by_id,
        &root,
        NodePoint::new(0.0, 0.0),
        NodeRole::Root,
    );

    if let Some(pedigree) = pedigree {
        let max_gen = pedigree.generations;
        let mut parents_by_child: HashMap<usize, Vec<usize>> = HashMap::new();
        for level in &pedigree.levels {
            for node in level.nodes.iter() {
                let x = pedigree_x_for_slot(node.slot, level.generation, max_gen);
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
                parents_by_child.entry(to_idx).or_default().push(from_idx);
            }
        }

        // Render pedigree parent pairs as explicit family brackets to keep
        // ancestor branches visually separated by couple.
        for (child_idx, mut parents) in parents_by_child {
            parents.sort_by(|a, b| nodes[*a].center.x.total_cmp(&nodes[*b].center.x));
            parents.dedup();
            if parents.len() == 2 && parents[0] != parents[1] {
                family_brackets.push((parents[0], parents[1], vec![child_idx]));
            }
        }
    }
    let mut spouse_ids = Vec::new();
    let mut spouse_x_by_id: HashMap<String, f32> = HashMap::new();
    if let Some(family) = family_tree {
        let all_spouses = family_level_nodes(family, "spouse");
        // Show only the active spouse, or all if active_spouse_id is None.
        let spouses: Vec<&PersonSummary> = if let Some(active_id) = active_spouse_id {
            all_spouses
                .iter()
                .filter(|s| s.person_id == active_id)
                .collect()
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

    // Resolve all user-driven expansions to a fixed point. This lets a spouse
    // branch create a person, that person's parents become visible, and then a
    // spouse branch for one of those newly visible parents render in the same
    // layout build.
    loop {
        let mut inserted_any = false;
        inserted_any |= apply_expanded_siblings(siblings_map, &mut nodes, &mut node_index_by_id);
        inserted_any |= apply_expanded_ancestors(
            ancestors_map,
            &mut nodes,
            &mut node_index_by_id,
            &mut edges,
            &mut family_brackets,
        );
        inserted_any |=
            apply_expanded_children(children_map, &mut nodes, &mut node_index_by_id, &mut edges);
        inserted_any |= apply_expanded_spouses(
            spouses_map,
            couple_children_map,
            &mut nodes,
            &mut node_index_by_id,
            &mut edges,
            &mut family_brackets,
        );
        if !inserted_any {
            break;
        }
    }

    // ── Assign expanded siblings to brackets or sibling groups ───────────────
    // After all expansions have settled, attach each sibling to the shared
    // family bracket of the anchor person (when parents are visible) so that
    // the standard U-bracket renderer draws the classic shared horizontal line.
    // When the anchor's parents are not visible, collect all siblings into a
    // sibling_group so a parentless horizontal bus can be rendered instead.
    let mut sibling_groups: Vec<Vec<usize>> = Vec::new();
    for (expanded_pid, sibling_list) in siblings_map {
        let Some(&anchor_idx) = node_index_by_id.get(expanded_pid) else {
            continue;
        };
        let sibling_indices: Vec<usize> = sibling_list
            .iter()
            .filter_map(|s| node_index_by_id.get(&s.person_id).copied())
            .filter(|&si| si != anchor_idx)
            .collect();
        if sibling_indices.is_empty() {
            continue;
        }
        // Look for an existing bracket whose children include the anchor.
        let bracket_pos = family_brackets
            .iter()
            .position(|(_, _, ch)| ch.contains(&anchor_idx));
        if let Some(pos) = bracket_pos {
            for &si in &sibling_indices {
                if !family_brackets[pos].2.contains(&si) {
                    family_brackets[pos].2.push(si);
                }
            }
        } else {
            // No visible parents — use a bare sibling bus.
            // Merge with an existing group containing the anchor if present.
            let group_pos = sibling_groups.iter().position(|g| g.contains(&anchor_idx));
            if let Some(gpos) = group_pos {
                for &si in &sibling_indices {
                    if !sibling_groups[gpos].contains(&si) {
                        sibling_groups[gpos].push(si);
                    }
                }
            } else {
                let mut group = vec![anchor_idx];
                for &si in &sibling_indices {
                    if !group.contains(&si) {
                        group.push(si);
                    }
                }
                sibling_groups.push(group);
            }
        }
    }

    // ── Merge family brackets that share the same parent pair ───────────────
    // When multiple siblings each independently expand their ancestors via ↑,
    // each creates a separate bracket with the same two parents. Merge them into
    // a single bracket and reposition the parents above the centroid of all
    // their combined children so the classic "shared horizontal" layout appears.
    {
        let mut merged: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        let mut key_order: Vec<(usize, usize)> = Vec::new();
        for (r, s, children) in family_brackets.drain(..) {
            let key = if r <= s { (r, s) } else { (s, r) };
            let entry = merged.entry(key).or_insert_with(|| {
                key_order.push(key);
                Vec::new()
            });
            entry.extend(children);
        }
        for key in key_order {
            let mut children = merged.remove(&key).unwrap();
            // Sort children left-to-right and remove duplicates.
            children.sort_unstable_by(|&a, &b| nodes[a].center.x.total_cmp(&nodes[b].center.x));
            children.dedup();
            let (r, s) = key;
            // Reposition parents only when there are multiple children so that
            // single-child brackets (pedigree) are not disturbed.
            if children.len() > 1 {
                let mid_x = children.iter().map(|&ci| nodes[ci].center.x).sum::<f32>()
                    / children.len() as f32;
                let child_y = nodes[children[0]].center.y;
                let half = H_SPACING * 0.5;
                nodes[r].center.x = mid_x - half;
                nodes[r].center.y = child_y - V_SPACING;
                nodes[s].center.x = mid_x + half;
                nodes[s].center.y = child_y - V_SPACING;
            }
            family_brackets.push((r, s, children));
        }
    }

    // ── Final overlap guard ───────────────────────────────────────────────────
    // After all placement passes, ensure no two nodes on the same row end up
    // within H_SPACING of each other. A single left-to-right push resolves
    // every violation; a centroid correction prevents horizontal drift.
    {
        let mut by_row: std::collections::BTreeMap<i32, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (i, node) in nodes.iter().enumerate() {
            let row = (node.center.y / V_SPACING).round() as i32;
            by_row.entry(row).or_default().push(i);
        }
        for indices in by_row.values() {
            if indices.len() < 2 {
                continue;
            }
            let mut sorted: Vec<usize> = indices.clone();
            sorted.sort_unstable_by(|&a, &b| nodes[a].center.x.total_cmp(&nodes[b].center.x));
            let centroid_before: f32 =
                sorted.iter().map(|&i| nodes[i].center.x).sum::<f32>() / sorted.len() as f32;
            // Forward pass: push each node right enough to clear the previous one.
            for k in 1..sorted.len() {
                let li = sorted[k - 1];
                let ri = sorted[k];
                if nodes[ri].center.x - nodes[li].center.x < H_SPACING {
                    nodes[ri].center.x = nodes[li].center.x + H_SPACING;
                }
            }
            // Restore centroid so the tree doesn't drift sideways.
            let centroid_after: f32 =
                sorted.iter().map(|&i| nodes[i].center.x).sum::<f32>() / sorted.len() as f32;
            let drift = centroid_before - centroid_after;
            if drift.abs() > 0.01 {
                for &i in &sorted {
                    nodes[i].center.x += drift;
                }
            }
        }
    }

    dedupe_edges(&mut edges);

    Some(GraphLayout {
        nodes,
        edges,
        family_brackets,
        sibling_groups,
    })
}

fn apply_expanded_siblings(
    siblings_map: &HashMap<String, Vec<PersonSummary>>,
    nodes: &mut Vec<VisualNode>,
    node_index_by_id: &mut HashMap<String, usize>,
) -> bool {
    let node_count_before = nodes.len();
    for (expanded_pid, sibling_list) in siblings_map {
        if let Some(&node_idx) = node_index_by_id.get(expanded_pid) {
            let center_x = nodes[node_idx].center.x;
            let center_y = nodes[node_idx].center.y;
            for (sib_offset, sibling) in sibling_list.iter().enumerate() {
                let x = center_x - (sib_offset as f32 + 1.0) * H_SPACING;
                insert_node(
                    nodes,
                    node_index_by_id,
                    sibling,
                    NodePoint::new(x, center_y),
                    NodeRole::Sibling,
                );
            }
        }
    }
    nodes.len() > node_count_before
}

fn apply_expanded_ancestors(
    ancestors_map: &HashMap<String, Vec<PersonSummary>>,
    nodes: &mut Vec<VisualNode>,
    node_index_by_id: &mut HashMap<String, usize>,
    edges: &mut Vec<VisualEdge>,
    family_brackets: &mut Vec<(usize, usize, Vec<usize>)>,
) -> bool {
    let node_count_before = nodes.len();
    let mut pending_ancestors: Vec<(String, Vec<PersonSummary>)> = ancestors_map
        .iter()
        .map(|(pid, list)| (pid.clone(), list.clone()))
        .collect();
    loop {
        let mut processed_any = false;
        let mut still_pending = Vec::new();
        for (expanded_pid, parent_list) in pending_ancestors {
            if let Some(&node_idx) = node_index_by_id.get(&expanded_pid) {
                processed_any = true;
                let center_x = nodes[node_idx].center.x;
                let center_y = nodes[node_idx].center.y;
                let total = parent_list.len().max(1);
                let span = (total.saturating_sub(1) as f32) * H_SPACING;
                let mut inserted_parent_indices: Vec<usize> = Vec::new();
                for (i, parent) in parent_list.iter().enumerate() {
                    let x = center_x + i as f32 * H_SPACING - span / 2.0;
                    let y = center_y - V_SPACING;
                    let par_idx = insert_node(
                        nodes,
                        node_index_by_id,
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
                        inserted_parent_indices.push(par_idx);
                    }
                }
                if inserted_parent_indices.len() == 2 {
                    inserted_parent_indices
                        .sort_by(|a, b| nodes[*a].center.x.total_cmp(&nodes[*b].center.x));
                    if inserted_parent_indices[0] != inserted_parent_indices[1] {
                        family_brackets.push((
                            inserted_parent_indices[0],
                            inserted_parent_indices[1],
                            vec![node_idx],
                        ));
                    }
                }
            } else {
                still_pending.push((expanded_pid, parent_list));
            }
        }
        pending_ancestors = still_pending;
        if !processed_any || pending_ancestors.is_empty() {
            break;
        }
    }
    nodes.len() > node_count_before
}

fn apply_expanded_children(
    children_map: &HashMap<String, Vec<PersonSummary>>,
    nodes: &mut Vec<VisualNode>,
    node_index_by_id: &mut HashMap<String, usize>,
    edges: &mut Vec<VisualEdge>,
) -> bool {
    let node_count_before = nodes.len();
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
                    nodes,
                    node_index_by_id,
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
    nodes.len() > node_count_before
}

fn apply_expanded_spouses(
    spouses_map: &HashMap<String, Vec<PersonSummary>>,
    couple_children_map: &HashMap<String, HashMap<String, Vec<PersonSummary>>>,
    nodes: &mut Vec<VisualNode>,
    node_index_by_id: &mut HashMap<String, usize>,
    edges: &mut Vec<VisualEdge>,
    family_brackets: &mut Vec<(usize, usize, Vec<usize>)>,
) -> bool {
    let node_count_before = nodes.len();
    let mut pending_spouses: Vec<(&String, &Vec<PersonSummary>)> = spouses_map.iter().collect();
    loop {
        let mut processed_any = false;
        let mut still_pending: Vec<(&String, &Vec<PersonSummary>)> = Vec::new();
        for (expanded_pid, spouse_list) in pending_spouses {
            if let Some(&node_idx) = node_index_by_id.get(expanded_pid.as_str()) {
                processed_any = true;
                let children_for_pid = couple_children_map.get(expanded_pid);
                let mut sorted_spouses: Vec<&PersonSummary> = spouse_list.iter().collect();
                sorted_spouses.sort_by(|left, right| {
                    let left_children = children_for_pid
                        .and_then(|m| m.get(&left.person_id))
                        .map(Vec::len)
                        .unwrap_or(0);
                    let right_children = children_for_pid
                        .and_then(|m| m.get(&right.person_id))
                        .map(Vec::len)
                        .unwrap_or(0);
                    right_children
                        .cmp(&left_children)
                        .then_with(|| {
                            let left_label = left
                                .name
                                .as_deref()
                                .map(str::trim)
                                .filter(|value| !value.is_empty())
                                .unwrap_or(left.person_id.as_str())
                                .to_lowercase();
                            let right_label = right
                                .name
                                .as_deref()
                                .map(str::trim)
                                .filter(|value| !value.is_empty())
                                .unwrap_or(right.person_id.as_str())
                                .to_lowercase();
                            left_label.cmp(&right_label)
                        })
                        .then_with(|| left.person_id.cmp(&right.person_id))
                });
                let partner_x = nodes[node_idx].center.x;
                let center_y = nodes[node_idx].center.y;
                let needed = sorted_spouses
                    .iter()
                    .filter(|sp| !node_index_by_id.contains_key(&sp.person_id))
                    .count() as f32
                    * H_SPACING;
                if needed > 0.0 {
                    for n in nodes.iter_mut() {
                        if (n.center.y - center_y).abs() < 1.0 && n.center.x > partner_x {
                            n.center.x += needed;
                        }
                    }
                }
                let mut sp_indices: Vec<usize> = Vec::new();
                let mut inserted_count = 0usize;
                for spouse in sorted_spouses {
                    let sp_idx = if let Some(existing_idx) =
                        node_index_by_id.get(&spouse.person_id).copied()
                    {
                        existing_idx
                    } else {
                        inserted_count += 1;
                        let x = partner_x + inserted_count as f32 * H_SPACING;
                        insert_node(
                            nodes,
                            node_index_by_id,
                            spouse,
                            NodePoint::new(x, center_y),
                            NodeRole::Spouse,
                        )
                    };
                    if sp_idx != node_idx {
                        edges.push(VisualEdge {
                            from: node_idx,
                            to: sp_idx,
                            role: EdgeRole::Spouse,
                        });
                        if !sp_indices.contains(&sp_idx) {
                            sp_indices.push(sp_idx);
                        }
                    }
                }

                if let Some(children_by_spouse) = children_for_pid {
                    let child_step = H_SPACING * 0.86;
                    let child_y = center_y + V_SPACING;
                    for sp_idx in &sp_indices {
                        let sp_id = nodes[*sp_idx].person_id.clone();
                        let Some(child_list) = children_by_spouse.get(&sp_id) else {
                            continue;
                        };
                        if child_list.is_empty() {
                            continue;
                        }
                        let sp_x = nodes[*sp_idx].center.x;
                        let mid_x = (partner_x + sp_x) / 2.0;
                        let span = (child_list.len().saturating_sub(1) as f32) * child_step;
                        let needed_w = (child_list.len() as f32) * child_step;
                        for n in nodes.iter_mut() {
                            if (n.center.y - child_y).abs() < 1.0
                                && n.center.x >= mid_x - span / 2.0 - H_SPACING * 0.5
                            {
                                n.center.x += needed_w;
                            }
                        }
                        let mut bracket_children: Vec<usize> = Vec::new();
                        for (i, child) in child_list.iter().enumerate() {
                            let cx = mid_x + i as f32 * child_step - span / 2.0;
                            let c_idx = insert_node(
                                nodes,
                                node_index_by_id,
                                child,
                                NodePoint::new(cx, child_y),
                                NodeRole::Child,
                            );
                            bracket_children.push(c_idx);
                        }
                        if !bracket_children.is_empty() {
                            family_brackets.push((node_idx, *sp_idx, bracket_children));
                        }
                    }
                }
            } else {
                still_pending.push((expanded_pid, spouse_list));
            }
        }
        pending_spouses = still_pending;
        if !processed_any || pending_spouses.is_empty() {
            break;
        }
    }
    nodes.len() > node_count_before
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
                let exists = person
                    .portrait_url
                    .as_deref()
                    .is_some_and(|p| std::path::Path::new(p).exists());
                if exists {
                    existing.has_portrait = true;
                    existing.portrait_url = person.portrait_url.clone();
                }
            }
            if existing.years_label.is_none() {
                existing.years_label = person_year_span(person);
            }
            existing.has_parents |= person.has_parents;
            existing.has_children |= person.has_children;
            existing.has_spouse |= person.has_spouse;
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
        has_portrait: person
            .portrait_url
            .as_deref()
            .is_some_and(|p| std::path::Path::new(p).exists()),
        portrait_url: person.portrait_url.clone(),
        years_label: person_year_span(person),
        has_parents: person.has_parents,
        has_children: person.has_children,
        has_spouse: person.has_spouse,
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

fn uncross_disjoint_parent_rows(layout: &mut GraphLayout) {
    #[derive(Clone)]
    struct ParentUnit {
        members: Vec<usize>,
        sort_key: f32,
        anchor_x: f32,
    }

    let mut row_nodes: std::collections::BTreeMap<i32, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (idx, node) in layout.nodes.iter().enumerate() {
        let row = (node.center.y / V_SPACING).round() as i32;
        row_nodes.entry(row).or_default().push(idx);
    }

    let mut row_brackets: std::collections::BTreeMap<i32, Vec<(usize, usize, f32)>> =
        std::collections::BTreeMap::new();

    for (left_parent, right_parent, children) in &layout.family_brackets {
        if children.is_empty() {
            continue;
        }
        let Some(left_node) = layout.nodes.get(*left_parent) else {
            continue;
        };
        let Some(right_node) = layout.nodes.get(*right_parent) else {
            continue;
        };
        let parent_row = (left_node.center.y / V_SPACING).round() as i32;
        let right_row = (right_node.center.y / V_SPACING).round() as i32;
        if parent_row != right_row {
            continue;
        }

        let mut child_sum = 0.0f32;
        let mut child_count = 0usize;
        for child_idx in children {
            let Some(child) = layout.nodes.get(*child_idx) else {
                continue;
            };
            child_sum += child.center.x;
            child_count += 1;
        }
        if child_count == 0 {
            continue;
        }

        let child_centroid_x = child_sum / child_count as f32;
        row_brackets.entry(parent_row).or_default().push((
            *left_parent,
            *right_parent,
            child_centroid_x,
        ));
    }

    for (row, nodes_on_row) in row_nodes {
        if nodes_on_row.len() < 3 {
            continue;
        }
        let Some(brackets_on_row) = row_brackets.get(&row) else {
            continue;
        };

        let mut claimed: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut adjacency: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        let mut units: Vec<ParentUnit> = Vec::new();

        for (left_parent, right_parent, _child_centroid_x) in brackets_on_row {
            if left_parent == right_parent {
                claimed.insert(*left_parent);
                continue;
            }
            claimed.insert(*left_parent);
            claimed.insert(*right_parent);
            adjacency
                .entry(*left_parent)
                .or_default()
                .push(*right_parent);
            adjacency
                .entry(*right_parent)
                .or_default()
                .push(*left_parent);
        }

        let mut claimed_nodes: Vec<usize> = claimed.iter().copied().collect();
        claimed_nodes.sort_by(|left_idx, right_idx| {
            layout.nodes[*left_idx]
                .center
                .x
                .total_cmp(&layout.nodes[*right_idx].center.x)
        });
        let mut visited: std::collections::HashSet<usize> = std::collections::HashSet::new();

        for start_idx in claimed_nodes {
            if !visited.insert(start_idx) {
                continue;
            }
            let mut stack = vec![start_idx];
            let mut members = vec![start_idx];
            while let Some(node_idx) = stack.pop() {
                for neighbor_idx in adjacency.get(&node_idx).into_iter().flatten() {
                    if visited.insert(*neighbor_idx) {
                        stack.push(*neighbor_idx);
                        members.push(*neighbor_idx);
                    }
                }
            }

            members.sort_by(|left_idx, right_idx| {
                layout.nodes[*left_idx]
                    .center
                    .x
                    .total_cmp(&layout.nodes[*right_idx].center.x)
            });
            let member_set: std::collections::HashSet<usize> = members.iter().copied().collect();
            let mut sort_sum = 0.0f32;
            let mut sort_count = 0usize;
            for (left_parent, right_parent, child_centroid_x) in brackets_on_row {
                if member_set.contains(left_parent) && member_set.contains(right_parent) {
                    sort_sum += *child_centroid_x;
                    sort_count += 1;
                }
            }
            let anchor_x = members
                .iter()
                .map(|idx| layout.nodes[*idx].center.x)
                .sum::<f32>()
                / members.len() as f32;
            let sort_key = if sort_count > 0 {
                sort_sum / sort_count as f32
            } else {
                anchor_x
            };
            units.push(ParentUnit {
                members,
                sort_key,
                anchor_x,
            });
        }

        if units.is_empty() {
            continue;
        }

        for node_idx in &nodes_on_row {
            if claimed.contains(node_idx) {
                continue;
            }
            let anchor_x = layout.nodes[*node_idx].center.x;
            units.push(ParentUnit {
                members: vec![*node_idx],
                sort_key: anchor_x,
                anchor_x,
            });
        }

        units.sort_by(|left, right| {
            left.sort_key
                .total_cmp(&right.sort_key)
                .then_with(|| left.anchor_x.total_cmp(&right.anchor_x))
        });

        let row_center_x = nodes_on_row
            .iter()
            .map(|idx| layout.nodes[*idx].center.x)
            .sum::<f32>()
            / nodes_on_row.len() as f32;
        let total_slots = units
            .iter()
            .map(|unit| unit.members.len())
            .sum::<usize>()
            .max(1);
        let start_x = row_center_x - (total_slots.saturating_sub(1) as f32) * H_SPACING * 0.5;

        let mut slot = 0usize;
        for unit in units {
            for member_idx in unit.members {
                layout.nodes[member_idx].center.x = start_x + slot as f32 * H_SPACING;
                slot += 1;
            }
        }
    }
}

fn order_pairs_have_inversion(order_pairs: &[(f32, f32)]) -> bool {
    let mut max_bottom_x = f32::NEG_INFINITY;
    for &(_, bottom_x) in order_pairs {
        if bottom_x + 0.01 < max_bottom_x {
            return true;
        }
        max_bottom_x = max_bottom_x.max(bottom_x);
    }
    false
}

pub(crate) fn reflow_graph_layout(layout: &mut GraphLayout, zoom: f32, _tree_w: f32) {
    // Ensure non-overlapping card rectangles for nodes whose vertical extents overlap.
    if zoom <= 0.0 {
        return;
    }
    let padding_px: f32 = 12.0;
    // Small extra vertical breathing room to improve separation of distant generations.
    let vertical_extra_factor: f32 = 1.40;
    // Cards are now zoom-scaled on screen, so overlap constraints should be kept
    // in world units (not divided by zoom) to preserve stable geometry while zooming.
    let needed_gap_world = CARD_W + padding_px;
    let needed_v_gap_world = (CARD_H + padding_px) * vertical_extra_factor;
    const CONNECTOR_OVERLAP_BUFFER_WORLD: f32 = 10.0;
    const CONNECTOR_LAYER_GAP_WORLD: f32 = 22.0;

    // Build generation groups by snapping node y to integer multiples of V_SPACING.
    let mut gen_map: std::collections::BTreeMap<i32, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (i, node) in layout.nodes.iter().enumerate() {
        let g = (node.center.y / V_SPACING).round() as i32;
        gen_map.entry(g).or_default().push(i);
    }

    let mut bracket_skip_edges: std::collections::HashSet<(usize, usize)> =
        std::collections::HashSet::new();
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

    #[derive(Clone, Copy)]
    struct BandConnector {
        left_x: f32,
        right_x: f32,
        top_order_x: f32,
        bottom_order_x: f32,
    }

    let mut connector_intervals_by_band: std::collections::HashMap<(i32, i32), Vec<BandConnector>> =
        std::collections::HashMap::new();
    for edge in &layout.edges {
        if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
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
        let row_a = (from.center.y / V_SPACING).round() as i32;
        let row_b = (to.center.y / V_SPACING).round() as i32;
        let band_key = if row_a <= row_b {
            (row_a, row_b)
        } else {
            (row_b, row_a)
        };
        let (top_order_x, bottom_order_x) = if from.center.y <= to.center.y {
            (from.center.x, to.center.x)
        } else {
            (to.center.x, from.center.x)
        };
        connector_intervals_by_band
            .entry(band_key)
            .or_default()
            .push(BandConnector {
                left_x: from.center.x.min(to.center.x),
                right_x: from.center.x.max(to.center.x),
                top_order_x,
                bottom_order_x,
            });
    }
    for (root_idx, spouse_idx, children) in &layout.family_brackets {
        if children.is_empty() {
            continue;
        }
        let Some(root) = layout.nodes.get(*root_idx) else {
            continue;
        };
        let Some(spouse) = layout.nodes.get(*spouse_idx) else {
            continue;
        };
        let child_nodes: Vec<&VisualNode> = children
            .iter()
            .filter_map(|&child_idx| layout.nodes.get(child_idx))
            .collect();
        if child_nodes.is_empty() {
            continue;
        }
        let parent_row = (root.center.y / V_SPACING).round() as i32;
        let child_row = child_nodes
            .first()
            .map(|child| (child.center.y / V_SPACING).round() as i32)
            .unwrap_or(parent_row);
        let band_key = if parent_row <= child_row {
            (parent_row, child_row)
        } else {
            (child_row, parent_row)
        };
        let child_left = child_nodes
            .iter()
            .map(|child| child.center.x)
            .fold(f32::INFINITY, f32::min);
        let child_right = child_nodes
            .iter()
            .map(|child| child.center.x)
            .fold(f32::NEG_INFINITY, f32::max);
        let child_centroid_x =
            child_nodes.iter().map(|child| child.center.x).sum::<f32>() / child_nodes.len() as f32;
        let left = root.center.x.min(spouse.center.x).min(child_left);
        let right = root.center.x.max(spouse.center.x).max(child_right);
        connector_intervals_by_band
            .entry(band_key)
            .or_default()
            .push(BandConnector {
                left_x: left,
                right_x: right,
                top_order_x: root.center.x.min(spouse.center.x),
                bottom_order_x: child_centroid_x,
            });
    }

    let mut required_gap_by_band: std::collections::HashMap<(i32, i32), f32> =
        std::collections::HashMap::new();
    for (band_key, connectors) in connector_intervals_by_band {
        if connectors.is_empty() {
            continue;
        }
        let mut sorted = connectors;
        sorted.sort_by(|left, right| {
            left.top_order_x
                .total_cmp(&right.top_order_x)
                .then_with(|| left.bottom_order_x.total_cmp(&right.bottom_order_x))
                .then_with(|| left.left_x.total_cmp(&right.left_x))
                .then_with(|| left.right_x.total_cmp(&right.right_x))
        });
        let order_pairs: Vec<(f32, f32)> = sorted
            .iter()
            .map(|connector| (connector.top_order_x, connector.bottom_order_x))
            .collect();
        let layer_count = if order_pairs_have_inversion(&order_pairs) {
            sorted.len()
        } else {
            let mut layers_last_right: Vec<f32> = Vec::new();
            for connector in sorted {
                let mut assigned = false;
                for last_right in &mut layers_last_right {
                    if connector.left_x > *last_right + CONNECTOR_OVERLAP_BUFFER_WORLD {
                        *last_right = connector.right_x;
                        assigned = true;
                        break;
                    }
                }
                if !assigned {
                    layers_last_right.push(connector.right_x);
                }
            }
            layers_last_right.len()
        };
        let extra_gap = (layer_count.saturating_sub(1) as f32) * CONNECTOR_LAYER_GAP_WORLD;
        required_gap_by_band.insert(band_key, needed_v_gap_world + extra_gap);
    }

    if gen_map.len() > 1 {
        // Sorted generation keys (from top-most row to bottom-most)
        let gens: Vec<i32> = gen_map.keys().copied().collect();
        // Original row y positions as exact multiples of V_SPACING
        let rows: Vec<f32> = gens.iter().map(|g| (*g as f32) * V_SPACING).collect();
        let center_y = rows.iter().sum::<f32>() / (rows.len() as f32);

        // Per-generation vertical gap scaling (0 = uniform spacing, no extra for deep gens)
        const V_GEN_FACTOR: f32 = 0.0;
        const V_GEN_POW: f32 = 1.25; // only used when V_GEN_FACTOR > 0
        const MAX_EFFECTIVE_GEN_MAG: u32 = 512;

        let mut new_rows: Vec<f32> = Vec::with_capacity(rows.len());
        new_rows.push(rows[0]);
        for idx in 0..(rows.len() - 1) {
            let cur = new_rows[idx];
            let orig_next = rows[idx + 1];
            // `unsigned_abs` avoids `i32::MIN` panics; clamp to keep malformed
            // coordinates from exploding the spacing multiplier.
            let g_cur = gens[idx].unsigned_abs().min(MAX_EFFECTIVE_GEN_MAG) as f32;
            let g_next = gens[idx + 1].unsigned_abs().min(MAX_EFFECTIVE_GEN_MAG) as f32;
            let pair_gen = (g_cur + g_next) * 0.5;
            let gen_scale = pair_gen.max(0.0).powf(V_GEN_POW);
            let band_key = if gens[idx] <= gens[idx + 1] {
                (gens[idx], gens[idx + 1])
            } else {
                (gens[idx + 1], gens[idx])
            };
            let base_pair_gap = required_gap_by_band
                .get(&band_key)
                .copied()
                .unwrap_or(needed_v_gap_world);
            let needed_pair_gap = base_pair_gap * (1.0 + gen_scale * V_GEN_FACTOR);
            let candidate_next = cur + needed_pair_gap;
            let chosen_next = candidate_next.max(orig_next);
            new_rows.push(chosen_next);
        }

        // Re-center new_rows around the original center to avoid vertical drift
        let new_center = new_rows.iter().sum::<f32>() / (new_rows.len() as f32);
        let shift_back = center_y - new_center;
        for r in new_rows.iter_mut() {
            *r += shift_back;
        }

        // Apply new y positions to nodes in each generation
        for (i, g) in gens.iter().enumerate() {
            let new_y = new_rows[i];
            if let Some(members) = gen_map.get(g) {
                for &idx in members.iter() {
                    layout.nodes[idx].center.y = new_y;
                }
            }
        }
    }
    // Recompute vertical extents after any vertical scaling
    let n = layout.nodes.len();
    if n <= 1 {
        return;
    }
    let top_off_world = CARD_TOP_OFFSET;
    let bot_off_world = CARD_BOT_OFFSET;
    let mut y_top = vec![0.0f32; n];
    let mut y_bot = vec![0.0f32; n];
    for (i, node) in layout.nodes.iter().enumerate() {
        y_top[i] = node.center.y - top_off_world;
        y_bot[i] = node.center.y + bot_off_world;
    }

    // For each connected vertically-overlapping component, spread horizontally if needed.
    // Treat family_brackets as inseparable groups so their children remain contiguous.
    // Build group membership from family_brackets first.
    let mut node_group: Vec<Option<usize>> = vec![None; n];
    let mut bracket_groups: Vec<Vec<usize>> = Vec::new();
    for (g_idx, (ri, si, children)) in layout.family_brackets.iter().enumerate() {
        let mut members: Vec<usize> = Vec::new();
        members.push(*ri);
        members.push(*si);
        for &ci in children.iter() {
            members.push(ci);
        }
        // Deduplicate members
        members.sort_unstable();
        members.dedup();
        for &m in &members {
            if m < n {
                node_group[m] = Some(g_idx);
            }
        }
        bracket_groups.push(members);
    }

    // All nodes get equal weight; weight_factor=0.0 makes per-node sizing a no-op.
    let weights: Vec<f32> = vec![1.0; n];

    // After the vertical pass, adjacent rows are separated by at least needed_v_gap_world,
    // so vertically-overlapping components map exactly to generation rows already in gen_map.
    // Iterating gen_map is O(n log n) vs the O(n²) BFS this replaces.
    for (_gen, comp) in &gen_map {
        let comp_set: std::collections::HashSet<usize> = comp.iter().copied().collect();
        if comp.len() <= 1 {
            continue;
        }

        // If the current horizontal gaps are already sufficient, skip reflow to avoid
        // compressing groups/nodes. Compute minimal gap between consecutive nodes.
        let mut comp_sorted = comp.clone();
        comp_sorted.sort_by(|&a, &b| {
            layout.nodes[a]
                .center
                .x
                .total_cmp(&layout.nodes[b].center.x)
        });
        let mut current_min_gap = f32::INFINITY;
        for k in 0..(comp_sorted.len() - 1) {
            let a = comp_sorted[k];
            let b = comp_sorted[k + 1];
            let gap = layout.nodes[b].center.x - layout.nodes[a].center.x;
            if gap < current_min_gap {
                current_min_gap = gap;
            }
        }
        if current_min_gap >= needed_gap_world {
            // No spreading needed for this component.
            continue;
        }

        // Build ordered groups within this component. Groups are either bracket groups
        // (multiple node indices) or singletons for nodes not in any bracket.
        use std::collections::HashSet;
        let mut seen_groups: HashSet<usize> = HashSet::new();
        let mut groups_in_comp: Vec<Vec<usize>> = Vec::new();
        for &node_idx in comp {
            if let Some(gid) = node_group[node_idx] {
                if seen_groups.insert(gid) {
                    // include the bracket group, but only members that are in this component
                    let members = bracket_groups[gid]
                        .iter()
                        .copied()
                        .filter(|m| comp_set.contains(m))
                        .collect::<Vec<_>>();
                    if !members.is_empty() {
                        groups_in_comp.push(members);
                    }
                }
            } else {
                // singleton group
                groups_in_comp.push(vec![node_idx]);
            }
        }

        // Compute a center x for each group (average) and total weighted slots.
        let group_centers: Vec<f32> = groups_in_comp
            .iter()
            .map(|g| {
                let sum: f32 = g.iter().map(|&idx| layout.nodes[idx].center.x).sum();
                sum / (g.len() as f32)
            })
            .collect();

        // Sort groups by their center_x to preserve left-to-right order
        let mut order: Vec<usize> = (0..groups_in_comp.len()).collect();
        order.sort_by(|&a, &b| group_centers[a].total_cmp(&group_centers[b]));

        // total weighted slots (float)
        let total_slots: f32 = groups_in_comp
            .iter()
            .map(|g| g.iter().map(|&idx| weights[idx]).sum::<f32>())
            .sum();
        let k_count = total_slots.max(1.0);

        // component center as average of node centers
        let center_x = comp
            .iter()
            .map(|&idx| layout.nodes[idx].center.x)
            .sum::<f32>()
            / (comp.len() as f32);
        let total_span = (k_count - 1.0) * needed_gap_world;
        let start_x = center_x - total_span / 2.0;

        // Assign positions sequentially for each group in sorted order, keeping group members contiguous
        // and giving nodes with larger weight multiple slots (centered within their allocated slots).
        let mut slot_acc = 0.0f32;
        for &grp_idx in &order {
            // sort members within group by current x to keep relative order
            let mut members = groups_in_comp[grp_idx].clone();
            members.sort_by(|&a, &b| {
                layout.nodes[a]
                    .center
                    .x
                    .total_cmp(&layout.nodes[b].center.x)
            });
            for &idx in &members {
                let w = weights[idx];
                // center offset within allocated slots
                let center_slot = slot_acc + (w - 1.0) / 2.0;
                layout.nodes[idx].center.x = start_x + center_slot * needed_gap_world;
                slot_acc += w;
            }
        }

        // Second pass: detect horizontal overlaps between groups (blocks) and resolve collisions
        // while preserving left-to-right order. Use a symmetric push (left/right) instead of
        // shifting only to the right, and increase required gaps for older generations so
        // bisabuelos and other distant ancestors get more horizontal breathing room.
        if groups_in_comp.len() > 1 {
            // build group bounds in the current order and compute an average generation per group
            let mut group_bounds: Vec<(f32, f32, Vec<usize>, f32)> = Vec::new();
            const GEN_GAP_FACTOR: f32 = 0.0; // no extra gap per generation
            for &grp_idx in &order {
                let members = groups_in_comp[grp_idx].clone();
                let left = members
                    .iter()
                    .map(|&idx| layout.nodes[idx].center.x)
                    .fold(f32::INFINITY, f32::min);
                let right = members
                    .iter()
                    .map(|&idx| layout.nodes[idx].center.x)
                    .fold(f32::NEG_INFINITY, f32::max);
                // Estimate generation depth (root row ~= 0), using vertical spacing as baseline.
                let gen_sum: f32 = members
                    .iter()
                    .map(|&idx| {
                        let g = -layout.nodes[idx].center.y / V_SPACING;
                        if g.is_finite() && g > 0.0 { g } else { 0.0 }
                    })
                    .sum();
                let gen_avg = if members.is_empty() {
                    0.0
                } else {
                    gen_sum / (members.len() as f32)
                };
                group_bounds.push((left, right, members, gen_avg));
            }

            // Iteratively resolve overlaps by symmetrically pushing groups apart.
            if group_bounds.len() > 1 {
                let mut changed = true;
                let mut iter = 0;
                while changed && iter < 20 {
                    changed = false;
                    iter += 1;
                    for i in 0..group_bounds.len().saturating_sub(1) {
                        let right_end = group_bounds[i].1;
                        let next_left = group_bounds[i + 1].0;
                        let gap = next_left - right_end;
                        // scale required gap by generation average for this pair
                        let pair_gen = (group_bounds[i].3 + group_bounds[i + 1].3) * 0.5;
                        let needed_gap_pair = needed_gap_world * (1.0 + pair_gen * GEN_GAP_FACTOR);
                        if gap < needed_gap_pair {
                            let delta = needed_gap_pair - gap;
                            // split the delta symmetrically
                            let left_shift = delta * 0.5;
                            let right_shift = delta - left_shift;
                            // move left-side groups left
                            for j in 0..=i {
                                let members = &group_bounds[j].2;
                                for &idx in members.iter() {
                                    layout.nodes[idx].center.x -= left_shift;
                                }
                                group_bounds[j].0 -= left_shift;
                                group_bounds[j].1 -= left_shift;
                            }
                            // move right-side groups right
                            for j in (i + 1)..group_bounds.len() {
                                let members = &group_bounds[j].2;
                                for &idx in members.iter() {
                                    layout.nodes[idx].center.x += right_shift;
                                }
                                group_bounds[j].0 += right_shift;
                                group_bounds[j].1 += right_shift;
                            }
                            changed = true;
                        }
                    }
                }

                // Re-center the whole component around the original center to avoid drift
                let new_left = group_bounds.first().map(|g| g.0).unwrap_or(0.0);
                let new_right = group_bounds.last().map(|g| g.1).unwrap_or(0.0);
                let new_center = (new_left + new_right) * 0.5;
                let shift_back = center_x - new_center;
                if shift_back.abs() > 0.0001 {
                    for grp in &group_bounds {
                        for &idx in grp.2.iter() {
                            layout.nodes[idx].center.x += shift_back;
                        }
                    }
                }
            }
        }
    }

    uncross_disjoint_parent_rows(layout);
}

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
