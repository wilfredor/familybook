/// DNA Relationship Calculator tab (tab index 11).
///
/// Layout:
///   Left 55%  — cM input + probability results table (Shared cM Project v4.0)
///   Right 45% — Reference table: all relationships with min / mean / max ranges
use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;
use familybook::dna::relationship_calc::{RELATIONSHIPS, calc_probabilities};

// ── colour helpers ─────────────────────────────────────────────────────────────

/// Colour the probability bar by generation distance.
fn gen_color(g: u8) -> u32 {
    match g {
        0 => 0x7C3AED, // self/twin – purple
        1 => 0xEF4444, // parent/child – red
        2 => 0xF97316, // sibling / grandparent – orange
        3 => 0xF59E0B, // great-grandparent – amber
        4 => 0x22C55E, // 1st cousin – green
        5 => 0x10B981, // 1st cousin 1r – teal
        6 => 0x3B82F6, // 2nd cousin – blue
        7 => 0x6366F1, // 2nd cousin 1r – indigo
        _ => 0x9CA3AF, // distant – grey
    }
}

impl GpuiRoot {
    pub(crate) fn render_dna_calc(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let bg_app = theme.tokens.colors.bg.app;

        // Read the text input.
        let raw = self.dna.calc_cm_input.read(cx).content().trim().to_string();
        let cm_opt: Option<f64> = raw.parse::<f64>().ok().filter(|&v| v >= 0.0);
        let calc_input = self.dna.calc_cm_input.clone();

        // ── Left: calculator ─────────────────────────────────────────────────

        let mut left = div()
            .flex()
            .flex_col()
            .gap_0()
            .w(gpui::relative(0.55))
            .border_r_1()
            .border_color(c_border);

        // Input row
        left = left.child(
            div()
                .px_3()
                .py_2()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(c_muted)
                        .w(px(100.0))
                        .child(t.calc_shared_cm),
                )
                .child(div().flex_1().max_w(px(140.0)).child(calc_input))
                .child(
                    div()
                        .id("calc_btn")
                        .px_2()
                        .py_1()
                        .border_1()
                        .border_color(c_border)
                        .bg(c_panel)
                        .text_xs()
                        .cursor_pointer()
                        .text_color(c_accent)
                        .hover(move |h| h.bg(c_panel))
                        .child(t.calc_calculate), // button is decorative: we compute inline on each render
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_dis)
                        .child("(Proyecto cM Compartido v4.0)"),
                ),
        );

        // Results or placeholder
        if let Some(cm) = cm_opt {
            let candidates = calc_probabilities(cm, 0.005);

            if candidates.is_empty() {
                left = left.child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_dis).child(t.calc_no_results)),
                );
            } else {
                // Header
                let results_header = div()
                    .px_2()
                    .py_1()
                    .bg(c_panel)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .text_xs()
                    .text_color(c_muted)
                    .child(div().w(px(30.0)).child("#"))
                    .child(div().flex_1().child(t.calc_likely_relation))
                    .child(div().w(px(65.0)).child(t.calc_probability))
                    .child(div().w(px(55.0)).child(t.calc_cm_range))
                    .child(div().w(px(40.0)).child(t.calc_gen));

                let mut results_col = div()
                    .id("calc_results_scroll")
                    .overflow_scroll()
                    .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                    .flex()
                    .flex_col();

                for (i, cand) in candidates.iter().enumerate() {
                    let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
                    let pct = cand.probability * 100.0;
                    let bar_w = (pct * 1.4).min(140.0) as f32;
                    let color = gen_color(cand.generations);
                    let range = if cand.min < 1.0 {
                        format!("{:.0}–{:.0}", cand.mean * 0.2, cand.max)
                    } else {
                        format!("{:.0}–{:.0}", cand.min, cand.max)
                    };
                    let rank_label = format!("{}", i + 1);
                    let pct_label = format!("{pct:.1}%");
                    let gen_label = format!("G{}", cand.generations);

                    results_col = results_col.child(
                        div()
                            .px_2()
                            .py_1()
                            .bg(row_bg)
                            .border_b_1()
                            .border_color(c_border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            // Rank
                            .child(
                                div()
                                    .w(px(30.0))
                                    .text_xs()
                                    .text_color(c_dis)
                                    .child(rank_label),
                            )
                            // Name + probability bar
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c_primary)
                                            .child(cand.name.to_string()),
                                    )
                                    .child(
                                        div()
                                            .h(px(4.0))
                                            .w(px(bar_w))
                                            .bg(gpui::Rgba::from(rgb(color))),
                                    ),
                            )
                            // Probability %
                            .child(
                                div()
                                    .w(px(65.0))
                                    .text_xs()
                                    .text_color(c_accent)
                                    .child(pct_label),
                            )
                            // cM range
                            .child(div().w(px(55.0)).text_xs().text_color(c_muted).child(range))
                            // Generations
                            .child(
                                div()
                                    .w(px(40.0))
                                    .text_xs()
                                    .text_color(c_dis)
                                    .child(gen_label),
                            ),
                    );
                }

                left = left.child(results_header).child(results_col);
            }
        } else {
            left = left.child(
                div()
                    .flex_grow()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .items_center()
                            .child(div().text_sm().text_color(c_muted).child(t.calc_intro))
                            .child(div().text_sm().text_color(c_muted).child(t.calc_intro_cont))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_dis)
                                    .mt_2()
                                    .child(t.calc_example),
                            ),
                    ),
            );
        }

        // ── Right: reference table ────────────────────────────────────────────

        let ref_header = div()
            .px_2()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_1()
            .text_xs()
            .text_color(c_muted)
            .child(div().flex_1().child(t.calc_relation))
            .child(div().w(px(50.0)).child(t.calc_min_cm))
            .child(div().w(px(55.0)).child(t.calc_avg_cm))
            .child(div().w(px(55.0)).child(t.calc_max_cm))
            .child(div().w(px(35.0)).child(t.calc_gen));

        let mut ref_col = div()
            .id("calc_ref_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col();

        for (i, rel) in RELATIONSHIPS.iter().enumerate() {
            let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
            let color = gen_color(rel.generations);
            let min_str = if rel.min < 1.0 {
                "—".to_string()
            } else {
                format!("{:.0}", rel.min)
            };
            let mean_str = format!("{:.0}", rel.mean);
            let max_str = format!("{:.0}", rel.max);
            let gen_str = format!("G{}", rel.generations);

            ref_col = ref_col.child(
                div()
                    .px_2()
                    .py_1()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(8.0))
                                    .h(px(8.0))
                                    .rounded_full()
                                    .bg(gpui::Rgba::from(rgb(color))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_primary)
                                    .child(rel.name.to_string()),
                            ),
                    )
                    .child(div().w(px(50.0)).text_xs().text_color(c_dis).child(min_str))
                    .child(
                        div()
                            .w(px(55.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(mean_str),
                    )
                    .child(div().w(px(55.0)).text_xs().text_color(c_dis).child(max_str))
                    .child(div().w(px(35.0)).text_xs().text_color(c_dis).child(gen_str)),
            );
        }

        let right = div()
            .flex()
            .flex_col()
            .w(gpui::relative(0.45))
            .child(ref_header)
            .child(ref_col);

        // ── Legend strip ─────────────────────────────────────────────────────

        let legend = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(div().text_xs().text_color(c_muted).child(t.calc_gen_label))
            .child(legend_dot(0, "Gemelo", theme))
            .child(legend_dot(1, "Padre/Hijo", theme))
            .child(legend_dot(2, "Abuelo/Hno", theme))
            .child(legend_dot(3, "Bisabuelo", theme))
            .child(legend_dot(4, "1er primo", theme))
            .child(legend_dot(5, "1r-1v", theme))
            .child(legend_dot(6, "2do primo", theme))
            .child(legend_dot(7, "2do-1v", theme))
            .child(legend_dot(8, "Lejano", theme));

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(left)
                    .child(right),
            )
            .child(legend)
            .into_any_element()
    }
}

fn legend_dot(
    g: u8,
    label: &'static str,
    _theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded_full()
                .bg(gpui::Rgba::from(rgb(gen_color(g)))),
        )
        .child(
            div()
                .text_xs()
                .text_color(gpui::Hsla::from(rgb(0x6B7280u32)))
                .child(label),
        )
}
