use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

// ── Chromosomes UI state ──────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct ChromosomesUiState {
    /// 0 = Chr Browser ideogram (default), 1 = SNP Markers table.
    pub(crate) view_mode: u8,
    pub(crate) browser_chr: Option<String>,
    pub(crate) search: Entity<GpuiTextInput>,
    pub(crate) filter: String,
    pub(crate) page: usize,
    pub(crate) rows: Vec<familybook::db::dna::DnaSnpRow>,
    pub(crate) total: usize,
    pub(crate) loading: bool,
    pub(crate) chr_counts: Vec<familybook::db::dna::DnaChromosomeCount>,
    pub(crate) selected_chr: Option<String>,
    pub(crate) chr_snps: Vec<familybook::db::dna::DnaChromosomeSnp>,
    pub(crate) chr_snps_loading: bool,
    pub(crate) selected_snp_idx: Option<usize>,
    pub(crate) genome_stats: Option<familybook::db::dna::SnpGenomeStats>,
    pub(crate) stats_loading: bool,
    pub(crate) annot_loading: bool,
    pub(crate) annot_progress: Option<(usize, usize)>,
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

// ── SNP Library UI state ──────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct SnpLibUiState {
    pub(crate) search: Entity<GpuiTextInput>,
    pub(crate) filter: String,
    pub(crate) category: String,
    pub(crate) page: usize,
    pub(crate) rows: Vec<familybook::db::snp_library::SnpLibraryEntry>,
    pub(crate) total: usize,
    pub(crate) loading: bool,
    pub(crate) selected: Option<usize>,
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
