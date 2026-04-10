//! Sub-tab "Hipótesis MRCA" en Tab 6 Análisis (Fase 6).
//!
//! Layout:
//!   ┌─ barra de control (filtros + generar) ────────────────────────────┐
//!   │  lista de hipótesis (izq)  │  detalle / comparación (dcha)        │
//!   └───────────────────────────────────────────────────────────────────┘

use gpui::{Context, FontWeight, IntoElement, div, prelude::*, px};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::{AppTheme, ThemeMode};
use familybook::dna::mrca::{EvidenceKind, MrcaHypothesis};

impl GpuiRoot {
    pub(crate) fn render_dna_hypotheses(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        let c_border = theme.tokens.colors.border.default;
        let c_border_m = theme.tokens.colors.border.muted;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_app = theme.tokens.colors.bg.app;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_success = theme.tokens.colors.status.success;
        let c_warning = theme.tokens.colors.status.warning;
        let c_error = theme.tokens.colors.status.error;

        let loading = self.dna.hypotheses_ui.loading;
        let loaded = self.dna.hypotheses_ui.loaded;
        let filter = self.dna.hypotheses_ui.filter.clone();
        let selected = self.dna.hypotheses_ui.selected;
        let compare_with = self.dna.hypotheses_ui.compare_with;
        let hypotheses = self.dna.hypotheses_ui.hypotheses.clone();

        // Active case — needed to run generation.
        let active_case = self
            .dna
            .cases_ui
            .selected
            .and_then(|i| self.dna.cases_ui.cases.get(i).cloned());

        // ── Top control bar ───────────────────────────────────────────────────
        let mut control_bar = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_2();

        // Generate / Regenerate button
        if let Some(ref case) = active_case {
            let case_id = case.id;
            let pid = self.dna.person_id.clone().unwrap_or_default();
            let gen_label = if loaded {
                t.dna_hyp_regenerate
            } else {
                t.dna_hyp_generate
            };
            control_bar = control_bar.child(
                div()
                    .id("hyp_generate_btn")
                    .px_2()
                    .py_1()
                    .rounded(theme.corner(4.0))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .bg(c_accent)
                    .text_color(c_inv)
                    .when(loading, |d| d.opacity(0.55))
                    .child(if loading {
                        t.dna_hyp_loading
                    } else {
                        gen_label
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.dna.hypotheses_ui.loading {
                            this.handle_message(
                                DnaMsg::GenerateMrcaHypotheses {
                                    case_id,
                                    person_id: pid.clone(),
                                },
                                cx,
                            );
                        }
                    })),
            );
        }

        // Filter tabs
        let filters: &[(&str, &str)] = &[
            ("active", t.dna_hyp_filter_active),
            ("validated", t.dna_hyp_filter_validated),
            ("discarded", t.dna_hyp_filter_discarded),
            ("all", t.dna_hyp_filter_all),
        ];
        for (idx_f, (key, label)) in filters.iter().enumerate() {
            let active_tab = filter == *key;
            let key_owned = key.to_string();
            control_bar = control_bar.child(
                div()
                    .id(("hyp_filter", idx_f))
                    .px_2()
                    .py_1()
                    .rounded(theme.corner(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(active_tab, |d| {
                        d.border_1().border_color(c_accent).text_color(c_accent)
                    })
                    .when(!active_tab, |d| {
                        d.text_color(c_muted).hover(move |h| h.bg(c_hover))
                    })
                    .child(*label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            DnaMsg::SetHypothesesFilter {
                                filter: key_owned.clone(),
                            },
                            cx,
                        );
                    })),
            );
        }

        // ── Empty / not-loaded states ─────────────────────────────────────────
        if active_case.is_none() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_app)
                .child(control_bar)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_hyp_no_case)),
                )
                .into_any_element();
        }

        if loading {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_app)
                .child(control_bar)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_hyp_loading)),
                )
                .into_any_element();
        }

        let visible: Vec<&MrcaHypothesis> = hypotheses
            .iter()
            .filter(|h| filter == "all" || h.status == filter)
            .collect();

        if !loaded || visible.is_empty() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_app)
                .child(control_bar)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_hyp_empty)),
                )
                .into_any_element();
        }

        // ── Left: list ────────────────────────────────────────────────────────
        let mut list_scroll = div().flex().flex_col();

        for (i, h) in visible.iter().enumerate() {
            let is_sel = selected == Some(i);
            let is_cmp = compare_with == Some(i);
            let score_color = score_color(h.rank_score, c_success, c_warning, c_error);
            let idx = i;
            let hid = h.id;

            let row = div()
                .id(("hyp_row", i))
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(c_border_m)
                .cursor_pointer()
                .when(is_sel, |d| d.bg(c_hover))
                .when(is_cmp && !is_sel, |d| d.border_l_2().border_color(c_accent))
                .when(!is_sel && !is_cmp, |d| d.hover(move |h| h.bg(c_hover)))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            // Score badge
                            div()
                                .w(px(36.0))
                                .h(px(22.0))
                                .rounded(theme.corner(4.0))
                                .bg(score_color)
                                .text_color(c_inv)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(format!("{:.0}", h.rank_score)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c_primary)
                                .child(h.candidate_name.clone()),
                        )
                        .when(is_cmp, |d| {
                            d.child(div().text_xs().text_color(c_accent).child("B"))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(format!("{} {}", h.converging_matches, t.dna_hyp_matches)),
                        )
                        .when_some(h.candidate_birth_year, |d, y| {
                            d.child(div().text_xs().text_color(c_dim).child(format!("b. {y}")))
                        }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let new_sel = if this.dna.hypotheses_ui.selected == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                    this.handle_message(DnaMsg::SelectHypothesis { index: new_sel }, cx);
                    // Auto-clear compare if selecting primary
                    if new_sel.is_none() {
                        this.handle_message(DnaMsg::SetCompareHypothesis { index: None }, cx);
                    }
                    let _ = hid; // used for status ops via detail panel
                }));

            list_scroll = list_scroll.child(row);
        }

        let list_panel = div()
            .w(px(260.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c_border)
            .overflow_hidden()
            .child(
                div()
                    .id("hyp_list_scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                    .child(list_scroll),
            );

        // ── Right: detail or compare panel ───────────────────────────────────
        let right_panel = if compare_with.is_some() && selected.is_some() {
            // Side-by-side compare
            let h_a = selected.and_then(|i| visible.get(i).copied().cloned());
            let h_b = compare_with.and_then(|i| visible.get(i).copied().cloned());

            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .border_b_1()
                        .border_color(c_border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c_primary)
                                .child(t.dna_hyp_compare_title),
                        )
                        .child(
                            div()
                                .id("hyp_clear_cmp")
                                .text_xs()
                                .text_color(c_accent)
                                .cursor_pointer()
                                .child(t.dna_hyp_compare_clear)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.handle_message(
                                        DnaMsg::SetCompareHypothesis { index: None },
                                        cx,
                                    );
                                })),
                        ),
                )
                .child(
                    div()
                        .flex_grow()
                        .id("hyp_cmp_scroll")
                        .overflow_scroll()
                        .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                        .flex()
                        .flex_row()
                        .gap_0()
                        .when_some(h_a, |d, h| {
                            d.child(render_hypothesis_column(
                                &h,
                                "A",
                                c_primary,
                                c_secondary,
                                c_muted,
                                c_dim,
                                c_success,
                                c_warning,
                                c_error,
                                c_inv,
                                c_border_m,
                                t,
                            ))
                        })
                        .when_some(h_b, |d, h| {
                            d.child(render_hypothesis_column(
                                &h,
                                "B",
                                c_primary,
                                c_secondary,
                                c_muted,
                                c_dim,
                                c_success,
                                c_warning,
                                c_error,
                                c_inv,
                                c_border_m,
                                t,
                            ))
                        }),
                )
        } else if let Some(h) = selected.and_then(|i| visible.get(i).copied().cloned()) {
            // Single detail
            let hid = h.id;
            let status = h.status.clone();
            let cmp_idx = if selected.is_some() && visible.len() > 1 {
                // suggest the next hypothesis for comparison
                selected.map(|s| {
                    if s + 1 < visible.len() {
                        s + 1
                    } else {
                        s.saturating_sub(1)
                    }
                })
            } else {
                None
            };

            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .px_4()
                        .py_2()
                        .border_b_1()
                        .border_color(c_border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c_primary)
                                        .child(h.candidate_name.clone()),
                                )
                                .child(div().text_xs().text_color(c_muted).child(format!(
                                    "{}: {:.0}  ·  {} {}",
                                    t.dna_hyp_score,
                                    h.rank_score,
                                    h.converging_matches,
                                    t.dna_hyp_matches,
                                ))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .when(status != "validated", |d| {
                                    d.child(action_btn(
                                        "hyp_validate",
                                        t.dna_hyp_validate,
                                        hid,
                                        "validated",
                                        c_success,
                                        c_inv,
                                        theme,
                                    cx,
                                    ))
                                })
                                .when(status != "discarded", |d| {
                                    d.child(action_btn(
                                        "hyp_discard",
                                        t.dna_hyp_discard,
                                        hid,
                                        "discarded",
                                        c_error,
                                        c_inv,
                                        theme,
                                    cx,
                                    ))
                                })
                                .when(status != "active", |d| {
                                    d.child(action_btn(
                                        "hyp_reopen",
                                        t.dna_hyp_reopen,
                                        hid,
                                        "active",
                                        c_border,
                                        c_primary,
                                        theme,
                                    cx,
                                    ))
                                })
                                .when_some(cmp_idx, |d, ci| {
                                    let ci = ci;
                                    d.child(
                                        div()
                                            .id("hyp_compare_btn")
                                            .px_2()
                                            .py_1()
                                            .rounded(theme.corner(4.0))
                                            .text_xs()
                                            .cursor_pointer()
                                            .border_1()
                                            .border_color(c_accent)
                                            .text_color(c_accent)
                                            .child(t.dna_hyp_compare)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    DnaMsg::SetCompareHypothesis {
                                                        index: Some(ci),
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_grow()
                        .id("hyp_detail_scroll")
                        .overflow_scroll()
                        .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                        .px_4()
                        .py_3()
                        .child(render_hypothesis_column(
                            &h,
                            "",
                            c_primary,
                            c_secondary,
                            c_muted,
                            c_dim,
                            c_success,
                            c_warning,
                            c_error,
                            c_inv,
                            c_border_m,
                            t,
                        )),
                )
        } else {
            div()
                .flex_grow()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dim)
                        .child(t.dna_hyp_select_hint),
                )
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_app)
            .child(control_bar)
            .child(
                div()
                    .flex_grow()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(list_panel)
                    .child(right_panel),
            )
            .into_any_element()
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn score_color(
    score: f32,
    c_success: gpui::Hsla,
    c_warning: gpui::Hsla,
    c_error: gpui::Hsla,
) -> gpui::Hsla {
    if score >= 60.0 {
        c_success
    } else if score >= 30.0 {
        c_warning
    } else {
        c_error
    }
}

#[allow(clippy::too_many_arguments)]
fn render_hypothesis_column(
    h: &MrcaHypothesis,
    label: &str,
    c_primary: gpui::Hsla,
    c_secondary: gpui::Hsla,
    c_muted: gpui::Hsla,
    c_dim: gpui::Hsla,
    c_success: gpui::Hsla,
    c_warning: gpui::Hsla,
    c_error: gpui::Hsla,
    _c_inv: gpui::Hsla,
    c_border_m: gpui::Hsla,
    t: &crate::gui::i18n::Translations,
) -> gpui::AnyElement {
    let col_label = if label.is_empty() {
        String::new()
    } else {
        format!("[{label}] ")
    };

    let mut col = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_4()
        .px_3()
        .py_2()
        .min_w(px(200.0));

    if !col_label.is_empty() {
        col = col.child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(c_primary)
                .child(format!("{}{}", col_label, h.candidate_name.clone())),
        );
    }

    // Person details
    let mut meta_row = div()
        .flex()
        .flex_row()
        .gap_3()
        .text_xs()
        .text_color(c_muted);
    if let Some(y) = h.candidate_birth_year {
        meta_row = meta_row.child(div().child(format!("b. {y}")));
    }
    if let Some(ref p) = h.candidate_birth_place {
        if !p.is_empty() {
            meta_row = meta_row.child(div().child(p.clone()));
        }
    }
    col = col.child(meta_row);

    // Evidence sections
    for (section_label, items, color) in [
        (t.dna_hyp_evidence_for, &h.evidence_for, c_success),
        (t.dna_hyp_evidence_against, &h.evidence_against, c_error),
        (t.dna_hyp_evidence_missing, &h.evidence_missing, c_warning),
    ] {
        if items.is_empty() {
            continue;
        }
        let mut section = div().flex().flex_col().gap_1().child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(color)
                .pb_0p5()
                .border_b_1()
                .border_color(c_border_m)
                .child(section_label),
        );
        for item in items {
            let dot_color = match item.kind {
                EvidenceKind::For => c_success,
                EvidenceKind::Against => c_error,
                EvidenceKind::Missing => c_warning,
            };
            let _ = c_secondary;
            let _ = c_dim;
            section = section.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_start()
                    .child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .mt(px(4.0))
                            .rounded_full()
                            .bg(dot_color)
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_primary)
                            .child(item.label.clone()),
                    ),
            );
        }
        col = col.child(section);
    }

    col.into_any_element()
}

fn action_btn(
    id: &'static str,
    label: &'static str,
    hid: i64,
    new_status: &'static str,
    _bg: gpui::Hsla,
    _fg: gpui::Hsla,
    theme: &AppTheme,
    cx: &mut gpui::Context<GpuiRoot>,
) -> gpui::AnyElement {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(theme.corner(4.0))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.handle_message(
                DnaMsg::SetHypothesisStatus {
                    hypothesis_id: hid,
                    status: new_status.to_string(),
                },
                cx,
            );
        }))
        .into_any_element()
}
