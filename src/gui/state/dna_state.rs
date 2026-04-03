use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

// ── Sub-struct: Matches UI state ─────────────────────────────────────────────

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

    // ── Tree-link panel (Fase 2 — reserved) ─────────────────────────────────
    /// Tree-link candidates for the currently selected match (candidate + status).
    #[allow(dead_code)]
    pub(crate) link_candidates: Vec<(familybook::dna::TreeLinkCandidate, String)>,
    /// True while async link suggestion is running.
    #[allow(dead_code)]
    pub(crate) link_loading: bool,
    /// Map from match_name → top link status ("accepted" / "pending" / "deferred").
    #[allow(dead_code)]
    pub(crate) link_status_map: std::collections::HashMap<String, String>,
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
        }
    }
}

// ── Sub-struct: Chromosomes UI state ─────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct ChromosomesUiState {
    /// 0 = Chr Browser ideogram (default), 1 = SNP Markers table.
    pub(crate) view_mode: u8,
    /// Currently selected chromosome in the browser detail panel.
    pub(crate) browser_chr: Option<String>,
    /// Text input entity for the SNP search box.
    pub(crate) search: Entity<GpuiTextInput>,
    /// Active filter string (rsid prefix or chromosome, e.g. "rs123" / "1").
    pub(crate) filter: String,
    /// Current page index (0-based).
    pub(crate) page: usize,
    /// Loaded SNP rows for the current filter + page.
    pub(crate) rows: Vec<familybook::db::dna::DnaSnpRow>,
    /// Total count matching the current filter (for pagination display).
    pub(crate) total: usize,
    /// True while an async SNP query is in flight.
    pub(crate) loading: bool,
    /// Per-chromosome SNP counts used by the ideogram density overlay.
    pub(crate) chr_counts: Vec<familybook::db::dna::DnaChromosomeCount>,
    /// Currently selected chromosome for the detail panel (e.g. "7", "X").
    pub(crate) selected_chr: Option<String>,
    /// All SNPs on the selected chromosome (for tick-mark rendering).
    pub(crate) chr_snps: Vec<familybook::db::dna::DnaChromosomeSnp>,
    /// True while chr_snps is being loaded asynchronously.
    pub(crate) chr_snps_loading: bool,
    /// Index of the SNP row selected for the inline detail card.
    pub(crate) selected_snp_idx: Option<usize>,
    /// Genome-wide SNP QC statistics.
    pub(crate) genome_stats: Option<familybook::db::dna::SnpGenomeStats>,
    /// True while SNP genome stats are being loaded.
    pub(crate) stats_loading: bool,
    /// True while annotation download is running.
    pub(crate) annot_loading: bool,
    /// Progress: (rsids processed, total rsids). None = not started.
    pub(crate) annot_progress: Option<(usize, usize)>,
    /// Result message shown after download completes (or on error).
    pub(crate) annot_result: Option<String>,
}

impl ChromosomesUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            view_mode: 0,
            browser_chr: None,
            search: cx.new(|cx| GpuiTextInput::new(cx, "rsid o cromosoma (ej: rs53576, 7)...")),
            filter: String::new(),
            page: 0,
            rows: Vec::new(),
            total: 0,
            loading: false,
            chr_counts: Vec::new(),
            selected_chr: None,
            chr_snps: Vec::new(),
            chr_snps_loading: false,
            selected_snp_idx: None,
            genome_stats: None,
            stats_loading: false,
            annot_loading: false,
            annot_progress: None,
            annot_result: None,
        }
    }
}

// ── Sub-struct: Trait DB UI state ─────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct TraitDbUiState {
    /// Search box for the trait database.
    pub(crate) search: Entity<GpuiTextInput>,
    /// Active filter string.
    pub(crate) filter: String,
    /// Current page.
    pub(crate) page: usize,
    /// Loaded rows.
    pub(crate) rows: Vec<familybook::db::dna::DnaTraitEntry>,
    /// Total matching count.
    pub(crate) total: usize,
    /// True while loading.
    pub(crate) loading: bool,
    /// Selected row index (for edit).
    pub(crate) selected: Option<usize>,
    /// Whether the add/edit form panel is open.
    pub(crate) form_open: bool,
    /// Form inputs.
    pub(crate) form_rsid: Entity<GpuiTextInput>,
    pub(crate) form_category: String, // "health" | "physical" | "behavior"
    pub(crate) form_name: Entity<GpuiTextInput>,
    pub(crate) form_allele: Entity<GpuiTextInput>,
    pub(crate) form_effect: Entity<GpuiTextInput>,
    pub(crate) form_confidence: Entity<GpuiTextInput>,
    pub(crate) form_source_url: Entity<GpuiTextInput>,
    /// Inline error message for the form.
    pub(crate) form_error: Option<String>,
    /// Notification message after CSV import.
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

// ── Sub-struct: Analysis UI state ─────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct AnalysisUiState {
    /// 0 = Parentesco (Kinship), 1 = Clusters, 2 = ROH
    pub(crate) sub_tab: u8,
    /// Selected match index within `dna.matches.matches`.
    pub(crate) kinship_selected: Option<usize>,
    /// Triangulation groups computed from all loaded match segments.
    pub(crate) tri_groups: Vec<familybook::dna::kinship::TriangulationGroup>,
    /// Whether triangulation groups have been computed for the current matches.
    pub(crate) tri_computed: bool,
    /// Toggle right panel: false = match detail, true = triangulation groups.
    pub(crate) kinship_show_tri: bool,
    /// Computed IBD clusters.
    pub(crate) clusters: Vec<familybook::dna::clustering::MatchCluster>,
    /// Whether clusters have been computed for the current matches.
    pub(crate) clusters_computed: bool,
    /// Minimum match cM threshold for clustering.
    pub(crate) cluster_min_match_cm: f64,
    /// Minimum segment cM threshold for overlap detection.
    pub(crate) cluster_min_seg_cm: f64,
    /// Index of the selected cluster (for detail panel).
    pub(crate) cluster_selected: Option<usize>,
    /// Whether to show singletons (clusters of size 1) in the list.
    pub(crate) cluster_show_singletons: bool,
    /// cluster_id being renamed (inline editor open).
    pub(crate) cluster_renaming: Option<usize>,
    /// Text input for the inline cluster rename editor.
    pub(crate) cluster_rename_input: Entity<GpuiTextInput>,
    /// Match names excluded by the user (outliers hidden from the cluster).
    pub(crate) cluster_excluded: std::collections::HashSet<String>,
    /// Detected ROH segments for the current person.
    pub(crate) roh_segments: Vec<familybook::db::dna::RohSegment>,
    /// ROH genome-wide summary.
    pub(crate) roh_summary: Option<familybook::db::dna::RohSummary>,
    /// True while ROH detection is running.
    pub(crate) roh_loading: bool,
    /// True once ROH has been loaded for the current person.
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

// ── Sub-struct: SNP Library UI state ─────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct SnpLibUiState {
    /// Search input for the SNP library.
    pub(crate) search: Entity<GpuiTextInput>,
    /// Active text filter (rsid, gene, trait name, effect).
    pub(crate) filter: String,
    /// Active category filter ("" = all, "health", "physical", "behavior").
    pub(crate) category: String,
    /// Current page (0-based).
    pub(crate) page: usize,
    /// Loaded rows for the current filter + page.
    pub(crate) rows: Vec<familybook::db::snp_library::SnpLibraryEntry>,
    /// Total count matching current filter.
    pub(crate) total: usize,
    /// True while async query is in flight.
    pub(crate) loading: bool,
    /// Index of the selected row (for detail panel).
    pub(crate) selected: Option<usize>,
    /// True while a SNPedia per-rsid fetch is in flight.
    pub(crate) snpedia_loading: bool,
}

impl SnpLibUiState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        Self {
            search: cx.new(|cx| GpuiTextInput::new(cx, "rsid, gen, rasgo, efecto...")),
            filter: String::new(),
            category: String::new(),
            page: 0,
            rows: Vec::new(),
            total: 0,
            loading: false,
            selected: None,
            snpedia_loading: false,
        }
    }
}

// ── Sub-struct: Haplogroup compute UI ─────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct HaplogroupUiState {
    /// Number of Y-DNA mutations loaded in the haplogroup_db table.
    pub(crate) y_db_count: u64,
    /// Number of mtDNA mutations loaded in the haplogroup_db table.
    pub(crate) mt_db_count: u64,
    /// True while the DB JSON is being imported.
    pub(crate) db_loading: bool,
    /// Result / error message from the last DB import.
    pub(crate) db_result: Option<String>,
    /// True while haplogroup computation is running.
    pub(crate) computing: bool,
    /// Top-N Y-DNA computed scores for the current person.
    pub(crate) y_scores: Vec<familybook::dna::HapScore>,
    /// Top-N mtDNA computed scores for the current person.
    pub(crate) mt_scores: Vec<familybook::dna::HapScore>,
    /// Error/success message from the last computation.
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

// ── Main state struct ─────────────────────────────────────────────────────────

/// Sub-struct holding DNA-view state.
#[derive(Debug)]
pub(crate) struct DnaViewState {
    // ── Core (unchanged) ─────────────────────────────────────────────────────
    pub(crate) person_id: Option<String>,
    pub(crate) person_gender: Option<String>,
    pub(crate) person_picker_open: bool,
    pub(crate) person_search: Entity<GpuiTextInput>,
    /// Whether the import dropdown menu is currently open.
    pub(crate) import_menu_open: bool,
    /// Whether the secondary-tabs overflow dropdown is open.
    pub(crate) tab_overflow_open: bool,
    /// Whether the inline person picker for import is open.
    pub(crate) import_picker_open: bool,
    /// Pending import type: 0 = raw SNPs, 1 = segments.
    pub(crate) import_pending_type: u8,
    /// Whether the export dropdown menu is currently open.
    pub(crate) export_menu_open: bool,
    /// Result message from the last CSV export operation.
    pub(crate) export_result: Option<String>,
    /// True while export is in progress.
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

    // ── Relationship Calculator (tab 11) ─────────────────────────────────────
    /// Text input for the shared-cM value.
    pub(crate) calc_cm_input: Entity<GpuiTextInput>,

    // ── Sub-structs ───────────────────────────────────────────────────────────
    pub(crate) matches_ui: MatchesUiState,
    pub(crate) chr_ui: ChromosomesUiState,
    pub(crate) trait_ui: TraitDbUiState,
    pub(crate) analysis_ui: AnalysisUiState,
    pub(crate) snp_lib_ui: SnpLibUiState,
    pub(crate) haplo_ui: HaplogroupUiState,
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
        }
    }
}
