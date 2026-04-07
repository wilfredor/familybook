/// Orígenes tab (tab index 1) — Phase B of DNA reorganization.
///
/// Merges Ethnicity (left 60%) and Haplogroups (right 40%) into a single
/// split panel so both sources-of-ancestry questions are answered together.
/// The Haplogroups panel also exposes the snipsa-based haplogroup scoring
/// engine: users can import the Y-DNA / mtDNA mutation tree (snipsa JSON)
/// and compute their top-N haplogroup candidates from raw SNPs.
use gpui::{IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_dna_origins(&mut self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let bg_app = theme.tokens.colors.bg.app;

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(bg_app)
            // Left 60% — Ethnicity
            .child(
                div()
                    .w(gpui::relative(0.60))
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(c_border)
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.bg.panel)
                            .border_b_1()
                            .border_color(c_border)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.dna_ethnic_composition),
                    )
                    .child(
                        div()
                            .flex_grow()
                            .overflow_hidden()
                            .child(self.render_dna_ethnicity()),
                    ),
            )
            // Right 40% — Haplogroups (manual + computed)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.bg.panel)
                            .border_b_1()
                            .border_color(c_border)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.dna_tab_haplogroups),
                    )
                    .child(
                        div()
                            .flex_grow()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(self.render_dna_haplogroups())
                            .child(self.render_haplo_engine(cx)),
                    ),
            )
            .into_any_element()
    }

    /// Renders the snipsa haplogroup scoring panel inside the Haplogroups column.
    fn render_haplo_engine(&self, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_bg = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_text = theme.tokens.colors.text.primary;
        let c_accent = theme.tokens.colors.accent.default;
        let c_success = gpui::rgb(0x22c55e); // green-500
        let c_err = gpui::rgb(0xf87171); // red-400

        let haplo = &self.dna.haplo_ui;
        let y_db_count = haplo.y_db_count;
        let mt_db_count = haplo.mt_db_count;
        let db_loading = haplo.db_loading;
        let computing = haplo.computing;
        let can_compute =
            (y_db_count > 0 || mt_db_count > 0) && self.dna.person_id.is_some() && !computing;
        let db_result = haplo.db_result.clone();
        let compute_result = haplo.compute_result.clone();
        let y_scores = haplo.y_scores.clone();
        let mt_scores = haplo.mt_scores.clone();

        let mut panel = div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(c_border)
            .bg(c_bg)
            .px_3()
            .py_2()
            .gap_1();

        // ── Section header ──────────────────────────────────────────────────
        panel = panel.child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(c_muted)
                .child(t.dna_haplogroup_engine),
        );

        // ── DB status + import buttons ──────────────────────────────────────
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(c_muted)
                        .child(format!("Y: {y_db_count}  MT: {mt_db_count} mutaciones")),
                )
                .child(
                    div()
                        .id("import_y_db_btn")
                        .px_2()
                        .py_1()
                        .text_xs()
                        .cursor_pointer()
                        .text_color(c_accent)
                        .border_1()
                        .border_color(c_border)
                        .rounded_sm()
                        .child(t.dna_import_y_db)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                crate::gui::messages::DnaMsg::ImportHaplogroupDb("Y".to_string()),
                                cx,
                            );
                        })),
                )
                .child(
                    div()
                        .id("import_mt_db_btn")
                        .px_2()
                        .py_1()
                        .text_xs()
                        .cursor_pointer()
                        .text_color(c_accent)
                        .border_1()
                        .border_color(c_border)
                        .rounded_sm()
                        .child(t.dna_import_mt_db)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                crate::gui::messages::DnaMsg::ImportHaplogroupDb("MT".to_string()),
                                cx,
                            );
                        })),
                ),
        );

        // ── DB result banner ────────────────────────────────────────────────
        if db_loading {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_importing_db),
            );
        }
        if let Some(msg) = db_result {
            let color = if msg.starts_with("Error") {
                c_err
            } else {
                c_success
            };
            panel = panel.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(color).child(msg))
                    .child(
                        div()
                            .id("dismiss_db_result")
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_muted)
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DismissHaplogroupResult,
                                    cx,
                                );
                            })),
                    ),
            );
        }

        // ── Compute button ──────────────────────────────────────────────────
        panel = panel.child(
            div()
                .id("compute_haplo_btn")
                .px_2()
                .py_1()
                .text_xs()
                .cursor_pointer()
                .text_color(if can_compute { c_accent } else { c_muted })
                .border_1()
                .border_color(c_border)
                .rounded_sm()
                .when(!can_compute, |d| d.opacity(0.45))
                .child(if computing {
                    t.dna_calculating
                } else {
                    t.dna_calc_haplogroup
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(crate::gui::messages::DnaMsg::ComputeHaplogroups, cx);
                })),
        );

        // ── Compute result banner ───────────────────────────────────────────
        if let Some(result) = compute_result {
            let color = if result.starts_with("Error") {
                c_err
            } else {
                c_success
            };
            panel = panel.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(color).child(result))
                    .child(
                        div()
                            .id("dismiss_haplo_result")
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_muted)
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DismissHaplogroupResult,
                                    cx,
                                );
                            })),
                    ),
            );
        }

        // ── Top-N Y-DNA scores ──────────────────────────────────────────────
        if !y_scores.is_empty() {
            panel = panel.child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c_muted)
                    .mt_1()
                    .child(t.dna_y_candidates),
            );
            for (i, s) in y_scores.iter().enumerate() {
                let row_color = if i == 0 { c_accent } else { c_text };
                let bar_w = (s.score.max(0.0) / 100.0).min(1.0) as f32;
                panel = panel.child(score_row(
                    i, &s.name, s.score, s.pos, s.neg, row_color, bar_w, c_muted, c_border,
                ));
            }
        }

        // ── Top-N mtDNA scores ──────────────────────────────────────────────
        if !mt_scores.is_empty() {
            panel = panel.child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c_muted)
                    .mt_1()
                    .child(t.dna_mt_candidates),
            );
            for (i, s) in mt_scores.iter().enumerate() {
                let row_color = if i == 0 { c_accent } else { c_text };
                let bar_w = (s.score.max(0.0) / 100.0).min(1.0) as f32;
                panel = panel.child(score_row(
                    i, &s.name, s.score, s.pos, s.neg, row_color, bar_w, c_muted, c_border,
                ));
            }
        }

        panel
    }
}

/// Renders one score candidate row with a mini progress bar.
fn score_row(
    rank: usize,
    name: &str,
    score: f64,
    pos: u32,
    neg: u32,
    row_color: gpui::Hsla,
    bar_w: f32,
    c_muted: gpui::Hsla,
    c_border: gpui::Hsla,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_px()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .text_xs()
                .child(
                    div()
                        .w_6()
                        .text_color(c_muted)
                        .child(format!("#{}", rank + 1)),
                )
                .child(div().flex_1().text_color(row_color).child(name.to_string()))
                .child(
                    div()
                        .text_color(c_muted)
                        .child(format!("{score:.1}% (+{pos}−{neg})")),
                ),
        )
        .child(
            div()
                .h(gpui::px(3.0))
                .w_full()
                .bg(c_border)
                .rounded_sm()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(bar_w))
                        .bg(row_color)
                        .rounded_sm(),
                ),
        )
}
