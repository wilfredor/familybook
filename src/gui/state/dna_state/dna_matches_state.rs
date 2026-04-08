use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

// ── Matches UI state ──────────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct MatchesUiState {
    /// Search input for the matches table.
    pub(crate) search: Entity<GpuiTextInput>,
    /// Active filter string (lowercased match name prefix/substring).
    pub(crate) filter: String,
    /// Sort column: 0=cM (default), 1=name, 2=segments, 3=relationship, 4=side.
    pub(crate) sort_col: u8,
    /// True = ascending, false = descending.
    pub(crate) sort_asc: bool,
    /// Current page (0-based).
    pub(crate) page: usize,
    /// Selected match name (stable key even across re-sorts).
    pub(crate) selected: Option<String>,
    /// 0 = table view (default), 1 = chromosome painter view.
    pub(crate) view_mode: u8,

    pub(crate) link_candidates: Vec<(familybook::dna::TreeLinkCandidate, String)>,
    pub(crate) link_loading: bool,
    pub(crate) link_status_map: std::collections::HashMap<String, String>,

    pub(crate) work_queue_mode: bool,
    pub(crate) priority_scores: std::collections::HashMap<String, f32>,
    pub(crate) priority_reasons: std::collections::HashMap<String, Vec<String>>,
    pub(crate) analyzed_set: std::collections::HashSet<String>,
    pub(crate) priorities_loading: bool,

    /// When true, only matches with at least one X-chromosome segment are shown.
    pub(crate) x_dna_filter: bool,
}

impl MatchesUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            search: cx.new(|cx| GpuiTextInput::new(cx, "Buscar por nombre…")),
            filter: String::new(),
            sort_col: 0,
            sort_asc: false,
            page: 0,
            selected: None,
            view_mode: 0,
            link_candidates: Vec::new(),
            link_loading: false,
            link_status_map: std::collections::HashMap::new(),
            work_queue_mode: false,
            priority_scores: std::collections::HashMap::new(),
            priority_reasons: std::collections::HashMap::new(),
            analyzed_set: std::collections::HashSet::new(),
            priorities_loading: false,
            x_dna_filter: false,
        }
    }
}
