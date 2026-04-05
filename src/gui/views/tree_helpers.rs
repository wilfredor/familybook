use std::collections::HashSet;

use familybook::db::people::PersonLookupRow;
use familybook::db::tree::{FamilyTree, PersonSummary};

use super::tree_types::{EdgeRole, GenderTone, GraphLayout, NodePoint, NodeRole, VisualEdge};
use crate::gui::{NAME_LINE_CHARS, NAME_MAX_CHARS};

use gpui::rgb;

pub(crate) fn family_level_nodes<'a>(tree: &'a FamilyTree, key: &str) -> &'a [PersonSummary] {
    tree.levels
        .iter()
        .find(|level| level.label.to_lowercase().contains(key))
        .map(|level| level.nodes.as_slice())
        .unwrap_or(&[])
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct LayoutRelativeFlags {
    pub(crate) has_parent: bool,
    pub(crate) has_non_excluded_parent: bool,
    pub(crate) has_child: bool,
    pub(crate) has_non_excluded_child: bool,
}

pub(crate) fn layout_parent_child_edges(layout: &GraphLayout) -> Vec<VisualEdge> {
    let bracket_edge_count = layout
        .family_brackets
        .iter()
        .map(|(_, _, children)| children.len() * 2)
        .sum::<usize>();
    let mut edges = Vec::with_capacity(layout.edges.len() + bracket_edge_count);
    edges.extend(
        layout
            .edges
            .iter()
            .copied()
            .filter(|edge| matches!(edge.role, EdgeRole::Parent | EdgeRole::Child)),
    );
    for (root_idx, spouse_idx, children) in &layout.family_brackets {
        for &child_idx in children {
            edges.push(VisualEdge {
                from: *root_idx,
                to: child_idx,
                role: EdgeRole::Child,
            });
            edges.push(VisualEdge {
                from: *spouse_idx,
                to: child_idx,
                role: EdgeRole::Child,
            });
        }
    }
    edges
}

pub(crate) fn layout_relative_flags(
    layout: &GraphLayout,
    node_idx: usize,
    exclude_person_id: Option<&str>,
) -> LayoutRelativeFlags {
    let Some(node) = layout.nodes.get(node_idx) else {
        return LayoutRelativeFlags::default();
    };
    let node_y = node.center.y;
    let mut flags = LayoutRelativeFlags::default();

    for edge in layout_parent_child_edges(layout) {
        let other_idx = if edge.from == node_idx {
            Some(edge.to)
        } else if edge.to == node_idx {
            Some(edge.from)
        } else {
            None
        };
        let Some(other_idx) = other_idx else {
            continue;
        };
        let Some(other) = layout.nodes.get(other_idx) else {
            continue;
        };
        let is_excluded = exclude_person_id == Some(other.person_id.as_str());
        if other.center.y < node_y - 0.1 {
            flags.has_parent = true;
            if !is_excluded {
                flags.has_non_excluded_parent = true;
            }
        } else if other.center.y > node_y + 0.1 {
            flags.has_child = true;
            if !is_excluded {
                flags.has_non_excluded_child = true;
            }
        }
    }

    flags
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
            GenderTone::Male => rgb(0x1A3A60),   // azul medio — hombre
            GenderTone::Female => rgb(0x6A1A3E), // carmesí — mujer
        };
    }

    if is_stub {
        return stub_color;
    }

    match role {
        NodeRole::Root => rgb(0x4A3208),     // amber — raíz siempre visible
        NodeRole::Ancestor => rgb(0x1A345A), // azul marino — ancestros / pasado
        NodeRole::Spouse => rgb(0x1A3D2C),   // verde oscuro — pareja
        NodeRole::Child => rgb(0x1C3838),    // teal oscuro — descendientes / futuro
        NodeRole::Sibling => rgb(0x2C2555),  // índigo oscuro — hermanos / lateral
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
    if normalized.starts_with('f') || normalized.contains("female") || normalized.contains("fem") {
        return Some(GenderTone::Female);
    }
    if normalized.starts_with('m') || normalized == "male" || normalized.contains("masc") {
        return Some(GenderTone::Male);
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

pub(crate) use familybook::domain::text::extract_year as extract_year_from_text;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gender_tone_keeps_female_from_matching_male_substring() {
        assert_eq!(gender_tone(Some("female")), Some(GenderTone::Female));
        assert_eq!(gender_tone(Some("male")), Some(GenderTone::Male));
        assert_eq!(gender_tone(Some("masculino")), Some(GenderTone::Male));
        assert_eq!(gender_tone(Some("femenino")), Some(GenderTone::Female));
    }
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
    curved: bool,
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
            let p0_y = if going_down {
                from_center.y + from_card_bottom_offset
            } else {
                from_center.y - radius
            };
            let p3_y = if going_down {
                to_center.y - radius
            } else {
                to_center.y + to_card_bottom_offset
            };
            if curved {
                let gap = (p3_y - p0_y).abs().max(1.0);
                let ctrl = gap * 0.45;
                let (p1_y, p2_y) = if going_down {
                    (p0_y + ctrl, p3_y - ctrl)
                } else {
                    (p0_y - ctrl, p3_y + ctrl)
                };
                let dx = to_center.x - from_center.x;
                // If the edge is perfectly vertical, add a subtle horizontal bow
                // so curved mode never looks like a straight segment.
                let (p1_x, p2_x) = if dx.abs() < 1.0 {
                    let bow = (card_half_w * 0.28).clamp(6.0, 18.0);
                    let side = if from_center.x <= 0.0 { -1.0 } else { 1.0 };
                    (from_center.x + bow * side, to_center.x + bow * side)
                } else {
                    (from_center.x, to_center.x)
                };
                const STEPS: usize = 8;
                let mut pts = Vec::with_capacity(STEPS + 1);
                for i in 0..=STEPS {
                    let t = i as f32 / STEPS as f32;
                    let u = 1.0 - t;
                    let x = u * u * u * from_center.x
                        + 3.0 * u * u * t * p1_x
                        + 3.0 * u * t * t * p2_x
                        + t * t * t * to_center.x;
                    let y = u * u * u * p0_y
                        + 3.0 * u * u * t * p1_y
                        + 3.0 * u * t * t * p2_y
                        + t * t * t * p3_y;
                    pts.push(NodePoint::new(x, y));
                }
                pts
            } else {
                // Straight: vertical from parent → horizontal → vertical to child
                let mid_y = (p0_y + p3_y) / 2.0;
                vec![
                    NodePoint::new(from_center.x, p0_y),
                    NodePoint::new(from_center.x, mid_y),
                    NodePoint::new(to_center.x, mid_y),
                    NodePoint::new(to_center.x, p3_y),
                ]
            }
        }
    }
}

pub(crate) fn routed_parent_child_edge_points(
    from_center: NodePoint,
    to_center: NodePoint,
    radius: f32,
    from_card_bottom_offset: f32,
    to_card_bottom_offset: f32,
    curved: bool,
    lane_y: f32,
) -> Vec<NodePoint> {
    let going_down = to_center.y >= from_center.y;
    let p0_y = if going_down {
        from_center.y + from_card_bottom_offset
    } else {
        from_center.y - radius
    };
    let p3_y = if going_down {
        to_center.y - radius
    } else {
        to_center.y + to_card_bottom_offset
    };
    let lane_min = p0_y.min(p3_y) + 1.0;
    let lane_max = p0_y.max(p3_y) - 1.0;
    let lane_y = if lane_min <= lane_max {
        lane_y.clamp(lane_min, lane_max)
    } else {
        (p0_y + p3_y) * 0.5
    };

    if curved {
        const STEPS: usize = 8;
        let p0 = NodePoint::new(from_center.x, p0_y);
        let p1 = NodePoint::new(from_center.x, lane_y);
        let p2 = NodePoint::new(to_center.x, lane_y);
        let p3 = NodePoint::new(to_center.x, p3_y);
        let mut pts = Vec::with_capacity(STEPS + 1);
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            let u = 1.0 - t;
            let x = u * u * u * p0.x
                + 3.0 * u * u * t * p1.x
                + 3.0 * u * t * t * p2.x
                + t * t * t * p3.x;
            let y = u * u * u * p0.y
                + 3.0 * u * u * t * p1.y
                + 3.0 * u * t * t * p2.y
                + t * t * t * p3.y;
            pts.push(NodePoint::new(x, y));
        }
        pts
    } else {
        vec![
            NodePoint::new(from_center.x, p0_y),
            NodePoint::new(from_center.x, lane_y),
            NodePoint::new(to_center.x, lane_y),
            NodePoint::new(to_center.x, p3_y),
        ]
    }
}
