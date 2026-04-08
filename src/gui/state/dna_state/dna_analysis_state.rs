use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

// ── Analysis UI state ─────────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct AnalysisUiState {
    pub(crate) sub_tab: u8,
    pub(crate) kinship_selected: Option<usize>,
    pub(crate) tri_groups: Vec<familybook::dna::kinship::TriangulationGroup>,
    pub(crate) tri_computed: bool,
    pub(crate) kinship_show_tri: bool,
    pub(crate) clusters: Vec<familybook::dna::clustering::MatchCluster>,
    pub(crate) clusters_computed: bool,
    pub(crate) cluster_min_match_cm: f64,
    pub(crate) cluster_min_seg_cm: f64,
    pub(crate) cluster_selected: Option<usize>,
    pub(crate) cluster_show_singletons: bool,
    pub(crate) cluster_renaming: Option<usize>,
    pub(crate) cluster_rename_input: Entity<GpuiTextInput>,
    pub(crate) cluster_excluded: std::collections::HashSet<String>,
    pub(crate) roh_segments: Vec<familybook::db::dna::RohSegment>,
    pub(crate) roh_summary: Option<familybook::db::dna::RohSummary>,
    pub(crate) roh_loading: bool,
    pub(crate) roh_loaded: bool,
}

impl AnalysisUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            sub_tab: 0,
            kinship_selected: None,
            tri_groups: Vec::new(),
            tri_computed: false,
            kinship_show_tri: false,
            clusters: Vec::new(),
            clusters_computed: false,
            cluster_min_match_cm: 20.0,
            cluster_min_seg_cm: 7.0,
            cluster_selected: None,
            cluster_show_singletons: false,
            cluster_renaming: None,
            cluster_rename_input: cx.new(|cx| GpuiTextInput::new(cx, "Nombre del clúster…")),
            cluster_excluded: std::collections::HashSet::new(),
            roh_segments: Vec::new(),
            roh_summary: None,
            roh_loading: false,
            roh_loaded: false,
        }
    }
}

// ── Cases UI state ────────────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct CasesUiState {
    pub(crate) cases: Vec<familybook::db::cases::ResearchCase>,
    pub(crate) selected: Option<usize>,
    pub(crate) case_matches: Vec<(String, String)>,
    pub(crate) loading: bool,
    pub(crate) loaded: bool,
    pub(crate) form_open: bool,
    pub(crate) form_title: Entity<GpuiTextInput>,
    pub(crate) form_objective: Entity<GpuiTextInput>,
    pub(crate) form_error: Option<String>,
    pub(crate) history: Vec<familybook::db::case_events::CaseEvent>,
    pub(crate) history_loading: bool,
    pub(crate) note_input: Entity<GpuiTextInput>,
}

impl CasesUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            cases: Vec::new(),
            selected: None,
            case_matches: Vec::new(),
            loading: false,
            loaded: false,
            form_open: false,
            form_title: cx.new(|cx| GpuiTextInput::new(cx, "Título del caso…")),
            form_objective: cx.new(|cx| GpuiTextInput::new(cx, "¿Qué quieres averiguar?")),
            form_error: None,
            history: Vec::new(),
            history_loading: false,
            note_input: cx.new(|cx| GpuiTextInput::new(cx, "Escribe una nota…")),
        }
    }
}

// ── Hypotheses UI state ───────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct HypothesesUiState {
    pub(crate) hypotheses: Vec<familybook::dna::mrca::MrcaHypothesis>,
    pub(crate) loading: bool,
    pub(crate) loaded: bool,
    pub(crate) selected: Option<usize>,
    pub(crate) compare_with: Option<usize>,
    pub(crate) filter: String,
}

impl HypothesesUiState {
    pub(crate) fn new() -> Self {
        Self {
            hypotheses: Vec::new(),
            loading: false,
            loaded: false,
            selected: None,
            compare_with: None,
            filter: "active".to_string(),
        }
    }
}

// ── Conflicts UI state ────────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct ConflictsUiState {
    pub(crate) conflicts: Vec<familybook::dna::conflict_detector::DnaConflict>,
    pub(crate) loading: bool,
    pub(crate) loaded: bool,
    pub(crate) selected: Option<usize>,
    pub(crate) filter: String,
}

impl ConflictsUiState {
    pub(crate) fn new() -> Self {
        Self {
            conflicts: Vec::new(),
            loading: false,
            loaded: false,
            selected: None,
            filter: "active".to_string(),
        }
    }

    pub(crate) fn active_count(&self) -> usize {
        self.conflicts
            .iter()
            .filter(|c| c.status == "active")
            .count()
    }
}

// ── Haplogroup UI state ───────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct HaplogroupUiState {
    pub(crate) y_db_count: u64,
    pub(crate) mt_db_count: u64,
    pub(crate) db_loading: bool,
    pub(crate) db_result: Option<String>,
    pub(crate) computing: bool,
    pub(crate) y_scores: Vec<familybook::dna::HapScore>,
    pub(crate) mt_scores: Vec<familybook::dna::HapScore>,
    pub(crate) compute_result: Option<String>,
}

impl HaplogroupUiState {
    pub(crate) fn new() -> Self {
        Self {
            y_db_count: 0,
            mt_db_count: 0,
            db_loading: false,
            db_result: None,
            computing: false,
            y_scores: Vec::new(),
            mt_scores: Vec::new(),
            compute_result: None,
        }
    }
}
