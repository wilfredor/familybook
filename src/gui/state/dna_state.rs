use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

/// Sub-struct holding DNA-view state.
#[derive(Debug)]
pub(crate) struct DnaViewState {
    pub(crate) person_id: Option<String>,
    pub(crate) person_picker_open: bool,
    pub(crate) person_search: Entity<GpuiTextInput>,
    pub(crate) summary: Option<familybook::db::dna::DnaSummary>,
    pub(crate) ethnicity: Option<familybook::db::dna::DnaEthnicityResponse>,
    pub(crate) matches: Option<familybook::db::dna::DnaMatchesResponse>,
    pub(crate) painter: Option<familybook::db::dna::DnaPainterResponse>,
    pub(crate) haplogroups: Option<familybook::db::dna::DnaHaplogroupsResponse>,
    pub(crate) traits: Option<familybook::db::dna::DnaTraitsResponse>,
    pub(crate) tab: u8,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,

    // ── Markers / SNP Encyclopedia (tab 6) ──────────────────────────────────
    /// Text input entity for the SNP search box.
    pub(crate) markers_search: Entity<GpuiTextInput>,
    /// Active filter string (rsid prefix or chromosome, e.g. "rs123" / "1").
    pub(crate) snp_filter: String,
    /// Current page index (0-based).
    pub(crate) snp_page: usize,
    /// Loaded SNP rows for the current filter + page.
    pub(crate) snp_rows: Vec<familybook::db::dna::DnaSnpRow>,
    /// Total count matching the current filter (for pagination display).
    pub(crate) snp_total: usize,
    /// True while an async SNP query is in flight.
    pub(crate) snp_loading: bool,
    /// Per-chromosome SNP counts used by the ideogram density overlay.
    pub(crate) snp_chr_counts: Vec<familybook::db::dna::DnaChromosomeCount>,

    // ── Chromosome detail (selected chromosome) ──────────────────────────────
    /// Currently selected chromosome for the detail panel (e.g. "7", "X").
    pub(crate) selected_chromosome: Option<String>,
    /// All SNPs on the selected chromosome (for tick-mark rendering).
    pub(crate) chr_snps: Vec<familybook::db::dna::DnaChromosomeSnp>,
    /// True while chr_snps is being loaded asynchronously.
    pub(crate) chr_snps_loading: bool,
    /// Index of the SNP row selected for the inline detail card.
    pub(crate) selected_snp_idx: Option<usize>,

    // ── Kinship analysis (tab 8) ─────────────────────────────────────────────
    /// Selected match index within `dna.matches.matches`.
    pub(crate) kinship_selected: Option<usize>,
    /// Triangulation groups computed from all loaded match segments.
    pub(crate) tri_groups: Vec<familybook::dna::kinship::TriangulationGroup>,
    /// Whether triangulation groups have been computed for the current matches.
    pub(crate) tri_computed: bool,
    /// Toggle right panel: false = match detail, true = triangulation groups.
    pub(crate) kinship_show_tri: bool,

    // ── SNP Genome QC statistics ──────────────────────────────────────────────
    pub(crate) snp_genome_stats: Option<familybook::db::dna::SnpGenomeStats>,
    pub(crate) snp_stats_loading: bool,

    // ── Trait import result notification ─────────────────────────────────────
    pub(crate) trait_import_result: Option<String>,

    // ── Trait Database manager (tab 7) ───────────────────────────────────────
    /// Search box for the trait database.
    pub(crate) trait_db_search: Entity<GpuiTextInput>,
    /// Active filter string.
    pub(crate) trait_db_filter: String,
    /// Current page.
    pub(crate) trait_db_page: usize,
    /// Loaded rows.
    pub(crate) trait_db_rows: Vec<familybook::db::dna::DnaTraitEntry>,
    /// Total matching count.
    pub(crate) trait_db_total: usize,
    /// True while loading.
    pub(crate) trait_db_loading: bool,
    /// Selected row index (for edit).
    pub(crate) trait_db_selected: Option<usize>,
    /// Whether the add/edit form panel is open.
    pub(crate) trait_form_open: bool,
    /// Form inputs
    pub(crate) trait_form_rsid:       Entity<GpuiTextInput>,
    pub(crate) trait_form_category:   String,  // "health" | "physical" | "behavior"
    pub(crate) trait_form_name:       Entity<GpuiTextInput>,
    pub(crate) trait_form_allele:     Entity<GpuiTextInput>,
    pub(crate) trait_form_effect:     Entity<GpuiTextInput>,
    pub(crate) trait_form_confidence: Entity<GpuiTextInput>,
    pub(crate) trait_form_source_url: Entity<GpuiTextInput>,
    /// Inline error message for the form.
    pub(crate) trait_form_error: Option<String>,

    // ── Runs of Homozygosity (ROH) ────────────────────────────────────────────
    /// Detected ROH segments for the current person.
    pub(crate) roh_segments: Vec<familybook::db::dna::RohSegment>,
    /// ROH genome-wide summary.
    pub(crate) roh_summary: Option<familybook::db::dna::RohSummary>,
    /// True while ROH detection is running.
    pub(crate) roh_loading: bool,
    /// True once ROH has been loaded for the current person.
    pub(crate) roh_loaded: bool,

    // ── Cluster Analysis (tab 10) ─────────────────────────────────────────────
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

    // ── Chromosome Browser (tab 9) ────────────────────────────────────────────
    /// Currently selected chromosome in the browser detail panel.
    pub(crate) browser_selected_chr: Option<String>,

    // ── Matches view (tab 2) ─────────────────────────────────────────────────
    /// Search input for the matches table.
    pub(crate) matches_search: Entity<GpuiTextInput>,
    /// Active filter string (lowercased match name prefix/substring).
    pub(crate) matches_filter: String,
    /// Sort column: 0=cM (default), 1=name, 2=segments, 3=relationship, 4=side.
    pub(crate) matches_sort_col: u8,
    /// True = ascending, false = descending.
    pub(crate) matches_sort_asc: bool,
    /// Current page (0-based).
    pub(crate) matches_page: usize,
    /// Selected match name (stable key even across re-sorts).
    pub(crate) matches_selected: Option<String>,

    // ── Relationship Calculator (tab 11) ─────────────────────────────────────
    /// Text input for the shared-cM value.
    pub(crate) calc_cm_input: Entity<GpuiTextInput>,

    // ── SNP annotation download (from Ensembl) ────────────────────────────────
    /// True while annotation download is running.
    pub(crate) snp_annot_loading: bool,
    /// Progress: (rsids processed, total rsids). None = not started.
    pub(crate) snp_annot_progress: Option<(usize, usize)>,
    /// Result message shown after download completes (or on error).
    pub(crate) snp_annot_result: Option<String>,
}

impl DnaViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let person_search =
            cx.new(|cx| GpuiTextInput::new(cx, "Search living person..."));
        let markers_search =
            cx.new(|cx| GpuiTextInput::new(cx, "rsid o cromosoma (ej: rs53576, 7)..."));
        Self {
            person_id: None,
            person_picker_open: false,
            person_search,
            summary: None,
            ethnicity: None,
            matches: None,
            painter: None,
            haplogroups: None,
            traits: None,
            tab: 0,
            loaded: false,
            loading: false,
            markers_search,
            snp_filter: String::new(),
            snp_page: 0,
            snp_rows: Vec::new(),
            snp_total: 0,
            snp_loading: false,
            snp_chr_counts: Vec::new(),
            selected_chromosome: None,
            chr_snps: Vec::new(),
            chr_snps_loading: false,
            selected_snp_idx: None,
            trait_db_search:    cx.new(|cx| GpuiTextInput::new(cx, "rsid, rasgo o efecto...")),
            trait_db_filter:    String::new(),
            trait_db_page:      0,
            trait_db_rows:      Vec::new(),
            trait_db_total:     0,
            trait_db_loading:   false,
            trait_db_selected:  None,
            trait_form_open:    false,
            trait_form_rsid:       cx.new(|cx| GpuiTextInput::new(cx, "rs1234567")),
            trait_form_category:   "health".to_string(),
            trait_form_name:       cx.new(|cx| GpuiTextInput::new(cx, "Nombre del rasgo")),
            trait_form_allele:     cx.new(|cx| GpuiTextInput::new(cx, "A")),
            trait_form_effect:     cx.new(|cx| GpuiTextInput::new(cx, "Descripción del efecto")),
            trait_form_confidence: cx.new(|cx| GpuiTextInput::new(cx, "high / moderate / low")),
            trait_form_source_url: cx.new(|cx| GpuiTextInput::new(cx, "https://...")),
            trait_form_error:     None,
            kinship_selected:     None,
            tri_groups:           Vec::new(),
            tri_computed:         false,
            kinship_show_tri:     false,
            snp_genome_stats:     None,
            snp_stats_loading:    false,
            trait_import_result:  None,
            roh_segments: Vec::new(),
            roh_summary: None,
            roh_loading: false,
            roh_loaded: false,
            clusters:                Vec::new(),
            clusters_computed:       false,
            cluster_min_match_cm:    20.0,
            cluster_min_seg_cm:       7.0,
            cluster_selected:        None,
            cluster_show_singletons: false,
            browser_selected_chr: None,
            matches_search:   cx.new(|cx| GpuiTextInput::new(cx, "Buscar por nombre…")),
            matches_filter:   String::new(),
            matches_sort_col: 0,
            matches_sort_asc: false,
            matches_page:     0,
            matches_selected: None,
            calc_cm_input: cx.new(|cx| GpuiTextInput::new(cx, "ej: 866")),
            snp_annot_loading:  false,
            snp_annot_progress: None,
            snp_annot_result:   None,
        }
    }
}
