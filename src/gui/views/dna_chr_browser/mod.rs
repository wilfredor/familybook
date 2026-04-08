/// Chromosome Browser tab (tab index 9).
///
/// Shows all DNA match segments across the genome in an interactive two-panel layout:
///   Left  35% — Overview grid: 23 chromosome mini-cards with segment coverage heat.
///   Right 65% — Detail view for the selected chromosome:
///               Full-size chromosome ideogram (hg38 Giemsa bands) with centromere,
///               Mbp ruler, and stacked match-segment rows below.
///               Triangulation groups are highlighted with a background band.
use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use familybook::dna::reference_data::{CENTROMERES_HG38 as CEN, CHROMS, chrom_index};
use familybook::dna::scoring::cm_tier_color;
use crate::gui::{GpuiRoot, i18n};

mod chromosome_view;
mod rendering;
mod segments;

use chromosome_view::*;
use rendering::*;
use segments::*;

/// Chromosome index (0-based) in CHROMS.
fn chr_idx(chr: &str) -> Option<usize> {
    chrom_index(chr)
}

// ── Main render ───────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_chr_browser(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dis = theme.tokens.colors.text.disabled;

        // Guard — matches must be loaded.
        let Some(ref matches_resp) = self.dna.matches else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.chr_browser_load_hint),
                )
                .into_any_element();
        };

        let items = &matches_resp.items;
        if items.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.chr_browser_no_matches),
                )
                .into_any_element();
        }

        let selected_chr = self.dna.chr_ui.browser_chr.clone();

        // ── Summary bar ───────────────────────────────────────────────────────
        let n_matches = items.len();
        let n_with_segs = items.iter().filter(|m| !m.segments.is_empty()).count();
        let total_segs: usize = items.iter().map(|m| m.segments.len()).sum();
        let total_cm: f64 = items
            .iter()
            .flat_map(|m| m.segments.iter())
            .filter_map(|s| s.centimorgans)
            .sum();

        let summary = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(browser_chip(
                &n_matches.to_string(),
                t.chr_browser_total_matches,
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &n_with_segs.to_string(),
                t.chr_browser_with_segments,
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &total_segs.to_string(),
                t.chr_browser_total_segments,
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &format!("{total_cm:.0}"),
                t.chr_browser_total_cm,
                c_muted,
                theme,
            ))
            .child(
                div()
                    .ml_auto()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.chr_browser_select_hint),
            );

        // ── Panels ────────────────────────────────────────────────────────────
        let left = self.render_chr_overview(cx);
        let right = if let Some(ref chr) = selected_chr {
            self.render_chr_detail(chr.clone(), cx)
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.chr_browser_select_chr),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(summary)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .w(gpui::relative(0.35))
                            .h_full()
                            .border_r_1()
                            .border_color(c_border)
                            .child(left),
                    )
                    .child(div().flex_1().h_full().child(right)),
            )
            .into_any_element()
    }
}
