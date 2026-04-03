/// Markers / SNP Encyclopedia tab (tab index 6).
///
/// Layout:
///   Left 65%  — Paginated, filterable SNP table.
///               When a chromosome is selected the table auto-filters to it.
///   Right 35% — Chromosome ideogram panel.
///               Overview: 23 clickable chromosome cards with Giemsa-band pattern
///                         and SNP density overlay.
///               Detail:   zoomed single-chromosome view with SNP tick marks,
///                         stats (heterozygosity, coverage), and inline SNP card.
use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

// ── hg38 centromere reference data ──────────────────────────────────────────
// (cen_start_mbp, cen_end_mbp, chr_total_mbp)  – UCSC GRCh38/hg38 cytoBand.txt
const CEN: [(f32, f32, f32); 23] = [
    (120.7, 128.2, 248.9), // 1
    (91.8, 96.0, 242.2),   // 2
    (87.9, 93.9, 198.3),   // 3
    (48.1, 51.1, 190.2),   // 4
    (46.5, 49.5, 181.5),   // 5
    (58.5, 61.0, 170.8),   // 6
    (58.0, 61.5, 159.3),   // 7
    (43.1, 46.8, 145.1),   // 8
    (43.0, 50.3, 138.4),   // 9
    (38.0, 41.6, 133.8),   // 10
    (51.0, 56.0, 135.1),   // 11
    (34.0, 37.8, 133.3),   // 12
    (16.0, 17.9, 114.4),   // 13  acrocentric
    (16.0, 18.0, 107.0),   // 14  acrocentric
    (17.0, 20.0, 102.0),   // 15  acrocentric
    (35.3, 46.7, 90.3),    // 16  large pericentromeric heterochromatin
    (22.2, 26.2, 83.3),    // 17
    (15.4, 21.0, 80.4),    // 18
    (24.5, 27.7, 58.6),    // 19
    (26.4, 30.0, 64.4),    // 20
    (10.9, 13.0, 46.7),    // 21  acrocentric
    (13.7, 16.0, 50.8),    // 22  acrocentric
    (60.6, 65.4, 154.3),   // X
];

const ACROCENTRIC: [bool; 23] = [
    false, false, false, false, false, false, false, false, false, false, false, false, true, true,
    true, false, false, false, false, false, true, true, false,
];

const CHROMS: [&str; 23] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "X",
];

// ── Major dark-band (gpos75/100) regions — hg38 approximate, Mbp ────────────
// (chr_idx, start_mbp, end_mbp)
// Included to give each chromosome a recognisable karyotypic "fingerprint".
const DARK_BANDS: &[(u8, f32, f32)] = &[
    (0, 121.5, 125.1),
    (0, 142.6, 147.0),
    (0, 155.2, 161.3),
    (0, 199.0, 204.5),
    (0, 232.4, 238.2),
    (1, 88.8, 92.8),
    (1, 131.3, 135.0),
    (1, 153.9, 157.0),
    (1, 175.2, 180.0),
    (1, 206.9, 213.0),
    (2, 89.5, 93.5),
    (2, 128.2, 131.9),
    (2, 155.3, 159.5),
    (3, 46.9, 50.0),
    (3, 55.2, 60.0),
    (3, 80.9, 86.9),
    (3, 105.4, 109.0),
    (3, 144.1, 148.5),
    (4, 47.3, 50.0),
    (4, 70.0, 74.4),
    (4, 101.6, 106.3),
    (4, 150.4, 155.6),
    (5, 58.0, 60.5),
    (5, 97.6, 103.4),
    (5, 125.6, 130.0),
    (5, 148.5, 153.2),
    (6, 57.6, 61.2),
    (6, 69.0, 73.5),
    (6, 100.1, 104.8),
    (7, 43.1, 46.5),
    (7, 78.1, 84.8),
    (7, 104.3, 109.0),
    (8, 43.0, 67.0),
    (8, 93.3, 100.0), // 9q11-12 large heterochromatin
    (9, 38.0, 42.3),
    (9, 68.2, 73.5),
    (9, 96.4, 100.6),
    (10, 51.0, 55.8),
    (10, 69.3, 73.8),
    (10, 87.9, 91.6),
    (11, 34.0, 37.5),
    (11, 62.0, 67.2),
    (11, 94.3, 99.7),
    (12, 16.0, 18.0),
    (12, 37.3, 44.2),
    (12, 95.6, 102.1),
    (13, 16.0, 18.0),
    (13, 37.1, 42.5),
    (13, 81.8, 86.5),
    (14, 17.0, 20.0),
    (14, 29.9, 35.4),
    (14, 71.8, 76.4),
    (15, 45.0, 55.0),
    (15, 68.3, 73.1),
    (16, 22.0, 26.4),
    (16, 43.8, 47.3),
    (16, 58.9, 63.0),
    (17, 15.4, 21.2),
    (17, 35.8, 40.0),
    (17, 60.5, 65.1),
    (18, 24.5, 27.5),
    (18, 39.7, 44.5),
    (19, 26.4, 29.8),
    (19, 41.2, 45.8),
    (20, 10.9, 13.0),
    (20, 24.2, 28.4),
    (20, 37.1, 41.5),
    (21, 13.7, 16.0),
    (21, 24.8, 29.7),
    (22, 60.6, 65.4),
    (22, 84.5, 88.8),
    (22, 103.9, 110.5),
];

// ── Colour helpers ────────────────────────────────────────────────────────────

fn genotype_color(genotype: &str) -> u32 {
    match genotype {
        g if g.contains('-') => 0x6B7280,
        "AA" | "CC" | "GG" | "TT" => 0x10B981,
        _ => 0x3B82F6,
    }
}

fn category_badge_color(cat: &str) -> u32 {
    match cat {
        "health" => 0xEF4444,
        "physical" => 0x8B5CF6,
        "behavior" => 0xF59E0B,
        _ => 0x6B7280,
    }
}

/// Map Ensembl consequence term to a background colour for the badge.
fn consequence_color(cons: &str) -> u32 {
    if cons.contains("stop")
        || cons.contains("frameshift")
        || cons.contains("splice_acceptor")
        || cons.contains("splice_donor")
    {
        0xEF4444 // red — high impact
    } else if cons.contains("missense") || cons.contains("inframe") || cons.contains("start_lost") {
        0xF59E0B // amber — moderate
    } else if cons.contains("synonymous") || cons.contains("splice_region") {
        0x22C55E // green — low
    } else if cons.contains("upstream")
        || cons.contains("downstream")
        || cons.contains("intron")
        || cons.contains("UTR")
    {
        0x6B7280 // grey — modifier
    } else {
        0x6B7280
    }
}

fn chrom_index(chr: &str) -> Option<usize> {
    CHROMS.iter().position(|&c| c == chr)
}

const PAGE_SIZE: usize = 100;

// ── Main render ──────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_markers(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        let _q = self.dna.chr_ui.search.read(cx).content().trim().to_string();
        let snp_total = self.dna.chr_ui.total;
        let snp_page = self.dna.chr_ui.page;
        let snp_loading = self.dna.chr_ui.loading;
        let has_rows = !self.dna.chr_ui.rows.is_empty();
        let selected_chr = self.dna.chr_ui.selected_chr.clone();
        let roh_loaded = self.dna.analysis_ui.roh_loaded;
        let roh_loading = self.dna.analysis_ui.roh_loading;
        let roh_count = self.dna.analysis_ui.roh_segments.len();
        let stats_opt = self.dna.chr_ui.genome_stats.clone();
        let stats_loading = self.dna.chr_ui.stats_loading;
        let annot_loading = self.dna.chr_ui.annot_loading;
        let annot_progress = self.dna.chr_ui.annot_progress;
        let annot_result = self.dna.chr_ui.annot_result.clone();

        let total_pages = if snp_total == 0 {
            1
        } else {
            snp_total.div_ceil(PAGE_SIZE)
        };
        let page_label = t
            .markers_page_label
            .replacen("{}", &(snp_page + 1).to_string(), 1)
            .replacen("{}", &total_pages.to_string(), 1);
        let count_label = if snp_loading {
            t.loading.to_string()
        } else if let Some(ref c) = selected_chr {
            t.markers_snps_chr
                .replacen("{}", &self.dna.chr_ui.chr_snps.len().to_string(), 1)
                .replacen("{}", c, 1)
        } else {
            t.markers_count.replacen("{}", &snp_total.to_string(), 1)
        };

        // Colour tokens (Copy)
        let c_border = theme.tokens.colors.border.default;
        let c_bg_panel = theme.tokens.colors.bg.panel;
        let c_bg_hover = theme.tokens.colors.bg.hover;
        let c_accent = theme.tokens.colors.accent.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_disabled = theme.tokens.colors.text.disabled;
        let bg_app = theme.tokens.colors.bg.app;

        let search_input = self.dna.chr_ui.search.clone();

        // ── Toolbar ───────────────────────────────────────────────────────────
        let mut toolbar = div()
            .px_3()
            .py_2()
            .bg(c_bg_panel)
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w(px(180.0)).child(search_input))
            .child(
                div()
                    .id("snp_search_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(t.dna_markers_search)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.dna.chr_ui.loading {
                            return;
                        }
                        let q = this.dna.chr_ui.search.read(cx).content().trim().to_string();
                        this.handle_message(AppMessage::LoadSnpMarkers { filter: q, page: 0 }, cx);
                    })),
            )
            .child(div().text_xs().text_color(c_muted).child(count_label))
            .child(
                div()
                    .id("roh_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if roh_loading {
                        c_disabled
                    } else if roh_loaded {
                        c_accent
                    } else {
                        c_muted
                    })
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(if roh_loading {
                        "ROH\u{2026}".to_string()
                    } else if roh_loaded {
                        t.markers_roh_progress
                            .replacen("{}", &roh_count.to_string(), 1)
                    } else {
                        t.dna_markers_calc_roh.to_string()
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.dna.analysis_ui.roh_loading {
                            this.handle_message(AppMessage::LoadRoh, cx);
                        }
                    })),
            )
            .child(
                div()
                    .id("snp_stats_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if stats_loading {
                        c_disabled
                    } else if stats_opt.is_some() {
                        c_accent
                    } else {
                        c_muted
                    })
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(if stats_loading {
                        "QC…".to_string()
                    } else {
                        t.dna_markers_qc_stats.to_string()
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.dna.chr_ui.stats_loading {
                            this.handle_message(AppMessage::LoadSnpGenomeStats, cx);
                        }
                    })),
            )
            .child({
                // Download annotations button — label changes with progress.
                let label = if annot_loading {
                    if let Some((done, total)) = annot_progress {
                        if total > 0 {
                            t.markers_ensembl_progress
                                .replacen("{}", &done.to_string(), 1)
                                .replacen("{}", &total.to_string(), 1)
                        } else {
                            "Ensembl\u{2026}".to_string()
                        }
                    } else {
                        "Ensembl\u{2026}".to_string()
                    }
                } else {
                    t.dna_markers_annotate.to_string()
                };
                div()
                    .id("snp_download_annot_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if annot_loading { c_disabled } else { c_accent })
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.dna.chr_ui.annot_loading {
                            this.handle_message(AppMessage::DownloadSnpAnnotations, cx);
                        }
                    }))
            });

        if selected_chr.is_some() {
            toolbar = toolbar.child(
                div()
                    .id("chr_back_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(t.dna_markers_back_all)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SelectChromosome(None), cx);
                    })),
            );
        } else {
            toolbar = toolbar.when(snp_total > PAGE_SIZE, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .items_center()
                        .child(
                            div()
                                .id("snp_prev_btn")
                                .px_2()
                                .py_1()
                                .border_1()
                                .border_color(c_border)
                                .bg(c_bg_panel)
                                .text_xs()
                                .cursor_pointer()
                                .text_color(if snp_page == 0 || snp_loading {
                                    c_disabled
                                } else {
                                    c_accent
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.dna.chr_ui.page == 0 || this.dna.chr_ui.loading {
                                        return;
                                    }
                                    this.handle_message(
                                        AppMessage::SetSnpPage(this.dna.chr_ui.page - 1),
                                        cx,
                                    );
                                }))
                                .child("←"),
                        )
                        .child(div().text_xs().text_color(c_muted).child(page_label))
                        .child(
                            div()
                                .id("snp_next_btn")
                                .px_2()
                                .py_1()
                                .border_1()
                                .border_color(c_border)
                                .bg(c_bg_panel)
                                .text_xs()
                                .cursor_pointer()
                                .text_color(if snp_page + 1 >= total_pages || snp_loading {
                                    c_disabled
                                } else {
                                    c_accent
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.dna.chr_ui.page + 1 >= total_pages
                                        || this.dna.chr_ui.loading
                                    {
                                        return;
                                    }
                                    this.handle_message(
                                        AppMessage::SetSnpPage(this.dna.chr_ui.page + 1),
                                        cx,
                                    );
                                }))
                                .child("→"),
                        ),
                )
            });
        }

        // ── Empty state ───────────────────────────────────────────────────────
        if !has_rows && !snp_loading {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(toolbar)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_disabled)
                                .child(t.dna_markers_load_hint),
                        ),
                )
                .into_any_element();
        }

        // ── QC stats strip (shown when stats have been loaded) ────────────────
        let stats_strip: Option<gpui::AnyElement> = stats_opt.as_ref().map(|s| {
            div()
                .px_3()
                .py_1()
                .bg(c_bg_panel)
                .border_b_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(c_muted)
                        .child(t.markers_qc_label),
                )
                .child(qc_chip(
                    &format!("{}", s.total_snps),
                    t.markers_qc_total,
                    theme,
                ))
                .child(qc_chip(
                    &format!("{:.2}%", s.typing_rate * 100.0),
                    t.markers_qc_called,
                    theme,
                ))
                .child(qc_chip(
                    &format!("{:.2}%", s.het_rate * 100.0),
                    t.markers_qc_het,
                    theme,
                ))
                .child(qc_chip(
                    &format!("{}", s.missing_snps),
                    t.markers_qc_nocall,
                    theme,
                ))
                .child(qc_chip(
                    &format!("{}", s.chromosomes_with_data),
                    t.markers_qc_chrs,
                    theme,
                ))
                .child(qc_chip(
                    &format!("{}", s.annotated_snps),
                    t.markers_qc_with_trait,
                    theme,
                ))
                .into_any_element()
        });

        // ── Body ──────────────────────────────────────────────────────────────
        let snp_panel = self.render_snp_table(selected_chr.as_deref(), cx);
        let right_panel = if selected_chr.is_some() {
            self.render_chromosome_detail(cx)
        } else {
            self.render_ideogram_overview(cx)
        };

        // ── Annotation download progress / result strip ───────────────────────
        let annot_strip: Option<gpui::AnyElement> = if annot_loading {
            let pct = annot_progress
                .filter(|(_, tot)| *tot > 0)
                .map(|(done, tot)| done as f32 / tot as f32)
                .unwrap_or(0.0);
            Some(
                div()
                    .px_3()
                    .py_1()
                    .bg(c_bg_panel)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div().text_xs().text_color(c_muted).child(
                            annot_progress
                                .map(|(done, tot)| {
                                    t.markers_ensembl_downloading
                                        .replacen("{}", &done.to_string(), 1)
                                        .replacen("{}", &tot.to_string(), 1)
                                })
                                .unwrap_or_else(|| "Ensembl\u{2026}".to_string()),
                        ),
                    )
                    .child(
                        // Simple progress bar
                        div()
                            .w_full()
                            .h(px(4.0))
                            .bg(c_bg_hover)
                            .rounded(px(2.0))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(pct))
                                    .bg(c_accent)
                                    .rounded(px(2.0)),
                            ),
                    )
                    .into_any_element(),
            )
        } else {
            annot_result.as_deref().map(|msg| {
                let is_err = msg.starts_with("Error");
                let color = if is_err {
                    theme.tokens.colors.status.warning
                } else {
                    theme.tokens.colors.status.success
                };
                div()
                    .px_3()
                    .py_1()
                    .bg(c_bg_panel)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(color).child(msg.to_string()))
                    .child(
                        div()
                            .id("dismiss_annot_result")
                            .ml_auto()
                            .px_1()
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_muted)
                            .hover(move |h| h.text_color(c_accent))
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(AppMessage::DismissSnpAnnotResult, cx);
                            })),
                    )
                    .into_any_element()
            })
        };

        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(toolbar);
        if let Some(strip) = stats_strip {
            root = root.child(strip);
        }
        if let Some(strip) = annot_strip {
            root = root.child(strip);
        }
        root.child(
            div()
                .flex_grow()
                .overflow_hidden()
                .flex()
                .flex_row()
                .gap_0()
                .child(
                    div()
                        .w(gpui::relative(0.65))
                        .h_full()
                        .border_r_1()
                        .border_color(c_border)
                        .child(snp_panel),
                )
                .child(div().flex_1().h_full().child(right_panel)),
        )
        .into_any_element()
    }

    // ── SNP table (paginated) ─────────────────────────────────────────────────

    fn render_snp_table(
        &self,
        chr_filter: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        if self.dna.chr_ui.loading {
            return div()
                .size_full()
                .id("snp_loading")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_markers_loading),
                )
                .into_any_element();
        }

        // When a chromosome is selected, delegate to the chromosome SNP list.
        if let Some(chr) = chr_filter {
            return self.render_chr_snp_list(chr, cx);
        }

        if self.dna.chr_ui.rows.is_empty() {
            return div()
                .size_full()
                .id("snp_empty")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_markers_no_results),
                )
                .into_any_element();
        }

        let mut col = div()
            .size_full()
            .id("snp_table_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
            .flex()
            .flex_col();

        // Header
        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(110.0)).child(t.col_rsid))
                .child(div().w(px(30.0)).child(t.col_chr))
                .child(div().w(px(80.0)).child(t.col_position))
                .child(div().w(px(50.0)).child(t.col_genotype))
                .child(div().w(px(70.0)).child(t.col_gene))
                .child(div().w(px(50.0)).child(t.col_maf))
                .child(div().flex_1().child(t.col_consequence_trait)),
        );

        for (i, snp) in self.dna.chr_ui.rows.iter().enumerate() {
            let selected = self.dna.chr_ui.selected_snp_idx == Some(i);
            let row_bg = if selected {
                theme.tokens.colors.bg.hover
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let gt_color = genotype_color(&snp.genotype);
            let pos_label = format!("{:.3} Mbp", snp.position as f64 / 1_000_000.0);

            // Gene cell (from annotation)
            let gene_cell: gpui::AnyElement = match snp.gene.as_deref() {
                Some(g) => div()
                    .w(px(70.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.accent.default)
                    .child(g.to_string())
                    .into_any_element(),
                None => div()
                    .w(px(70.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("—")
                    .into_any_element(),
            };

            // MAF cell
            let maf_cell: gpui::AnyElement = match snp.maf {
                Some(m) => div()
                    .w(px(50.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(format!("{:.4}", m))
                    .into_any_element(),
                None => div()
                    .w(px(50.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("—")
                    .into_any_element(),
            };

            // Consequence / Trait cell — prefer trait annotation, fall back to Ensembl consequence
            let info_cell: gpui::AnyElement =
                if let (Some(tn), Some(eff)) = (&snp.trait_name, &snp.effect) {
                    let cat_color = snp
                        .category
                        .as_deref()
                        .map(category_badge_color)
                        .unwrap_or(0x6B7280);
                    let badge_letter = snp
                        .category
                        .clone()
                        .unwrap_or_default()
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default();
                    div()
                        .flex_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(rgb(cat_color))
                                .text_color(rgb(0xFFFFFF))
                                .text_xs()
                                .child(badge_letter),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.primary)
                                .child(format!("{tn} — {eff}")),
                        )
                        .into_any_element()
                } else if let Some(cons) = snp.consequence.as_deref() {
                    let cons_color = consequence_color(cons);
                    div()
                        .flex_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(rgb(cons_color))
                                .text_color(rgb(0xFFFFFF))
                                .text_xs()
                                .child(cons.replace('_', " ")),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child("—")
                        .into_any_element()
                };

            let hover_bg = theme.tokens.colors.bg.hover;
            col = col.child(
                div()
                    .id(SharedString::from(format!("snp_row_{i}")))
                    .px_2()
                    .py_0p5()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |h| h.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new_idx = if this.dna.chr_ui.selected_snp_idx == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        this.handle_message(AppMessage::SelectSnpRow(new_idx), cx);
                    }))
                    .child(
                        div()
                            .w(px(110.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(snp.rsid.clone()),
                    )
                    .child(
                        div()
                            .w(px(30.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(snp.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pos_label),
                    )
                    .child(
                        div().w(px(50.0)).flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(rgb(gt_color))
                                .text_xs()
                                .text_color(rgb(0xFFFFFF))
                                .child(snp.genotype.clone()),
                        ),
                    )
                    .child(gene_cell)
                    .child(maf_cell)
                    .child(info_cell),
            );
        }

        col.into_any_element()
    }

    // ── Chr SNP list (when chromosome is selected) ────────────────────────────

    fn render_chr_snp_list(&self, chr: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;

        let t = i18n::t(self.lang);
        if self.dna.chr_ui.chr_snps_loading {
            return div()
                .size_full()
                .id("chr_loading")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.markers_chr_loading.replacen("{}", chr, 1)),
                )
                .into_any_element();
        }

        if self.dna.chr_ui.chr_snps.is_empty() {
            return div()
                .size_full()
                .id("chr_empty")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.markers_chr_no_snps.replacen("{}", chr, 1)),
                )
                .into_any_element();
        }

        let mut col = div()
            .size_full()
            .id("chr_snp_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
            .flex()
            .flex_col();

        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(110.0)).child(t.col_rsid_short))
                .child(div().w(px(85.0)).child(t.col_pos_bp))
                .child(div().w(px(55.0)).child(t.col_genotype))
                .child(div().flex_1().child(t.col_trait)),
        );

        for (i, snp) in self.dna.chr_ui.chr_snps.iter().enumerate() {
            let selected = self.dna.chr_ui.selected_snp_idx == Some(i);
            let row_bg = if selected {
                theme.tokens.colors.bg.hover
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let gt_color = genotype_color(&snp.genotype);
            let pos_label = format!("{:.3} Mbp", snp.position as f64 / 1_000_000.0);
            let trait_text = snp.trait_name.clone().unwrap_or_else(|| "—".to_string());
            let hover_bg = theme.tokens.colors.bg.hover;

            col = col.child(
                div()
                    .id(SharedString::from(format!("csnp_{i}")))
                    .px_2()
                    .py_0p5()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |h| h.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new_idx = if this.dna.chr_ui.selected_snp_idx == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        this.handle_message(AppMessage::SelectSnpRow(new_idx), cx);
                    }))
                    .child(
                        div()
                            .w(px(110.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(snp.rsid.clone()),
                    )
                    .child(
                        div()
                            .w(px(85.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pos_label),
                    )
                    .child(
                        div().w(px(55.0)).flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(rgb(gt_color))
                                .text_xs()
                                .text_color(rgb(0xFFFFFF))
                                .child(snp.genotype.clone()),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(trait_text),
                    ),
            );
        }

        col.into_any_element()
    }

    // ── Ideogram overview (23 clickable chromosome cards) ────────────────────

    fn render_ideogram_overview(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;

        let t = i18n::t(self.lang);
        let chr_counts: std::collections::HashMap<&str, i64> = self
            .dna
            .chr_ui
            .chr_counts
            .iter()
            .map(|c| (c.chromosome.as_str(), c.snp_count))
            .collect();

        const CHROM_MAX_H: f32 = 100.0;
        const CHROM_W: f32 = 11.0;
        const CEN_W: f32 = 7.0;
        const SCALE: f32 = CHROM_MAX_H / 248.9;

        let max_count = chr_counts.values().copied().max().unwrap_or(1).max(1) as f32;

        // ROH segments: (y0_px, height_px, color_hex) per chromosome index
        let roh_by_ci: Vec<Vec<(f32, f32, u32)>> = {
            let mut map: Vec<Vec<(f32, f32, u32)>> = vec![Vec::new(); 23];
            for seg in &self.dna.analysis_ui.roh_segments {
                if let Some(ci) = chrom_index(&seg.chromosome) {
                    let y0 = seg.start_pos as f32 / 1_000_000.0 * SCALE;
                    let y1 = seg.end_pos as f32 / 1_000_000.0 * SCALE;
                    map[ci].push((y0, (y1 - y0).max(2.0), seg.category.color_hex()));
                }
            }
            map
        };
        let roh_summary_opt = self.dna.analysis_ui.roh_summary.clone();

        let c_arm_p = 0xD1D5DBu32; // light gray
        let c_arm_q = 0xE5E7EBu32; // slightly lighter
        let c_cen = 0xEF4444u32; // red
        let c_stalk = 0x9CA3AFu32; // acrocentric stalk
        let c_density = 0x3B82F6u32; // blue SNP density
        let c_dark_bd = 0x6B7280u32; // heterochromatin bands
        let c_hover = theme.tokens.colors.bg.hover;
        let c_border = theme.tokens.colors.border.default;
        let c_bg_pnl = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;

        let mut grid = div()
            .size_full()
            .id("ideogram_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
            .flex()
            .flex_col()
            .p_2();

        grid = grid.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.secondary)
                .mb_2()
                .child(t.markers_ideogram_title),
        );

        let mut cards_row = div().flex().flex_row().flex_wrap().gap_1();

        for (ci, &chr_name) in CHROMS.iter().enumerate() {
            let (cen_start, cen_end, total_mbp) = CEN[ci];
            let acro = ACROCENTRIC[ci];
            let count = chr_counts.get(chr_name).copied().unwrap_or(0) as f32;
            let density = count / max_count;

            let total_h = total_mbp * SCALE;
            let cen_y0 = cen_start * SCALE;
            let cen_y1 = cen_end * SCALE;
            let cen_h = (cen_y1 - cen_y0).max(3.0);
            let q_h = total_h - cen_y1;
            let overlay_h = q_h * density;

            let dark: Vec<(f32, f32)> = DARK_BANDS
                .iter()
                .filter(|(idx, _, _)| *idx == ci as u8)
                .map(|(_, s, e)| (*s * SCALE, (*e - *s) * SCALE))
                .collect();

            let chr_for_click = chr_name.to_string();
            let chr_label = chr_name.to_string();
            let roh_segs = roh_by_ci[ci].clone();

            let chrom_canvas = canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let ox = bounds.origin.x;
                    let oy = bounds.origin.y;

                    // p arm
                    if acro {
                        if cen_y0 > 1.0 {
                            window.paint_quad(gpui::fill(
                                gpui::Bounds {
                                    origin: gpui::point(ox, oy),
                                    size: gpui::size(px(CEN_W), px(cen_y0)),
                                },
                                rgb(c_stalk),
                            ));
                        }
                    } else {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy),
                                size: gpui::size(px(CHROM_W), px(cen_y0)),
                            },
                            rgb(c_arm_p),
                        ));
                    }

                    // Centromere
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox + px((CHROM_W - CEN_W) / 2.0), oy + px(cen_y0)),
                            size: gpui::size(px(CEN_W), px(cen_h)),
                        },
                        rgb(c_cen),
                    ));

                    // q arm
                    if q_h > 0.0 {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy + px(cen_y1)),
                                size: gpui::size(px(CHROM_W), px(q_h)),
                            },
                            rgb(c_arm_q),
                        ));
                    }

                    // Dark heterochromatic bands (Giemsa pattern)
                    for (band_y, band_h) in &dark {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox + px(1.0), oy + px(*band_y)),
                                size: gpui::size(px(CHROM_W - 2.0), px(*band_h)),
                            },
                            rgb(c_dark_bd),
                        ));
                    }

                    // SNP density overlay
                    if overlay_h > 0.0 {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox + px(2.0), oy + px(cen_y1)),
                                size: gpui::size(px(CEN_W - 2.0), px(overlay_h)),
                            },
                            rgb(c_density),
                        ));
                    }

                    // ROH overlay: 3px strip on the left edge of the chromosome
                    for (ry0, rh, rcolor) in &roh_segs {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy + px(*ry0)),
                                size: gpui::size(px(3.0), px(*rh)),
                            },
                            rgb(*rcolor),
                        ));
                    }
                },
            )
            .w(px(CHROM_W))
            .h(px(total_h));

            let snp_badge: gpui::AnyElement = if count > 0.0 {
                div()
                    .text_xs()
                    .text_color(rgb(c_density))
                    .child(if count >= 1000.0 {
                        format!("{:.0}k", count / 1000.0)
                    } else {
                        format!("{:.0}", count)
                    })
                    .into_any_element()
            } else {
                div().into_any_element()
            };

            cards_row = cards_row.child(
                div()
                    .id(SharedString::from(format!("chrom_{ci}")))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .px_1()
                    .py_1()
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_pnl)
                    .cursor_pointer()
                    .hover(move |h| h.bg(c_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            AppMessage::SelectChromosome(Some(chr_for_click.clone())),
                            cx,
                        );
                    }))
                    .child(chrom_canvas)
                    .child(div().text_xs().text_color(c_muted).child(chr_label))
                    .child(snp_badge),
            );
        }

        grid = grid.child(cards_row);
        grid = grid.child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .flex_wrap()
                .pt_2()
                .child(legend_dot_hex(0xEF4444, "Centrómero", theme))
                .child(legend_dot_hex(0xD1D5DB, "Brazo p", theme))
                .child(legend_dot_hex(0xE5E7EB, "Brazo q", theme))
                .child(legend_dot_hex(0x6B7280, "Heterocromatina", theme))
                .child(legend_dot_hex(0x3B82F6, "Densidad SNPs", theme))
                .child(legend_dot_hex(0xFF5733, "ROH >10 Mbp", theme))
                .child(legend_dot_hex(0xF59E0B, "ROH 5–10 Mbp", theme))
                .child(legend_dot_hex(0xFCD34D, "ROH 2–5 Mbp", theme)),
        );
        grid = grid.child(
            div()
                .mt_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.markers_ideogram_legend),
        );

        // ROH summary card (shown when ROH has been computed)
        if let Some(ref summary) = roh_summary_opt {
            let autozygosity = format!("{:.3}%", summary.autozygosity_pct);
            let total_mbp = format!("{:.1} Mbp", summary.total_roh_mbp);
            grid = grid.child(
                div()
                    .mt_2()
                    .p_2()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.markers_roh_summary_title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_1()
                            .child(stat_chip_fn(&autozygosity, "Autozigosidad", theme))
                            .child(stat_chip_fn(&total_mbp, "ROH total", theme))
                            .child(stat_chip_fn(
                                &summary.segment_count.to_string(),
                                "Segmentos",
                                theme,
                            ))
                            .child(stat_chip_fn(
                                &summary.very_recent.to_string(),
                                ">10 Mbp",
                                theme,
                            ))
                            .child(stat_chip_fn(&summary.recent.to_string(), "5–10 Mbp", theme))
                            .child(stat_chip_fn(
                                &summary.moderate.to_string(),
                                "2–5 Mbp",
                                theme,
                            ))
                            .child(stat_chip_fn(
                                &summary.background.to_string(),
                                "1.5–2 Mbp",
                                theme,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(roh_interpretation(summary.autozygosity_pct)),
                    ),
            );
        }

        grid.into_any_element()
    }

    // ── Chromosome detail panel ───────────────────────────────────────────────

    fn render_chromosome_detail(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(ref chr) = self.dna.chr_ui.selected_chr else {
            return div().into_any_element();
        };
        let chr = chr.clone();

        if self.dna.chr_ui.chr_snps_loading {
            return div()
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.markers_chr_loading.replacen("{}", &chr, 1)),
                )
                .into_any_element();
        }

        let ci = match chrom_index(&chr) {
            Some(i) => i,
            None => {
                return div()
                    .p_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.chr_browser_unknown),
                    )
                    .into_any_element();
            }
        };

        let snps = &self.dna.chr_ui.chr_snps;
        let (cen_start, cen_end, total_mbp) = CEN[ci];
        let acro = ACROCENTRIC[ci];

        // Statistics
        let total = snps.len();
        let het_ct = snps.iter().filter(|s| s.heterozygous).count();
        let hom_ct = total - het_ct;
        let het_pct = if total > 0 {
            het_ct as f32 / total as f32 * 100.0
        } else {
            0.0
        };
        let trait_ct = snps.iter().filter(|s| s.trait_name.is_some()).count();

        // Canvas drawing
        const CHR_W: f32 = 18.0;
        const CEN_W2: f32 = 12.0;
        const MAX_H: f32 = 320.0;
        let scale = MAX_H / total_mbp.max(50.0);
        let total_h = total_mbp * scale;
        let cen_y0 = cen_start * scale;
        let cen_y1 = cen_end * scale;
        let cen_h = (cen_y1 - cen_y0).max(4.0);
        let q_h = total_h - cen_y1;

        let dark: Vec<(f32, f32)> = DARK_BANDS
            .iter()
            .filter(|(idx, _, _)| *idx == ci as u8)
            .map(|(_, s, e)| (*s * scale, (*e - *s) * scale))
            .collect();

        // SNP ticks (y_pos, color_hex)
        let tick_data: Vec<(f32, u32)> = snps
            .iter()
            .map(|s| {
                let y = s.position as f32 / 1_000_000.0 * scale;
                let c = if s.heterozygous {
                    0x3B82F6u32
                } else {
                    0x10B981u32
                };
                (y, c)
            })
            .collect();

        let c_arm_p = 0xD1D5DBu32;
        let c_arm_q = 0xE5E7EBu32;
        let c_cen_hex = 0xEF4444u32;
        let c_stalk = 0x9CA3AFu32;
        let c_dark = 0x6B7280u32;

        // ROH segments for this chromosome (for canvas overlay + stats)
        let roh_segs_detail: Vec<(f32, f32, u32)> = self
            .dna
            .analysis_ui
            .roh_segments
            .iter()
            .filter(|s| s.chromosome == chr)
            .map(|s| {
                let y0 = s.start_pos as f32 / 1_000_000.0 * scale;
                let y1 = s.end_pos as f32 / 1_000_000.0 * scale;
                (y0, (y1 - y0).max(3.0), s.category.color_hex())
            })
            .collect();
        let roh_total_mbp: f64 = self
            .dna
            .analysis_ui
            .roh_segments
            .iter()
            .filter(|s| s.chromosome == chr)
            .map(|s| s.length_mbp)
            .sum();
        let roh_pct = roh_total_mbp / total_mbp as f64 * 100.0;
        let roh_count_chr = roh_segs_detail.len();

        let chr_canvas = canvas(
            move |_, _, _| {},
            move |bounds, _, window, _| {
                let ox = bounds.origin.x + px(4.0);
                let oy = bounds.origin.y;

                if acro {
                    if cen_y0 > 1.0 {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy),
                                size: gpui::size(px(CEN_W2), px(cen_y0)),
                            },
                            rgb(c_stalk),
                        ));
                    }
                } else {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox, oy),
                            size: gpui::size(px(CHR_W), px(cen_y0)),
                        },
                        rgb(c_arm_p),
                    ));
                }

                window.paint_quad(gpui::fill(
                    gpui::Bounds {
                        origin: gpui::point(ox + px((CHR_W - CEN_W2) / 2.0), oy + px(cen_y0)),
                        size: gpui::size(px(CEN_W2), px(cen_h)),
                    },
                    rgb(c_cen_hex),
                ));

                if q_h > 0.0 {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox, oy + px(cen_y1)),
                            size: gpui::size(px(CHR_W), px(q_h)),
                        },
                        rgb(c_arm_q),
                    ));
                }

                for (band_y, band_h) in &dark {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox + px(1.0), oy + px(*band_y)),
                            size: gpui::size(px(CHR_W - 2.0), px(*band_h)),
                        },
                        rgb(c_dark),
                    ));
                }

                // ROH bands: 6px strip to the left of the chromosome body (before ox)
                for (ry0, rh, rcolor) in &roh_segs_detail {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox - px(8.0), oy + px(*ry0)),
                            size: gpui::size(px(6.0), px(*rh)),
                        },
                        rgb(*rcolor),
                    ));
                }

                for (y, color_hex) in &tick_data {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox + px(CHR_W + 2.0), oy + px(*y)),
                            size: gpui::size(px(10.0), px(1.5)),
                        },
                        rgb(*color_hex),
                    ));
                }
            },
        )
        .w(px(CHR_W + 26.0)) // +8 for ROH strip on left + gap
        .h(px(total_h));

        // Position labels every 50 Mbp
        let mut ruler = div().flex().flex_col().relative().h(px(total_h));
        let mut pos_mbp = 0.0f32;
        let step = if total_mbp > 200.0 {
            50.0f32
        } else if total_mbp > 100.0 {
            25.0
        } else {
            10.0
        };
        while pos_mbp <= total_mbp {
            let y_val = pos_mbp * scale;
            ruler = ruler.child(
                div()
                    .absolute()
                    .top(px(y_val - 5.0))
                    .left(px(0.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(format!("{:.0}", pos_mbp)),
            );
            pos_mbp += step;
        }

        // Selected SNP detail card
        let detail_card = self
            .dna
            .chr_ui
            .selected_snp_idx
            .and_then(|idx| self.dna.chr_ui.chr_snps.get(idx))
            .map(|snp| {
                let gt_color = genotype_color(&snp.genotype);
                let pos_full = format!(
                    "{} bp  ({:.4} Mbp)",
                    snp.position,
                    snp.position as f64 / 1_000_000.0
                );
                let zygosity = if snp.heterozygous {
                    "Heterocigoto"
                } else {
                    "Homocigoto"
                };
                div()
                    .p_2()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .child(snp.rsid.clone()),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .rounded(px(2.0))
                                    .bg(rgb(gt_color))
                                    .text_xs()
                                    .text_color(rgb(0xFFFFFF))
                                    .child(snp.genotype.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(detail_row_fn("Posición", &pos_full, theme))
                            .child(detail_row_fn("Cigosidad", zygosity, theme))
                            .child(detail_row_fn("Cromosoma", &chr, theme))
                            .when_some(snp.trait_name.clone(), |d, tn| {
                                d.child(detail_row_fn("Rasgo", &tn, theme))
                            })
                            .when_some(snp.effect.clone(), |d, eff| {
                                d.child(detail_row_fn("Efecto", &eff, theme))
                            }),
                    )
            });

        let _ = cx; // cx not needed after listeners are registered

        div()
            .size_full()
            .id("chr_detail_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
            .flex()
            .flex_col()
            .p_2()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(format!("Cromosoma {} — hg38", chr)),
            )
            // Statistics chips
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(stat_chip_fn(&format!("{total}"), "SNPs totales", theme))
                    .child(stat_chip_fn(
                        &format!("{:.1}%", het_pct),
                        "Heterocig.",
                        theme,
                    ))
                    .child(stat_chip_fn(&het_ct.to_string(), "Heterocigotos", theme))
                    .child(stat_chip_fn(&hom_ct.to_string(), "Homocigotos", theme))
                    .child(stat_chip_fn(&trait_ct.to_string(), "Con rasgo", theme))
                    .child(stat_chip_fn(
                        &format!("{:.1} Mbp", total_mbp),
                        "Tamaño",
                        theme,
                    ))
                    .when(self.dna.analysis_ui.roh_loaded, |d| {
                        d.child(stat_chip_fn(&roh_count_chr.to_string(), "ROH segs.", theme))
                            .child(stat_chip_fn(
                                &format!("{:.1} Mbp", roh_total_mbp),
                                "ROH total",
                                theme,
                            ))
                            .child(stat_chip_fn(&format!("{:.1}%", roh_pct), "ROH %", theme))
                    }),
            )
            // Chromosome visualization + ruler
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_start()
                    .child(div().w(px(30.0)).h(px(total_h)).relative().child(ruler))
                    .child(chr_canvas)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .pt_1()
                            .child(legend_dot_hex(0x10B981, "Homocigoto", theme))
                            .child(legend_dot_hex(0x3B82F6, "Heterocigoto", theme))
                            .child(legend_dot_hex(0xEF4444, "Centrómero", theme))
                            .child(legend_dot_hex(0x6B7280, "Banda oscura", theme))
                            .child(legend_dot_hex(0xFF5733, "ROH >10 Mbp", theme))
                            .child(legend_dot_hex(0xF59E0B, "ROH 5–10 Mbp", theme))
                            .child(legend_dot_hex(0xFCD34D, "ROH 2–5 Mbp", theme))
                            .child(legend_dot_hex(0xFEF9C3, "ROH 1.5–2 Mbp", theme)),
                    ),
            )
            .when_some(detail_card, |d, card| d.child(card))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.markers_detail_hint),
            )
            .into_any_element()
    }
}

// ── Small layout helpers ──────────────────────────────────────────────────────

fn legend_dot_hex(hex: u32, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(div().w(px(10.0)).h(px(10.0)).bg(rgb(hex)))
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
}

fn stat_chip_fn(value: &str, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .px_2()
        .py_1()
        .bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .rounded(px(4.0))
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
}

fn detail_row_fn(
    label: &str,
    value: &str,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_2()
        .text_xs()
        .child(
            div()
                .w(px(80.0))
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_color(theme.tokens.colors.text.primary)
                .child(value.to_string()),
        )
}

fn qc_chip(value: &str, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_0p5()
        .items_baseline()
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label.to_string()),
        )
}

/// Returns a one-line ROH genealogical interpretation based on autozygosity %.
fn roh_interpretation(autozygosity_pct: f64) -> &'static str {
    if autozygosity_pct >= 6.25 {
        "Autozigosidad elevada: posible endogamia reciente (padres relacionados en ~3–4 grados)."
    } else if autozygosity_pct >= 1.5 {
        "Autozigosidad moderada: ascendencia de población pequeña o parentesco lejano esperado."
    } else if autozygosity_pct >= 0.5 {
        "Autozigosidad baja: dentro del rango típico de poblaciones outbred."
    } else {
        "Autozigosidad muy baja o sin ROH detectados: sin indicios de endogamia reciente."
    }
}
