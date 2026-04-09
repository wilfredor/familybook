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

mod helpers;
mod ideogram;
mod snp_table;

use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use helpers::{PAGE_SIZE, qc_chip};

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
                        this.handle_message(DnaMsg::LoadSnpMarkers { filter: q, page: 0 }, cx);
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
                            this.handle_message(DnaMsg::LoadRoh, cx);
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
                            this.handle_message(DnaMsg::LoadSnpGenomeStats, cx);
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
                            this.handle_message(DnaMsg::DownloadSnpAnnotations, cx);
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
                        this.handle_message(DnaMsg::SelectChromosome(None), cx);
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
                                        DnaMsg::SetSnpPage(this.dna.chr_ui.page - 1),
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
                                        DnaMsg::SetSnpPage(this.dna.chr_ui.page + 1),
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
                            .rounded(theme.corner(2.0))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(pct))
                                    .bg(c_accent)
                                    .rounded(theme.corner(2.0)),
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
                                this.handle_message(DnaMsg::DismissSnpAnnotResult, cx);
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
}
