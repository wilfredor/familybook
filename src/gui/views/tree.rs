use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};
use gpui::{
    Context, IntoElement, MouseButton, ObjectFit, PathBuilder, Window, canvas, div, point,
    prelude::*, px, rgb,
};

use crate::gui::views::person_form::FormContext;
use crate::gui::{
    GpuiRoot, H_SPACING, NAME_LINE_CHARS, NAME_MAX_CHARS, NODE_RADIUS, SIDEBAR_WIDTH, V_SPACING,
};

pub(crate) fn pick_save_path(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(default_name)
        .save_file()
}

pub(crate) fn format_zoom_percent(zoom: f32) -> String {
    format!("{}%", (zoom * 100.0).round() as i32)
}

pub(crate) fn initials_from_name(name: &str) -> String {
    let mut initials = String::new();
    for part in name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
        .take(2)
    {
        if let Some(ch) = part.chars().next() {
            initials.push(ch.to_ascii_uppercase());
        }
    }
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NodePoint {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl NodePoint {
    pub(crate) const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeRole {
    Root,
    Ancestor,
    Spouse,
    Child,
    Sibling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeRole {
    Parent,
    Spouse,
    Child,
    Sibling,
}

#[derive(Debug, Clone)]
pub(crate) struct VisualNode {
    pub(crate) person_id: String,
    pub(crate) name: String,
    pub(crate) center: NodePoint,
    pub(crate) role: NodeRole,
    pub(crate) is_stub: bool,
    pub(crate) gender: Option<String>,
    pub(crate) has_portrait: bool,
    pub(crate) portrait_url: Option<String>,
    pub(crate) years_label: Option<String>,
    pub(crate) has_parents: bool,
    pub(crate) has_children: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VisualEdge {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) role: EdgeRole,
}

#[derive(Debug, Clone)]
pub(crate) struct GraphLayout {
    pub(crate) nodes: Vec<VisualNode>,
    pub(crate) edges: Vec<VisualEdge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GenderTone {
    Male,
    Female,
}

pub(crate) fn layout_from_sources(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
    siblings_map: &HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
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

    let mut spouse_ids = Vec::new();
    if let Some(family) = family_tree {
        let spouses = family_level_nodes(family, "spouse");
        for (idx, spouse) in spouses.iter().enumerate() {
            let x = (idx as f32 + 1.0) * H_SPACING;
            let spouse_idx = insert_node(
                &mut nodes,
                &mut node_index_by_id,
                spouse,
                NodePoint::new(x, 0.0),
                NodeRole::Spouse,
            );
            spouse_ids.push(nodes[spouse_idx].person_id.clone());
            if spouse_idx != root_idx {
                edges.push(VisualEdge {
                    from: root_idx,
                    to: spouse_idx,
                    role: EdgeRole::Spouse,
                });
            }
        }

        let children = family_level_nodes(family, "child");
        let total = children.len().max(1);
        let span = (total.saturating_sub(1) as f32) * H_SPACING;
        for (idx, child) in children.iter().enumerate() {
            let x = idx as f32 * H_SPACING - span / 2.0;
            let child_idx = insert_node(
                &mut nodes,
                &mut node_index_by_id,
                child,
                NodePoint::new(x, V_SPACING),
                NodeRole::Child,
            );
            if child_idx != root_idx {
                edges.push(VisualEdge {
                    from: root_idx,
                    to: child_idx,
                    role: EdgeRole::Child,
                });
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

    dedupe_edges(&mut edges);

    Some(GraphLayout { nodes, edges })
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
) -> Vec<NodePoint> {
    let overlap = (radius * 0.12).clamp(1.0, 4.0);
    let anchor_radius = (radius - overlap).max(0.0);

    match role {
        EdgeRole::Spouse | EdgeRole::Sibling => {
            let direction = if to_center.x >= from_center.x {
                1.0
            } else {
                -1.0
            };
            let start = NodePoint::new(from_center.x + anchor_radius * direction, from_center.y);
            let end = NodePoint::new(to_center.x - anchor_radius * direction, to_center.y);
            vec![start, end]
        }
        EdgeRole::Parent | EdgeRole::Child => {
            let direction = if to_center.y >= from_center.y {
                1.0
            } else {
                -1.0
            };
            let start = NodePoint::new(from_center.x, from_center.y + anchor_radius * direction);
            let end = NodePoint::new(to_center.x, to_center.y - anchor_radius * direction);
            let mid_y = (start.y + end.y) / 2.0;
            vec![
                start,
                NodePoint::new(start.x, mid_y),
                NodePoint::new(end.x, mid_y),
                end,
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

impl GpuiRoot {
    pub(crate) fn render_tree_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = &self.theme;
        let vp = window.viewport_size();
        self.tree_w = (f32::from(vp.width) - SIDEBAR_WIDTH).max(100.0);
        self.tree_h = f32::from(vp.height).max(100.0);

        let radius = (NODE_RADIUS * self.zoom).clamp(16.0, 72.0);
        let line_width = (1.7 * self.zoom).clamp(1.0, 2.6);
        let selected_id = self.selected_person_id.clone();
        let zoom_value = self.zoom;
        let pan_x = self.pan_x;
        let pan_y = self.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let layout = self.layout.clone();
        let node_stub_color: gpui::Rgba = theme.tokens.colors.bg.hover.into();
        let edge_muted_color: gpui::Rgba = theme.tokens.colors.text.muted.into();
        let edge_cyan_color: gpui::Rgba = theme.tokens.colors.tech.code_inline.into();

        let canvas_layer = canvas(
            move |_, _, _| {},
            move |bounds, _, window, _| {
                let Some(layout) = layout.as_ref() else {
                    return;
                };
                let origin_x = f32::from(bounds.origin.x);
                let origin_y = f32::from(bounds.origin.y);

                for edge in &layout.edges {
                    let Some(from) = layout.nodes.get(edge.from) else {
                        continue;
                    };
                    let Some(to) = layout.nodes.get(edge.to) else {
                        continue;
                    };

                    let from_center = NodePoint::new(
                        origin_x + half_w + pan_x + from.center.x * zoom_value,
                        origin_y + half_h + pan_y + from.center.y * zoom_value,
                    );
                    let to_center = NodePoint::new(
                        origin_x + half_w + pan_x + to.center.x * zoom_value,
                        origin_y + half_h + pan_y + to.center.y * zoom_value,
                    );

                    let points = edge_points(edge.role, from_center, to_center, radius);
                    let mut builder = PathBuilder::stroke(px(line_width));
                    for (idx, p) in points.iter().enumerate() {
                        let gp = point(px(p.x), px(p.y));
                        if idx == 0 {
                            builder.move_to(gp);
                        } else {
                            builder.line_to(gp);
                        }
                    }
                    if let Ok(path) = builder.build() {
                        window.paint_path(
                            path,
                            edge_color(edge.role, edge_muted_color, edge_cyan_color),
                        );
                    }
                }
            },
        )
        .size_full();

        let tree_w = self.tree_w;
        let tree_h = self.tree_h;

        let mut scene = div()
            .id("tree-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .track_scroll(&self.scroll_handle)
            .bg(theme.tokens.colors.bg.panel)
            .child(canvas_layer)
            .on_scroll_wheel(cx.listener(Self::on_tree_scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_tree_mouse_down))
            .on_mouse_move(cx.listener(Self::on_tree_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::on_tree_mouse_up));

        if self.hand_tool_enabled {
            scene = scene.cursor_move();
        }

        if let Some(layout) = self.layout.as_ref() {
            let mut node_elements = Vec::with_capacity(layout.nodes.len());
            let mut open_menu_element: Option<gpui::AnyElement> = None;
            for (node_idx, node) in layout.nodes.iter().enumerate() {
                let center = self.world_to_scene(node.center);
                let is_selected = selected_id
                    .as_deref()
                    .is_some_and(|selected| selected == node.person_id.as_str());
                let border_color = if is_selected {
                    theme.tokens.colors.accent.default
                } else {
                    theme.tokens.colors.text.secondary
                };
                let border_width = if is_selected { 3.0 } else { 1.6 };
                let node_box_w = (radius * 2.0 + 90.0).max(150.0);
                let initials = initials_from_name(&node.name);
                let lines = wrap_name_lines(&node.name);
                let role_fill = node_fill(
                    node.role,
                    node.is_stub,
                    node.gender.as_deref(),
                    node.has_portrait,
                    node_stub_color,
                );
                let pid = node.person_id.clone();
                let card_extra_height = if node.years_label.is_some() {
                    88.0
                } else {
                    70.0
                };

                let portrait_path = node
                    .portrait_url
                    .as_deref()
                    .filter(|p| std::path::Path::new(p).exists());
                let circle: gpui::AnyElement = if let Some(path) = portrait_path {
                    let arc_path: std::sync::Arc<std::path::Path> =
                        std::sync::Arc::from(std::path::Path::new(path));
                    // Outer ring: border only.
                    // Image uses object_fit::Fill so new_bounds == bounds exactly,
                    // allowing rounded_full on the img to produce a perfect circle mask.
                    let inner = (radius - border_width).max(0.0);
                    div()
                        .w(px(radius * 2.0))
                        .h(px(radius * 2.0))
                        .rounded_full()
                        .border(px(border_width))
                        .border_color(border_color)
                        .flex_shrink_0()
                        .child(
                            gpui::img(arc_path)
                                .w(px(inner * 2.0))
                                .h(px(inner * 2.0))
                                .rounded_full()
                                .object_fit(ObjectFit::Fill),
                        )
                        .into_any_element()
                } else {
                    div()
                        .w(px(radius * 2.0))
                        .h(px(radius * 2.0))
                        .rounded_full()
                        .bg(role_fill)
                        .border(px(border_width))
                        .border_color(border_color)
                        .flex()
                        .justify_center()
                        .items_center()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(initials)
                        .into_any_element()
                };

                let mut card = div()
                    .id(("node", node_idx))
                    .absolute()
                    .left(px(center.x - node_box_w * 0.5))
                    .top(px(center.y - radius))
                    .w(px(node_box_w))
                    .h(px(radius * 2.0 + card_extra_height))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(circle);

                if self.zoom >= 0.52 {
                    let mut name_block = div()
                        .mt_1()
                        .px_2()
                        .py_0p5()
                        .bg(theme.tokens.colors.bg.panel)
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .text_center()
                                .child(lines.first().cloned().unwrap_or_default()),
                        );
                    if let Some(second) = lines.get(1) {
                        name_block = name_block.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .text_center()
                                .child(second.clone()),
                        );
                    }
                    if let Some(years) = &node.years_label {
                        name_block = name_block.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .text_center()
                                .child(years.clone()),
                        );
                    }
                    card = card.child(name_block);
                }

                {
                    let pid_click = pid.clone();
                    card = card.on_click(cx.listener(move |this, _, _, cx| {
                        if !this.drag_moved {
                            this.select_root_from_node(pid_click.clone(), cx);
                        }
                    }));
                }

                // Action buttons — visible at zoom >= 0.52
                let is_menu_open = self.node_add_menu_open.as_deref() == Some(pid.as_str());
                if self.zoom >= 0.52 {
                    let node_has_parents = node.has_parents;
                    let node_has_children = node.has_children;
                    let siblings_expanded = self.expanded_siblings.contains(&pid);

                    let pid_add_toggle = pid.clone();
                    let pid_expand_up = pid.clone();
                    let pid_expand_down = pid.clone();
                    let pid_siblings = pid.clone();

                    let add_toggle_id = gpui::SharedString::from(format!("node-add-{node_idx}"));
                    let exp_up_id = gpui::SharedString::from(format!("node-eu-{node_idx}"));
                    let exp_dn_id = gpui::SharedString::from(format!("node-ed-{node_idx}"));
                    let exp_sib_id = gpui::SharedString::from(format!("node-sib-{node_idx}"));

                    let btn_row = div()
                        .mt_1()
                        .flex()
                        .gap_1()
                        .justify_center()
                        // Single "+" toggle button
                        .child({
                            let d = div()
                                .id(add_toggle_id)
                                .px_1()
                                .py_0p5()
                                .rounded(px(3.0))
                                .text_xs()
                                .cursor_pointer()
                                .hover(|h| {
                                    h.bg(theme.tokens.colors.bg.selected)
                                        .text_color(theme.tokens.colors.text.primary)
                                });
                            let d = if is_menu_open {
                                d.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.text.primary)
                            } else {
                                d.text_color(theme.tokens.colors.text.muted)
                            };
                            d.child(if is_menu_open { "✕" } else { "+" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if this.node_add_menu_open.as_deref()
                                        == Some(pid_add_toggle.as_str())
                                    {
                                        this.node_add_menu_open = None;
                                    } else {
                                        this.node_add_menu_open = Some(pid_add_toggle.clone());
                                    }
                                    cx.notify();
                                }))
                        })
                        // Expand up (ancestors) — only if person has parents
                        .when(node_has_parents, |row| {
                            row.child(
                                div()
                                    .id(exp_up_id)
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.warning)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.hover)
                                            .text_color(theme.tokens.colors.status.warning)
                                    })
                                    .child("↑")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.expand_ancestors_from(pid_expand_up.clone(), cx);
                                    })),
                            )
                        })
                        // Expand down (focus as root to see children) — only if person has children
                        .when(node_has_children, |row| {
                            row.child(
                                div()
                                    .id(exp_dn_id)
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.hover)
                                            .text_color(theme.tokens.colors.status.success)
                                    })
                                    .child("↓")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.select_root_from_node(pid_expand_down.clone(), cx);
                                    })),
                            )
                        })
                        // Toggle siblings — only if person has parents (could have siblings)
                        .when(node_has_parents, |row| {
                            let d = div()
                                .id(exp_sib_id)
                                .px_1()
                                .py_0p5()
                                .rounded(px(3.0))
                                .text_xs()
                                .cursor_pointer();
                            let d = if siblings_expanded {
                                d.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.tech.code_inline)
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.hover)
                                            .text_color(theme.tokens.colors.tech.code_inline)
                                    })
                            } else {
                                d.text_color(theme.tokens.colors.tech.code_inline)
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.selected)
                                            .text_color(theme.tokens.colors.tech.code_inline)
                                    })
                            };
                            row.child(d.child("↔").on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_siblings_for_node(pid_siblings.clone(), cx);
                            })))
                        });

                    card = card.child(btn_row);

                    // Inline dropdown menu — only rendered when open for this node
                    if is_menu_open {
                        let pid_son = pid.clone();
                        let pid_dau = pid.clone();
                        let pid_fat = pid.clone();
                        let pid_mot = pid.clone();
                        let pid_spouse = pid.clone();

                        let menu = div()
                            .mt_0p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .bg(theme.tokens.colors.bg.panel)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .p_1()
                            // + Hijo
                            .child(
                                div()
                                    .id(("node-son", node_idx))
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.hover)
                                            .text_color(theme.tokens.colors.status.success)
                                    })
                                    .child("↓ Agregar hijo")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.node_add_menu_open = None;
                                        this.open_person_form(
                                            FormContext::AsSonOf(pid_son.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            // + Hija
                            .child(
                                div()
                                    .id(("node-dau", node_idx))
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.hover)
                                            .text_color(theme.tokens.colors.status.success)
                                    })
                                    .child("↓ Agregar hija")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.node_add_menu_open = None;
                                        this.open_person_form(
                                            FormContext::AsDaughterOf(pid_dau.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            // + Padre
                            .child(
                                div()
                                    .id(("node-fat", node_idx))
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.selected)
                                            .text_color(theme.tokens.colors.text.primary)
                                    })
                                    .child("↑ Agregar padre")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.node_add_menu_open = None;
                                        this.open_person_form(
                                            FormContext::AsFatherOf(pid_fat.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            // + Madre
                            .child(
                                div()
                                    .id(("node-mot", node_idx))
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.tech.code_inline)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.selected)
                                            .text_color(theme.tokens.colors.text.primary)
                                    })
                                    .child("↑ Agregar madre")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.node_add_menu_open = None;
                                        this.open_person_form(
                                            FormContext::AsMotherOf(pid_mot.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            // + Cónyuge
                            .child(
                                div()
                                    .id(("node-sp", node_idx))
                                    .px_1()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .hover(|h| {
                                        h.bg(theme.tokens.colors.bg.selected)
                                            .text_color(theme.tokens.colors.accent.hover)
                                    })
                                    .child("+ Agregar cónyuge")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.node_add_menu_open = None;
                                        this.open_person_form(
                                            FormContext::AsSpouseOf(pid_spouse.clone()),
                                            cx,
                                        );
                                    })),
                            );

                        card = card.child(menu);
                    }
                }

                if is_menu_open {
                    open_menu_element = Some(card.into_any_element());
                } else {
                    node_elements.push(card.into_any_element());
                }
            }
            // Render the node with an open menu last so it appears on top of all other nodes.
            if let Some(el) = open_menu_element {
                node_elements.push(el);
            }
            scene = scene.children(node_elements);
        } else {
            scene = scene.child(
                div()
                    .absolute()
                    .top(px(tree_h * 0.5 - 14.0))
                    .left(px(tree_w * 0.5 - 180.0))
                    .w(px(360.0))
                    .text_center()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("No hay datos de arbol para mostrar"),
            );
        }

        let root_name = self
            .person_lookup
            .iter()
            .find(|person| person.person_id == self.root_person_id)
            .and_then(|person| person.name.clone())
            .unwrap_or_else(|| self.root_person_id.clone());

        let fullscreen = window.is_fullscreen();
        let zoom_percent = format_zoom_percent(self.zoom);
        let tree_search_query = self.tree_search_input.read(cx).content().trim().to_string();
        let tree_search_matches =
            find_person_lookup_matches(&self.person_lookup, &tree_search_query, 6);
        let tree_search_input = self.tree_search_input.clone();

        let controls = div()
            .absolute()
            .top(px(12.0))
            .right(px(12.0))
            .p_2()
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(theme.tokens.colors.bg.app)
            .shadow_sm()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("zoom_out")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_sm()
                            .child("-")
                            .on_click(cx.listener(Self::on_zoom_out)),
                    )
                    .child(
                        div()
                            .id("zoom_in")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_sm()
                            .child("+")
                            .on_click(cx.listener(Self::on_zoom_in)),
                    )
                    .child(
                        div()
                            .id("zoom_reset")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(zoom_percent)
                            .on_click(cx.listener(Self::on_zoom_reset)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("toggle_hand")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .when(self.hand_tool_enabled, |this| {
                                this.bg(theme.tokens.colors.bg.selected)
                            })
                            .when(!self.hand_tool_enabled, |this| {
                                this.bg(theme.tokens.colors.bg.panel)
                            })
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Mano")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.hand_tool_enabled = !this.hand_tool_enabled;
                                if !this.hand_tool_enabled {
                                    this.dragging = false;
                                    this.drag_button = None;
                                    this.drag_start_cursor = None;
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("toggle_fullscreen")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(if fullscreen {
                                "Salir pantalla completa"
                            } else {
                                "Pantalla completa"
                            })
                            .on_click(cx.listener(|_, _, window, cx| {
                                window.toggle_fullscreen();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("print_tree")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Imprimir")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.print_tree() {
                                    this.set_error(format!("imprimir arbol: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save_svg")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Guardar SVG")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.export_svg() {
                                    this.set_error(format!("exportar svg: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save_pdf")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child("Guardar PDF")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.export_pdf() {
                                    this.set_error(format!("exportar pdf: {err:#}"));
                                }
                                cx.notify();
                            })),
                    ),
            );

        let header = div()
            .absolute()
            .top(px(12.0))
            .left(px(12.0))
            .p_2()
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(theme.tokens.colors.bg.app)
            .text_xs()
            .text_color(theme.tokens.colors.text.secondary)
            .flex()
            .flex_col()
            .gap_0p5()
            .child("Árbol genealógico")
            .child(format!("Raiz: {}", self.root_person_id))
            .child(root_name)
            .child("Rueda: desplaza | Ctrl/⌘+rueda: zoom | Clic: nueva raiz")
            .when(self.tree_loading, |d| {
                d.child(
                    div()
                        .text_color(theme.tokens.colors.status.warning)
                        .child("Cargando arbol..."),
                )
            })
            .child({
                let depth = self.pedigree_depth;
                let mut depth_row = div().flex().flex_row().gap_1().items_center().mt_1().child(
                    div()
                        .text_color(theme.tokens.colors.text.muted)
                        .child("Gen:"),
                );
                for d in [3usize, 5, 7, 8] {
                    let is_sel = depth == d;
                    depth_row = depth_row.child(
                        div()
                            .id(("depth_btn", d))
                            .px_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .cursor_pointer()
                            .when(is_sel, |x| {
                                x.bg(theme.tokens.colors.accent.default)
                                    .text_color(theme.tokens.colors.text.inverse)
                            })
                            .when(!is_sel, |x| {
                                x.bg(theme.tokens.colors.bg.panel)
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            })
                            .child(d.to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pedigree_depth = d;
                                let root = this.root_person_id.clone();
                                if !root.is_empty() {
                                    this.load_tree_for_root_async(root, false, cx);
                                }
                                cx.notify();
                            })),
                    );
                }
                let mut search_section = div()
                    .mt_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Buscar raiz"),
                    )
                    .child(tree_search_input.clone())
                    .child(
                        div()
                            .id("tree_search_go")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .text_center()
                            .child("Ir al primer resultado")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let query =
                                    this.tree_search_input.read(cx).content().trim().to_string();
                                if query.is_empty() {
                                    return;
                                }
                                if let Some(first) =
                                    find_person_lookup_matches(&this.person_lookup, &query, 1)
                                        .into_iter()
                                        .next()
                                {
                                    this.select_root_from_node(first.person_id, cx);
                                } else {
                                    this.set_error(format!(
                                        "No se encontro persona para '{query}'"
                                    ));
                                    cx.notify();
                                }
                            })),
                    );

                if !tree_search_query.is_empty() {
                    search_section = search_section.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{} coincidencias", tree_search_matches.len())),
                    );
                }

                if !tree_search_matches.is_empty() {
                    let mut matches_list = div().flex().flex_col().gap_0p5();

                    for (idx, person) in tree_search_matches.iter().enumerate() {
                        let pid = person.person_id.clone();
                        let label = person
                            .name
                            .clone()
                            .filter(|name| !name.trim().is_empty())
                            .map_or_else(|| pid.clone(), |name| format!("{name} · {pid}"));
                        matches_list = matches_list.child(
                            div()
                                .id(("tree_search_match", idx))
                                .px_2()
                                .py_0p5()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(theme.tokens.colors.bg.panel)
                                .text_xs()
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_root_from_node(pid.clone(), cx);
                                })),
                        );
                    }
                    search_section = search_section.child(matches_list);
                }

                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(depth_row)
                    .child(search_section)
            });

        // Selected person info panel (bottom left)
        let selected_info: gpui::AnyElement = if let Some(pid) = &self.selected_person_id {
            let person_name = self
                .person_detail
                .as_ref()
                .filter(|d| &d.person.person_id == pid)
                .and_then(|d| d.person.name.clone())
                .or_else(|| {
                    self.person_lookup
                        .iter()
                        .find(|p| &p.person_id == pid)
                        .and_then(|p| p.name.clone())
                })
                .unwrap_or_else(|| pid.clone());
            let lifespan = self
                .person_detail
                .as_ref()
                .filter(|d| &d.person.person_id == pid)
                .and_then(|d| d.person.lifespan.clone())
                .unwrap_or_default();
            div()
                .absolute()
                .bottom(px(12.0))
                .left(px(12.0))
                .p_2()
                .border_1()
                .border_color(theme.tokens.colors.accent.default)
                .bg(theme.tokens.colors.bg.selected)
                .text_xs()
                .text_color(theme.tokens.colors.text.inverse)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(person_name),
                )
                .when(!lifespan.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(lifespan),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let root = div()
            .size_full()
            .relative()
            .bg(theme.tokens.colors.text.inverse)
            .child(scene)
            .child(header)
            .child(controls)
            .child(selected_info);

        root
    }
}
