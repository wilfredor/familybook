/// Cromosomas tab (tab index 4) — Phase D of DNA reorganization.
///
/// Unifies Markers/SNP Encyclopedia (ideogram + table) and Chr Browser
/// (23-chromosome overview + detail) under a single tab with a mode toggle:
///
///   Toggle [Ideograma | Tabla SNPs | X-ADN]
///   ────────────────────────────────────────
///   Ideograma (mode 0) → renders the Chr Browser (overview of all 23 chroms)
///   Tabla SNPs (mode 1) → renders the SNP Markers table + detail panel
///   X-ADN     (mode 2) → inline X-DNA analysis summary + match table
///
/// State: `chromosomes_view_mode: u8` in DnaViewState (0=ideograma, 1=tabla, 2=x-adn).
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
        // Teal color for X-DNA active toggle (matches chr_browser color palette)
        let c_x_active = gpui::Hsla::from(gpui::rgb(0x14B8A6u32));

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
            )
            .child(
                div()
                    .id("chr_mode_x_dna")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(mode == 2, |d| d.bg(c_x_active).text_color(c_inv))
                    .when(mode != 2, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_x_dna)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SetChromosomesViewMode(2), cx);
                    })),
            );

        let inner: gpui::AnyElement = match mode {
            1 => self.render_dna_markers(cx),
            2 => self.render_dna_x_summary(cx),
            _ => self.render_dna_chr_browser(cx),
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

    /// Inline X-DNA analysis panel — summary stats + sorted match table.
    fn render_dna_x_summary(&self, _cx: &mut Context<Self>) -> gpui::AnyElement {
        use familybook::dna::kinship::{XDnaMatchPath, XDnaTesterMode, analyze_x_dna};

        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_bg_app = theme.tokens.colors.bg.app;
        let c_primary = theme.tokens.colors.text.primary;
        let c_muted = theme.tokens.colors.text.muted;
        let c_disabled = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_warning = theme.tokens.colors.status.warning;
        // Teal for X tones
        let c_x = gpui::Hsla::from(gpui::rgb(0x14B8A6u32));

        let Some(resp) = self.dna.matches.as_ref() else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_sm().text_color(c_disabled).child(t.dna_x_no_data))
                .into_any_element();
        };

        let analysis = analyze_x_dna(&resp.items, self.dna.person_gender.as_deref());
        let summary = &analysis.summary;

        if analysis.matches.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_sm().text_color(c_disabled).child(t.dna_x_no_data))
                .into_any_element();
        }

        // ── Tester mode badge ──────────────────────────────────────────────────
        let mode_label = match summary.tester_mode {
            XDnaTesterMode::MaternalOnly => match self.lang {
                i18n::Lang::Es => "Hombre — solo herencia materna",
                i18n::Lang::En => "Male — maternal inheritance only",
            },
            XDnaTesterMode::Biparental => match self.lang {
                i18n::Lang::Es => "Mujer — herencia biparental",
                i18n::Lang::En => "Female — biparental inheritance",
            },
            XDnaTesterMode::Unknown => match self.lang {
                i18n::Lang::Es => "Género desconocido",
                i18n::Lang::En => "Unknown gender",
            },
        };
        let mode_color = match summary.tester_mode {
            XDnaTesterMode::MaternalOnly => c_x,
            XDnaTesterMode::Biparental => c_accent,
            XDnaTesterMode::Unknown => c_muted,
        };

        // ── Summary cards ──────────────────────────────────────────────────────
        let stat_items: Vec<(&str, String)> = vec![
            (t.dna_x_summary_matches, summary.matches_with_x.to_string()),
            (
                t.dna_x_summary_cm,
                format!("{:.1}", summary.total_x_cm),
            ),
            (t.dna_x_summary_maternal, summary.maternal_matches.to_string()),
            (t.dna_x_summary_paternal, summary.paternal_matches.to_string()),
            (t.dna_x_summary_mixed, summary.mixed_matches.to_string()),
            (t.dna_x_summary_unknown, summary.unknown_matches.to_string()),
            (
                t.dna_x_summary_incompatible,
                summary.incompatible_matches.to_string(),
            ),
        ];

        let mut summary_row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border);
        // Tester mode chip
        summary_row = summary_row.child(
            div()
                .px_2()
                .py_1()
                .rounded(px(3.0))
                .text_xs()
                .text_color(mode_color)
                .border_1()
                .border_color(mode_color.opacity(0.4))
                .child(mode_label),
        );
        for (label, value) in stat_items {
            summary_row = summary_row.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .px_2()
                    .child(div().text_sm().text_color(c_x).child(value))
                    .child(div().text_xs().text_color(c_muted).child(label)),
            );
        }

        // Incompatible warning banner
        let incompatible_banner = if summary.incompatible_matches > 0 {
            let msg = match self.lang {
                i18n::Lang::Es => format!(
                    "{} matches con ruta X incompatible (hombre no puede heredar X del padre)",
                    summary.incompatible_matches
                ),
                i18n::Lang::En => format!(
                    "{} matches with incompatible X path (male cannot inherit X from father)",
                    summary.incompatible_matches
                ),
            };
            div()
                .px_3()
                .py_1()
                .bg(c_warning.opacity(0.10))
                .border_b_1()
                .border_color(c_warning.opacity(0.4))
                .text_xs()
                .text_color(c_warning)
                .child(msg)
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // ── Table header ───────────────────────────────────────────────────────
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
                    .flex_1()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_x_col_match),
            )
            .child(
                div()
                    .w(px(80.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_x_col_cm),
            )
            .child(
                div()
                    .w(px(50.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_x_col_segs),
            )
            .child(
                div()
                    .w(px(100.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_x_col_path),
            );

        // ── Rows ───────────────────────────────────────────────────────────────
        let mut rows = div().flex().flex_col();
        for insight in &analysis.matches {
            let path_color = gpui::Hsla::from(gpui::rgb(match insight.path {
                XDnaMatchPath::Maternal => 0x14B8A6u32,
                XDnaMatchPath::Paternal => 0xF59E0Bu32,
                XDnaMatchPath::Mixed => 0x3B82F6u32,
                XDnaMatchPath::Unknown => 0x9CA3AFu32,
            }));
            let path_label = match (insight.path, self.lang) {
                (XDnaMatchPath::Maternal, i18n::Lang::Es) => "materna",
                (XDnaMatchPath::Maternal, i18n::Lang::En) => "maternal",
                (XDnaMatchPath::Paternal, i18n::Lang::Es) => "paterna",
                (XDnaMatchPath::Paternal, i18n::Lang::En) => "paternal",
                (XDnaMatchPath::Mixed, i18n::Lang::Es) => "mixta",
                (XDnaMatchPath::Mixed, i18n::Lang::En) => "mixed",
                (XDnaMatchPath::Unknown, i18n::Lang::Es) => "desconocida",
                (XDnaMatchPath::Unknown, i18n::Lang::En) => "unknown",
            };
            let incompatible = insight.incompatible_path;
            let cm_str = format!("{:.1}", insight.x_total_cm);
            let name = insight.match_name.clone();
            let segs = insight.x_segments.to_string();

            rows = rows.child(
                div()
                    .flex()
                    .flex_row()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(c_border)
                    .hover(|h| h.bg(c_panel))
                    .when(incompatible, |d| {
                        d.bg(c_warning.opacity(0.06))
                    })
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(c_primary)
                            .child(name),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_xs()
                            .text_color(c_x)
                            .child(cm_str),
                    )
                    .child(
                        div()
                            .w(px(50.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(segs),
                    )
                    .child(
                        div()
                            .w(px(100.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(path_color)
                                    .child(path_label),
                            )
                            .when(incompatible, |d| {
                                d.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(c_warning.opacity(0.15))
                                        .text_xs()
                                        .text_color(c_warning)
                                        .child("!"),
                                )
                            }),
                    ),
            );
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_bg_app)
            .child(summary_row)
            .child(incompatible_banner)
            .child(header)
            .child(
                div()
                    .id("x_dna_rows_scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .child(rows),
            )
            .into_any_element()
    }
}
