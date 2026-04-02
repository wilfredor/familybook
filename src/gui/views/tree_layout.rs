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
    // Use a multi-pass approach: each pass processes entries whose anchor node is
    // already in the layout (possibly just added by a prior pass). This allows
    // expanding ancestors multiple levels beyond the pedigree depth.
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
                        inserted_parent_indices.push(par_idx);
                    }
                }
                // When a node has exactly two visible parents, render them as a dedicated
                // family bracket so each ancestor branch stays visually separated.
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

    Some(GraphLayout {
        nodes,
        edges,
        family_brackets,
    })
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
    // Small extra vertical breathing room to improve separation of distant generations.
    let vertical_extra_factor: f32 = 1.15;
    // Cards are now zoom-scaled on screen, so overlap constraints should be kept
    // in world units (not divided by zoom) to preserve stable geometry while zooming.
    let needed_gap_world = CARD_W + padding_px;
    let needed_v_gap_world = (CARD_H + padding_px) * vertical_extra_factor;

    // Build generation groups by snapping node y to integer multiples of V_SPACING.
    let mut gen_map: std::collections::BTreeMap<i32, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (i, node) in layout.nodes.iter().enumerate() {
        let g = (node.center.y / V_SPACING).round() as i32;
        gen_map.entry(g).or_default().push(i);
    }

    if gen_map.len() > 1 {
        // Sorted generation keys (from top-most row to bottom-most)
        let gens: Vec<i32> = gen_map.keys().copied().collect();
        // Original row y positions as exact multiples of V_SPACING
        let rows: Vec<f32> = gens.iter().map(|g| (*g as f32) * V_SPACING).collect();
        let center_y = rows.iter().sum::<f32>() / (rows.len() as f32);

        // Per-generation vertical gap scaling
        const V_GEN_FACTOR: f32 = 0.30; // stronger multiplier for vertical spacing
        const V_GEN_POW: f32 = 1.25; // non-linear exponent for distant generations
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
            let needed_pair_gap = needed_v_gap_world * (1.0 + gen_scale * V_GEN_FACTOR);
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

    // Build downward adjacency (parent -> child) based on y positions so we can estimate subtree sizes.
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in &layout.edges {
        if e.from < n && e.to < n {
            let from_y = layout.nodes[e.from].center.y;
            let to_y = layout.nodes[e.to].center.y;
            if to_y > from_y {
                adj[e.from].push(e.to);
            } else if from_y > to_y {
                adj[e.to].push(e.from);
            }
        }
    }

    // Compute descendant counts per node (simple BFS), capped to avoid oversized weights.
    let mut desc_count: Vec<usize> = vec![0; n];
    for i in 0..n {
        let mut visited_d = vec![false; n];
        let mut stack = vec![i];
        visited_d[i] = true;
        let mut count = 0usize;
        while let Some(cur) = stack.pop() {
            for &ch in &adj[cur] {
                if !visited_d[ch] {
                    visited_d[ch] = true;
                    count += 1;
                    stack.push(ch);
                }
            }
        }
        desc_count[i] = count;
    }

    // Weight function: compute a lightweight float weight per node based on descendant count.
    // Use a small factor so nodes with more descendants get extra space but not whole extra card widths.
    let max_extra = 6usize;
    // Keep subtree weighting stable across zoom levels, so zoom behaves like a camera.
    let weight_factor: f32 = 0.08;
    let weights: Vec<f32> = desc_count
        .iter()
        .map(|&c| 1.0 + (c.min(max_extra) as f32) * weight_factor)
        .collect();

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
        for &node_idx in &comp {
            if let Some(gid) = node_group[node_idx] {
                if seen_groups.insert(gid) {
                    // include the bracket group, but only members that are in this component
                    let members = bracket_groups[gid]
                        .iter()
                        .copied()
                        .filter(|m| comp.contains(m))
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
            const GEN_GAP_FACTOR: f32 = 0.20; // extra gap per generation (tunable)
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
        };

        reflow_graph_layout(&mut layout, 1.0, 1200.0);

        for node in &layout.nodes {
            assert!(node.center.x.is_finite());
            assert!(node.center.y.is_finite());
        }
    }
}
