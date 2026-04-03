/// Cromosomas tab (tab index 4) — Phase D of DNA reorganization.
///
/// Unifies Markers/SNP Encyclopedia (ideogram + table) and Chr Browser
/// (23-chromosome overview + detail) under a single tab with a mode toggle:
///
///   Toggle [Ideograma | Tabla SNPs]
///   ──────────────────────────────
///   Ideograma (mode 0) → renders the Chr Browser (overview of all 23 chroms)
///   Tabla SNPs (mode 1) → renders the SNP Markers table + detail panel
///
/// State: `chromosomes_view_mode: u8` in DnaViewState (0=ideograma, 1=tabla).
use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_dna_chromosomes(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_hover = theme.tokens.colors.bg.hover;
        let bg_app = theme.tokens.colors.bg.app;
        let t = i18n::t(self.lang);
        let mode = self.dna.chr_ui.view_mode;

        // ── Mode toggle strip ─────────────────────────────────────────────────
        let mode_strip = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_1()
            .child(
                div()
                    .id("chr_mode_ideogram")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(mode == 0, |d| d.bg(c_accent).text_color(c_inv))
                    .when(mode != 0, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_ideogram)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SetChromosomesViewMode(0), cx);
                    })),
            )
            .child(
                div()
                    .id("chr_mode_table")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(mode == 1, |d| d.bg(c_accent).text_color(c_inv))
                    .when(mode != 1, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_snp_table)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SetChromosomesViewMode(1), cx);
                    })),
            );

        let inner: gpui::AnyElement = if mode == 1 {
            self.render_dna_markers(cx)
        } else {
            self.render_dna_chr_browser(cx)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(mode_strip)
            .child(div().flex_grow().overflow_hidden().child(inner))
            .into_any_element()
    }
}
