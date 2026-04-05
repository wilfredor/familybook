use std::sync::Arc;

use familybook::db::tree::{FamilyTree, PedigreeTree};
use gpui::MouseButton;
use gpui::Pixels;

use crate::gui::views::tree::{FanChartStyle, GraphLayout, TreeLayoutMode};

#[derive(Debug)]
pub(crate) struct TreeState {
    // Zoom / pan
    pub(crate) zoom: f32,
    pub(crate) pan_x: f32,
    pub(crate) pan_y: f32,
    pub(crate) tree_w: f32,
    pub(crate) tree_h: f32,

    // Edge style
    pub(crate) curved_edges: bool,
    pub(crate) layout_mode: TreeLayoutMode,
    pub(crate) fan_chart_style: FanChartStyle,

    // Pan / drag
    pub(crate) dragging: bool,
    pub(crate) drag_moved: bool,
    pub(crate) drag_button: Option<MouseButton>,
    pub(crate) drag_start_cursor: Option<gpui::Point<Pixels>>,
    pub(crate) drag_start_pan_x: f32,
    pub(crate) drag_start_pan_y: f32,

    // Pan animation
    pub(crate) pan_target_x: f32,
    pub(crate) pan_target_y: f32,
    pub(crate) pan_animating: bool,

    // Pedigree
    pub(crate) pedigree_depth: usize,

    // Sibling expansion
    pub(crate) expanded_siblings: std::collections::HashSet<String>,
    pub(crate) siblings_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,

    // Ancestor expansion
    pub(crate) expanded_ancestors: std::collections::HashSet<String>,
    pub(crate) ancestors_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    pub(crate) collapsed_ancestors_nodes: std::collections::HashSet<String>,

    // Children expansion
    pub(crate) expanded_children_nodes: std::collections::HashSet<String>,
    pub(crate) children_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    pub(crate) collapsed_children_nodes: std::collections::HashSet<String>,

    // Spouse
    pub(crate) active_spouse_id: Option<String>,
    pub(crate) spouse_menu_open: bool,

    // Extra-spouse expansion (non-root nodes show their spouse on ⚭ click)
    pub(crate) expanded_spouses: std::collections::HashSet<String>,
    pub(crate) spouses_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    /// Person whose non-root spouse picker is currently open.
    pub(crate) node_spouse_menu_open: Option<String>,
    /// All available spouses per non-root person, loaded when picker opens.
    pub(crate) node_spouses_available:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    /// Shared children per non-root couple, keyed by (person_id, spouse_id).
    /// Outer key = non-root person_id; inner key = spouse_id.
    pub(crate) couple_children_cache: std::collections::HashMap<
        String,
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    >,

    // Auto-enrich tracking
    pub(crate) last_auto_enriched_root: Option<String>,

    // Layout mode combobox
    pub(crate) layout_combo_open: bool,

    // Node inline add menu
    pub(crate) node_add_menu_open: Option<String>,

    // Hover tracking (which card the cursor is over)
    pub(crate) hovered_node_idx: Option<usize>,

    // Path highlight (from Connections view)
    pub(crate) highlighted_path_ids: std::collections::HashSet<String>,

    // Loading / data
    pub(crate) tree_loading: bool,
    pub(crate) family_tree: Option<Arc<FamilyTree>>,
    pub(crate) pedigree: Option<Arc<PedigreeTree>>,
    pub(crate) descendants: Option<Arc<familybook::db::tree::DescendantsTree>>,
    pub(crate) layout: Option<GraphLayout>,
    // Animated layout transition state
    pub(crate) layout_prev: Option<GraphLayout>,
    pub(crate) layout_target: Option<GraphLayout>,
    pub(crate) layout_anim_t: f32,
    pub(crate) layout_animating: bool,
}

impl TreeState {
    pub(crate) fn new() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            tree_w: 0.0,
            tree_h: 0.0,
            curved_edges: false,
            layout_mode: TreeLayoutMode::Standard,
            fan_chart_style: FanChartStyle::Traditional,
            dragging: false,
            drag_moved: false,
            drag_button: None,
            drag_start_cursor: None,
            drag_start_pan_x: 0.0,
            drag_start_pan_y: 0.0,
            pan_target_x: 0.0,
            pan_target_y: 0.0,
            pan_animating: false,
            pedigree_depth: 4,
            expanded_siblings: std::collections::HashSet::new(),
            siblings_cache: std::collections::HashMap::new(),
            expanded_ancestors: std::collections::HashSet::new(),
            ancestors_cache: std::collections::HashMap::new(),
            collapsed_ancestors_nodes: std::collections::HashSet::new(),
            expanded_children_nodes: std::collections::HashSet::new(),
            children_cache: std::collections::HashMap::new(),
            collapsed_children_nodes: std::collections::HashSet::new(),
            active_spouse_id: None,
            spouse_menu_open: false,
            expanded_spouses: std::collections::HashSet::new(),
            spouses_cache: std::collections::HashMap::new(),
            node_spouse_menu_open: None,
            node_spouses_available: std::collections::HashMap::new(),
            couple_children_cache: std::collections::HashMap::new(),
            last_auto_enriched_root: None,
            layout_combo_open: false,
            node_add_menu_open: None,
            hovered_node_idx: None,
            highlighted_path_ids: std::collections::HashSet::new(),
            tree_loading: false,
            family_tree: None,
            pedigree: None,
            descendants: None,
            layout: None,
            layout_prev: None,
            layout_target: None,
            layout_anim_t: 0.0,
            layout_animating: false,
        }
    }
}
