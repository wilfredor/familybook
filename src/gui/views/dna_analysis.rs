/// Análisis tab (tab index 6) — Phase E of DNA reorganization.
///
/// Merges Kinship (triangulation), Cluster Analysis (Leeds Method), and
/// ROH (Runs of Homozygosity) under a single tab with a sub-nav bar:
///
///   Sub-nav [Parentesco | Clusters | ROH]
///   ──────────────────────────────────────
///   Parentesco (0) → renders render_dna_kinship(cx)
///   Clusters   (1) → renders render_dna_clustering(cx)
///   ROH        (2) → renders render_dna_roh_panel(cx) (inline, defined here)
///
/// State: `analysis_sub_tab: u8` in DnaViewState (default 0).
use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_dna_analysis(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_hover = theme.tokens.colors.bg.hover;
        let bg_app = theme.tokens.colors.bg.app;
        let t = i18n::t(self.lang);
        let sub = self.dna.analysis_ui.sub_tab;

        // ── Sub-nav strip ─────────────────────────────────────────────────────
        let conflict_count = self.dna.conflicts_ui.active_count();
        let conflicts_label = if conflict_count > 0 {
            format!("{} ({})", t.dna_sub_conflicts, conflict_count)
        } else {
            t.dna_sub_conflicts.to_string()
        };
        // leak to &str so it can be used in the labels array lifetime
        let conflicts_label: &str = Box::leak(conflicts_label.into_boxed_str());

        let labels: [(u8, &str); 6] = [
            (0, t.dna_sub_kinship),
            (1, t.dna_sub_clusters),
            (2, t.dna_sub_roh),
            (3, t.dna_sub_graph),
            (4, conflicts_label),
            (5, t.dna_sub_hypotheses),
        ];
        let mut sub_nav = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_1();
        for (idx, label) in labels {
            let active = sub == idx;
            sub_nav = sub_nav.child(
                div()
                    .id(("analysis_sub", idx as usize))
                    .px_2()
                    .py_1()
                    .rounded(theme.corner(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(active, |d| d.bg(c_accent).text_color(c_inv))
                    .when(!active, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(DnaMsg::SetAnalysisSubTab(idx), cx);
                    })),
            );
        }

        let inner: gpui::AnyElement = match sub {
            1 => self.render_dna_clustering(cx),
            2 => self.render_dna_roh_panel(cx),
            3 => self.render_dna_network_graph(cx),
            4 => self.render_dna_conflicts(cx),
            5 => self.render_dna_hypotheses(cx),
            _ => self.render_dna_kinship(cx),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(sub_nav)
            .child(div().flex_grow().overflow_hidden().child(inner))
            .into_any_element()
    }

    /// Inline ROH panel — shows summary stats + sortable segment table.
    fn render_dna_roh_panel(&self, _cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_bg_app = theme.tokens.colors.bg.app;
        let c_primary = theme.tokens.colors.text.primary;
        let c_muted = theme.tokens.colors.text.muted;
        let c_disabled = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;

        let segments = &self.dna.analysis_ui.roh_segments;
        let summary = &self.dna.analysis_ui.roh_summary;
        let loading = self.dna.analysis_ui.roh_loading;
        let loaded = self.dna.analysis_ui.roh_loaded;

        if loading {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_disabled)
                        .child(t.dna_roh_detecting),
                )
                .into_any_element();
        }

        if !loaded {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_disabled)
                        .child(t.dna_roh_select_hint),
                )
                .into_any_element();
        }

        if segments.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_disabled)
                        .child(t.dna_roh_no_raw),
                )
                .into_any_element();
        }

        // ── Summary row ───────────────────────────────────────────────────────
        let summary_row = if let Some(s) = summary {
            let items: Vec<(&str, String)> = vec![
                (t.dna_roh_segments, s.segment_count.to_string()),
                (t.dna_roh_total, format!("{:.1} Mbp", s.total_roh_mbp)),
                (
                    t.dna_roh_autozygosity,
                    format!("{:.2}%", s.autozygosity_pct),
                ),
                (t.dna_roh_gt10, s.very_recent.to_string()),
                (t.dna_roh_5_10, s.recent.to_string()),
                (t.dna_roh_2_5, s.moderate.to_string()),
                (t.dna_roh_1_5_2, s.background.to_string()),
            ];
            let mut row = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .px_3()
                .py_2()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border);
            for (label, value) in items {
                row = row.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .px_2()
                        .child(div().text_sm().text_color(c_accent).child(value))
                        .child(div().text_xs().text_color(c_muted).child(label)),
                );
            }
            row.into_any_element()
        } else {
            div().into_any_element()
        };

        // ── Table header ──────────────────────────────────────────────────────
        let header = div()
            .flex()
            .flex_row()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .child(
                div()
                    .w(px(60.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_chr),
            )
            .child(
                div()
                    .w(px(100.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_start_mbp),
            )
            .child(
                div()
                    .w(px(100.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_end_mbp),
            )
            .child(
                div()
                    .w(px(90.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_length),
            )
            .child(
                div()
                    .w(px(70.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_snps),
            )
            .child(
                div()
                    .flex_grow()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_category),
            );

        // ── Rows ──────────────────────────────────────────────────────────────
        let mut rows_col = div().flex().flex_col();
        for seg in segments.iter() {
            let cat_label = seg.category.label();
            let cat_color = {
                let hex = seg.category.color_hex();
                gpui::Hsla::from(gpui::rgb(hex))
            };
            rows_col = rows_col.child(
                div()
                    .flex()
                    .flex_row()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(c_border)
                    .hover(|h| h.bg(c_panel))
                    .child(
                        div()
                            .w(px(60.0))
                            .text_xs()
                            .text_color(c_primary)
                            .child(seg.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(100.0))
                            .text_xs()
                            .text_color(c_primary)
                            .child(format!("{:.2}", seg.start_pos as f64 / 1_000_000.0)),
                    )
                    .child(
                        div()
                            .w(px(100.0))
                            .text_xs()
                            .text_color(c_primary)
                            .child(format!("{:.2}", seg.end_pos as f64 / 1_000_000.0)),
                    )
                    .child(
                        div()
                            .w(px(90.0))
                            .text_xs()
                            .text_color(c_primary)
                            .child(format!("{:.2} Mbp", seg.length_mbp)),
                    )
                    .child(
                        div()
                            .w(px(70.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(seg.snp_count.to_string()),
                    )
                    .child(
                        div()
                            .flex_grow()
                            .text_xs()
                            .text_color(cat_color)
                            .child(cat_label),
                    ),
            );
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_bg_app)
            .child(summary_row)
            .child(header)
            .child(div().flex_grow().overflow_hidden().child(rows_col))
            .into_any_element()
    }
}
