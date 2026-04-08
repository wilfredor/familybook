use std::path::PathBuf;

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
    pub(crate) has_spouse: bool,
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
    /// Family bracket groups: (root_idx, spouse_idx, child_indices).
    /// Used to draw U-bracket connectors between parents and their children.
    pub(crate) family_brackets: Vec<(usize, usize, Vec<usize>)>,
    /// Sibling groups without visible parents: each inner Vec holds node indices
    /// of siblings (including the expanded anchor) that share a common parent not
    /// currently shown in the tree.  Rendered as a horizontal bus with vertical
    /// stubs to each sibling card and a short upward stem indicating parentage.
    pub(crate) sibling_groups: Vec<Vec<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GenderTone {
    Male,
    Female,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum TreeLayoutMode {
    #[default]
    Standard,
    Landscape,
    Fan,
    Symbols,
    Descendants,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FanChartStyle {
    #[default]
    Traditional,
    FamilySearch,
}

pub(crate) fn pick_save_path(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(default_name)
        .save_file()
}

pub(crate) fn format_zoom_percent(zoom: f32) -> String {
    format!("{}%", (zoom * 100.0).round() as i32)
}

/// Name particles that should be skipped when building initials (common in
/// Spanish, Portuguese, Dutch, German and other European naming conventions).
const NAME_PARTICLES: &[&str] = &[
    "de", "del", "de la", "de las", "de los", "de le", "da", "das", "do", "dos", "van", "van de",
    "van den", "van der", "von", "vom", "la", "las", "los", "el", "le", "les", "y", "e", "i", "af",
    "av", "of",
];

pub(crate) fn initials_from_name(name: &str) -> String {
    let mut initials = String::new();
    let parts: Vec<&str> = name
        .split_whitespace()
        .filter(|p| !p.trim().is_empty())
        .filter(|p| {
            let lower = p.to_lowercase();
            !NAME_PARTICLES.contains(&lower.as_str())
        })
        .collect();
    for part in parts.iter().take(2) {
        if let Some(ch) = part.chars().next() {
            initials.push(ch.to_uppercase().next().unwrap_or(ch));
        }
    }
    if initials.is_empty() {
        // All words were particles — fall back to first two raw words.
        for part in name.split_whitespace().filter(|p| !p.is_empty()).take(2) {
            if let Some(ch) = part.chars().next() {
                initials.push(ch.to_uppercase().next().unwrap_or(ch));
            }
        }
    }
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

/// Cached result of a tree layout computation. Invalidated when `tree_version` changes.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct TreeLayoutCache {
    /// The `tree_version` value this cache was built from.
    pub(crate) version: u64,
    /// Pre-computed graph layout (node positions + edges).
    pub(crate) layout: GraphLayout,
}
