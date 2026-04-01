use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};
use gpui::{PathBuilder, canvas, point, prelude::*, px, rgb};

use crate::gui::{
    CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, H_SPACING, NAME_LINE_CHARS,
    NAME_MAX_CHARS, NODE_RADIUS, SIDEBAR_WIDTH, V_SPACING, i18n,
};
use super::tree::{EdgeRole, GenderTone, GraphLayout, NodePoint, NodeRole, VisualEdge, VisualNode};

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


pub(crate) fn family_level_nodes<'a>(tree: &'a FamilyTree, key: &str) -> &'a [PersonSummary] {
    tree.levels
        .iter()
        .find(|level| level.label.to_lowercase().contains(key))
        .map(|level| level.nodes.as_slice())
        .unwrap_or(&[])
}

pub(crate) fn dedupe_edges(edges: &mut Vec<VisualEdge>) {
    let mut seen = HashSet::new();
    edges.retain(|edge| {
        let ordered = if edge.from <= edge.to {
            (edge.from, edge.to, edge.role as u8)
        } else {
            (edge.to, edge.from, edge.role as u8)
        };
        seen.insert(ordered)
    });
}

pub(crate) fn display_name(person: &PersonSummary) -> String {
    let base = person
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(person.person_id.as_str());
    let mut label = base.chars().take(NAME_MAX_CHARS).collect::<String>();
    if base.chars().count() > NAME_MAX_CHARS {
        label.push('…');
    }
    label
}

pub(crate) fn wrap_name_lines(name: &str) -> Vec<String> {
    let parts = name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut index = 0usize;

    for _ in 0..2 {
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

            if candidate.chars().count() <= NAME_LINE_CHARS {
                line = candidate;
                index += 1;
                continue;
            }

            if line.is_empty() {
                // Fallback for a single token longer than the line width.
                line = if NAME_LINE_CHARS > 1 {
                    let mut clipped = word
                        .chars()
                        .take(NAME_LINE_CHARS.saturating_sub(1))
                        .collect::<String>();
                    clipped.push('…');
                    clipped
                } else {
                    "…".to_string()
                };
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
        if last.chars().count() >= NAME_LINE_CHARS {
            *last = if NAME_LINE_CHARS > 1 {
                let mut clipped = last
                    .chars()
                    .take(NAME_LINE_CHARS.saturating_sub(1))
                    .collect::<String>();
                clipped.push('…');
                clipped
            } else {
                "…".to_string()
            };
        } else {
            last.push('…');
        }
    }

    lines
}

pub(crate) fn node_fill(
    role: NodeRole,
    is_stub: bool,
    gender: Option<&str>,
    has_portrait: bool,
    stub_color: gpui::Rgba,
) -> gpui::Rgba {
    if !has_portrait && let Some(tone) = gender_tone(gender) {
        return match tone {
            GenderTone::Male => rgb(0x1F3A5E),
            GenderTone::Female => rgb(0x6B1F3A),
        };
    }

    if is_stub {
        return stub_color;
    }

    match role {
        NodeRole::Root => rgb(0x1F3A5E),
        NodeRole::Ancestor => rgb(0x1F3A5E),
        NodeRole::Spouse => rgb(0x1F3A2B),
        NodeRole::Child => rgb(0x2A3540),
        NodeRole::Sibling => rgb(0x2A2A40),
    }
}

pub(crate) fn edge_color(
    role: EdgeRole,
    muted_color: gpui::Rgba,
    cyan_color: gpui::Rgba,
) -> gpui::Rgba {
    match role {
        EdgeRole::Parent => muted_color,
        EdgeRole::Spouse => rgb(0x61AFEF),
        EdgeRole::Child => rgb(0xA678F7),
        EdgeRole::Sibling => cyan_color,
    }
}

pub(crate) fn gender_tone(gender: Option<&str>) -> Option<GenderTone> {
    let normalized = gender?.trim().to_lowercase();
    if normalized.is_empty() {
        return None;
    }
    if normalized.starts_with('m') || normalized.contains("male") || normalized.contains("masc") {
        return Some(GenderTone::Male);
    }
    if normalized.starts_with('f') || normalized.contains("female") || normalized.contains("fem") {
        return Some(GenderTone::Female);
    }
    None
}

pub(crate) fn find_person_lookup_matches(
    people: &[PersonLookupRow],
    query: &str,
    limit: usize,
) -> Vec<PersonLookupRow> {
    let query = query.trim().to_lowercase();
    if query.is_empty() || limit == 0 {
        return Vec::new();
    }

    let mut exact = Vec::new();
    let mut starts = Vec::new();
    let mut contains = Vec::new();

    for person in people {
        let name = person
            .name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_lowercase();
        let id = person.person_id.to_lowercase();

        if id == query || name == query {
            exact.push(person.clone());
        } else if id.starts_with(&query) || name.starts_with(&query) {
            starts.push(person.clone());
        } else if id.contains(&query) || name.contains(&query) {
            contains.push(person.clone());
        }
    }

    exact
        .into_iter()
        .chain(starts)
        .chain(contains)
        .take(limit)
        .collect()
}

pub(crate) fn person_year_span(person: &PersonSummary) -> Option<String> {
    let birth = person
        .birth_date
        .as_deref()
        .and_then(extract_year_from_text)
        .or_else(|| person.lifespan.as_deref().and_then(extract_year_from_text));
    let death = person
        .death_date
        .as_deref()
        .and_then(extract_year_from_text)
        .or_else(|| {
            person
                .lifespan
                .as_deref()
                .and_then(extract_last_year_from_text)
        });

    match (birth, death) {
        (Some(b), Some(d)) => Some(format!("{b}-{d}")),
        (Some(b), None) => Some(format!("{b}-…")),
        (None, Some(d)) => Some(format!("…-{d}")),
        (None, None) => None,
    }
}

pub(crate) fn extract_year_from_text(value: &str) -> Option<i32> {
    familybook::domain::text::extract_year(value)
}

pub(crate) fn extract_last_year_from_text(value: &str) -> Option<i32> {
    let chars = value.chars().collect::<Vec<_>>();
    if chars.len() < 4 {
        return None;
    }
    for idx in (0..=chars.len() - 4).rev() {
        let slice = chars[idx..idx + 4].iter().collect::<String>();
        if slice.chars().all(|ch| ch.is_ascii_digit())
            && let Ok(year) = slice.parse::<i32>()
            && (1000..=2200).contains(&year)
        {
            return Some(year);
        }
    }
    None
}

pub(crate) fn pedigree_slot_x(slot: u32, generation: u32, max_gen: u32) -> f32 {
    const MAX_LAYOUT_GEN: u32 = 5;
    const LEAF_SPACING: f32 = 90.0;
    if slot == 0 {
        return 0.0;
    }
    let layout_max = max_gen.min(MAX_LAYOUT_GEN);
    if layout_max == 0 || generation >= layout_max {
        return 0.0;
    }
    let leaf_level = layout_max - 1;
    let leaves_under = 1u32 << (leaf_level.saturating_sub(generation));
    let pos_in_gen = slot.saturating_sub(1u32 << generation) as f32;
    let leftmost_leaf = pos_in_gen * leaves_under as f32;
    let center_leaf = leftmost_leaf + (leaves_under as f32 - 1.0) / 2.0;
    let total_leaves = (1u32 << leaf_level) as f32;
    let chart_center_leaf = (total_leaves - 1.0) / 2.0;
    (center_leaf - chart_center_leaf) * LEAF_SPACING
}

pub(crate) fn edge_points(
    role: EdgeRole,
    from_center: NodePoint,
    to_center: NodePoint,
    radius: f32,
    card_half_w: f32,
    from_card_bottom_offset: f32,
    to_card_bottom_offset: f32,
) -> Vec<NodePoint> {
    match role {
        EdgeRole::Spouse | EdgeRole::Sibling => {
            let direction = if to_center.x >= from_center.x {
                1.0
            } else {
                -1.0
            };
            let start = NodePoint::new(from_center.x + card_half_w * direction, from_center.y);
            let end = NodePoint::new(to_center.x - card_half_w * direction, to_center.y);
            vec![start, end]
        }
        EdgeRole::Parent | EdgeRole::Child => {
            let going_down = to_center.y >= from_center.y;
            let start_y = if going_down {
                from_center.y + from_card_bottom_offset
            } else {
                from_center.y - radius
            };
            let end_y = if going_down {
                to_center.y - radius
            } else {
                to_center.y + to_card_bottom_offset
            };
            let mid_y = (start_y + end_y) / 2.0;
            vec![
                NodePoint::new(from_center.x, start_y),
                NodePoint::new(from_center.x, mid_y),
                NodePoint::new(to_center.x, mid_y),
                NodePoint::new(to_center.x, end_y),
            ]
        }
    }
}

#[allow(dead_code)]
pub(crate) fn debug_layout(layout: &GraphLayout) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "nodes={} edges={}",
        layout.nodes.len(),
        layout.edges.len()
    );
    out
}

