use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

pub(crate) use dna_analysis_state::{
    AnalysisUiState, CasesUiState, ConflictsUiState, HaplogroupUiState, HypothesesUiState,
};
pub(crate) use dna_chromosomes_state::{ChromosomesUiState, SnpLibUiState};
pub(crate) use dna_matches_state::MatchesUiState;

mod dna_analysis_state;
mod dna_chromosomes_state;
mod dna_matches_state;

// ── Trait DB UI state ─────────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct TraitDbUiState {
    pub(crate) search: Entity<GpuiTextInput>,
    pub(crate) filter: String,
    pub(crate) page: usize,
    pub(crate) rows: Vec<familybook::db::dna::DnaTraitEntry>,
    pub(crate) total: usize,
    pub(crate) loading: bool,
    pub(crate) selected: Option<usize>,
    pub(crate) form_open: bool,
    pub(crate) form_rsid: Entity<GpuiTextInput>,
    pub(crate) form_category: String,
    pub(crate) form_name: Entity<GpuiTextInput>,
    pub(crate) form_allele: Entity<GpuiTextInput>,
    pub(crate) form_effect: Entity<GpuiTextInput>,
    pub(crate) form_confidence: Entity<GpuiTextInput>,
    pub(crate) form_source_url: Entity<GpuiTextInput>,
    pub(crate) form_error: Option<String>,
    pub(crate) import_result: Option<String>,
}

impl TraitDbUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            search: cx.new(|cx| GpuiTextInput::new(cx, "rsid, rasgo o efecto...")),
            filter: String::new(),
            page: 0,
            rows: Vec::new(),
            total: 0,
            loading: false,
            selected: None,
            form_open: false,
            form_rsid: cx.new(|cx| GpuiTextInput::new(cx, "rs1234567")),
            form_category: "health".to_string(),
            form_name: cx.new(|cx| GpuiTextInput::new(cx, "Nombre del rasgo")),
            form_allele: cx.new(|cx| GpuiTextInput::new(cx, "A")),
            form_effect: cx.new(|cx| GpuiTextInput::new(cx, "Descripción del efecto")),
            form_confidence: cx.new(|cx| GpuiTextInput::new(cx, "high / moderate / low")),
            form_source_url: cx.new(|cx| GpuiTextInput::new(cx, "https://...")),
            form_error: None,
            import_result: None,
        }
    }
}

// ── Kit Compare UI state ──────────────────────────────────────────────────────

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct CompareSegmentRow {
    pub(crate) person_id: String,
    pub(crate) chromosome: String,
    pub(crate) start_pos: i64,
    pub(crate) end_pos: i64,
    pub(crate) centimorgans: f64,
    pub(crate) match_name: Option<String>,
    pub(crate) branch_side: Option<String>,
}

#[derive(Debug)]
pub(crate) struct CompareUiState {
    pub(crate) kits: Vec<String>,
    pub(crate) kit_names: Vec<String>,
    pub(crate) picker_open: bool,
    pub(crate) picker_query: Entity<GpuiTextInput>,
    pub(crate) segments: Vec<CompareSegmentRow>,
    pub(crate) loading: bool,
    pub(crate) chr_filter: Option<String>,
}

impl CompareUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            kits: Vec::new(),
            kit_names: Vec::new(),
            picker_open: false,
            picker_query: cx.new(|cx| GpuiTextInput::new(cx, "Buscar persona\u{2026}")),
            segments: Vec::new(),
            loading: false,
            chr_filter: None,
        }
    }
}

// ── Main DNA view state ───────────────────────────────────────────────────────

#[allow(dead_code)]
#[derive(Debug)]
pub(crate) struct DnaViewState {
    pub(crate) person_id: Option<String>,
    pub(crate) person_gender: Option<String>,
    pub(crate) person_picker_open: bool,
    pub(crate) person_search: Entity<GpuiTextInput>,
    pub(crate) import_menu_open: bool,
    pub(crate) tab_overflow_open: bool,
    pub(crate) import_picker_open: bool,
    pub(crate) import_pending_type: u8,
    pub(crate) export_menu_open: bool,
    pub(crate) export_result: Option<String>,
    pub(crate) export_loading: bool,
    pub(crate) summary: Option<familybook::db::dna::DnaSummary>,
    pub(crate) ethnicity: Option<familybook::db::dna::DnaEthnicityResponse>,
    pub(crate) matches: Option<familybook::db::dna::DnaMatchesResponse>,
    pub(crate) painter: Option<familybook::db::dna::DnaPainterResponse>,
    pub(crate) haplogroups: Option<familybook::db::dna::DnaHaplogroupsResponse>,
    pub(crate) traits: Option<familybook::db::dna::DnaTraitsResponse>,
    pub(crate) tab: u8,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
    pub(crate) calc_cm_input: Entity<GpuiTextInput>,

    // ── Sub-structs ───────────────────────────────────────────────────────────
    pub(crate) matches_ui: MatchesUiState,
    pub(crate) chr_ui: ChromosomesUiState,
    pub(crate) trait_ui: TraitDbUiState,
    pub(crate) analysis_ui: AnalysisUiState,
    pub(crate) snp_lib_ui: SnpLibUiState,
    pub(crate) haplo_ui: HaplogroupUiState,
    pub(crate) cases_ui: CasesUiState,
    pub(crate) conflicts_ui: ConflictsUiState,
    pub(crate) hypotheses_ui: HypothesesUiState,
    pub(crate) compare_ui: CompareUiState,
}

impl DnaViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let person_search = cx.new(|cx| GpuiTextInput::new(cx, "Search living person..."));
        Self {
            person_id: None,
            person_gender: None,
            person_picker_open: false,
            person_search,
            import_menu_open: false,
            tab_overflow_open: false,
            import_picker_open: false,
            import_pending_type: 0,
            export_menu_open: false,
            export_result: None,
            export_loading: false,
            summary: None,
            ethnicity: None,
            matches: None,
            painter: None,
            haplogroups: None,
            traits: None,
            tab: 0,
            loaded: false,
            loading: false,
            calc_cm_input: cx.new(|cx| GpuiTextInput::new(cx, "ej: 866")),
            matches_ui: MatchesUiState::new(cx),
            chr_ui: ChromosomesUiState::new(cx),
            trait_ui: TraitDbUiState::new(cx),
            analysis_ui: AnalysisUiState::new(cx),
            snp_lib_ui: SnpLibUiState::new(cx),
            haplo_ui: HaplogroupUiState::new(),
            cases_ui: CasesUiState::new(cx),
            conflicts_ui: ConflictsUiState::new(),
            hypotheses_ui: HypothesesUiState::new(),
            compare_ui: CompareUiState::new(cx),
        }
    }
}
