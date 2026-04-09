use gpui::{Context, SharedString, div, prelude::*, px};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use familybook::dna::analysis::DnaMatchItem;

use super::helpers::score_badge_bg;

impl GpuiRoot {
    pub(crate) fn render_work_queue(&mut self, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let theme = &self.theme;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_subtle = theme.tokens.colors.bg.panel_muted;
        let bg_app = theme.tokens.colors.bg.app;

        let t = i18n::t(self.lang);
        let loading = self.dna.matches_ui.priorities_loading;
        let scores = self.dna.matches_ui.priority_scores.clone();
        let reasons = self.dna.matches_ui.priority_reasons.clone();
        let analyzed = self.dna.matches_ui.analyzed_set.clone();
        let person_id = self.dna.person_id.clone();

        // ── Header bar with Recalculate button ───────────────────────────────
        let recalc_btn = {
            let pid = person_id.clone();
            div()
                .id("queue_recalc")
                .px_2()
                .py_1()
                .rounded(theme.corner(3.0))
                .text_xs()
                .cursor_pointer()
                .border_1()
                .border_color(c_border)
                .text_color(c_muted)
                .hover(move |h| h.bg(c_hover))
                .child(if loading {
                    t.dna_queue_calculating
                } else {
                    t.dna_queue_recalculate
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(ref p) = pid {
                        this.handle_message(
                            DnaMsg::RecalculateMatchPriorities {
                                person_id: p.clone(),
                            },
                            cx,
                        );
                    }
                }))
        };

        let header = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(div().text_xs().text_color(c_muted).child(t.dna_queue_hint))
            .child(recalc_btn);

        if loading {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(header)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_muted)
                                .child(t.dna_queue_calculating),
                        ),
                );
        }

        // ── Build sorted queue (top 20) ───────────────────────────────────────
        let Some(resp) = self.dna.matches.as_ref() else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(header)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_queue_empty)),
                );
        };

        // Sort all matches by priority score (desc), take top 20.
        let mut queue: Vec<&DnaMatchItem> = resp.items.iter().collect();
        queue.sort_by(|a, b| {
            let sa = scores.get(&a.match_name).copied().unwrap_or(0.0);
            let sb = scores.get(&b.match_name).copied().unwrap_or(0.0);
            sb.total_cmp(&sa)
        });
        queue.truncate(20);

        if queue.is_empty() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(header)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_queue_empty)),
                );
        }

        // ── Column header row ─────────────────────────────────────────────────
        let col_header = div()
            .flex()
            .flex_row()
            .px_3()
            .py_1()
            .bg(c_subtle)
            .border_b_1()
            .border_color(c_border)
            .child(div().w(px(30.0)).text_xs().text_color(c_muted).child("#"))
            .child(
                div()
                    .flex_grow()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_name),
            )
            .child(
                div()
                    .w(px(60.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_cm),
            )
            .child(
                div()
                    .w(px(55.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_queue_score),
            )
            .child(
                div()
                    .w(px(180.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_queue_reasons),
            )
            .child(div().w(px(110.0)));

        // ── Rows ──────────────────────────────────────────────────────────────
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for (rank, m) in queue.iter().enumerate() {
            let mn = m.match_name.clone();
            let score = scores.get(&m.match_name).copied().unwrap_or(0.0);
            let reason_list = reasons.get(&m.match_name).cloned().unwrap_or_default();
            let reason_str = reason_list.join(" · ");
            let is_analyzed = analyzed.contains(&m.match_name);
            let cm_label = m
                .total_cm
                .map(|c| format!("{:.0}", c))
                .unwrap_or_else(|| "—".to_string());

            let mark_label = if is_analyzed {
                t.dna_queue_unmark_analyzed
            } else {
                t.dna_queue_mark_analyzed
            };

            let pid_for_btn = person_id.clone();
            let mn_for_btn = mn.clone();
            let row_bg = if is_analyzed { c_subtle } else { c_panel };

            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(c_border)
                .bg(row_bg)
                .hover(move |h| h.bg(c_hover))
                // rank
                .child(
                    div()
                        .w(px(30.0))
                        .text_xs()
                        .text_color(c_muted)
                        .child(format!("{}", rank + 1)),
                )
                // name
                .child(
                    div()
                        .flex_grow()
                        .text_sm()
                        .text_color(if is_analyzed { c_muted } else { c_primary })
                        .child(SharedString::from(mn.clone())),
                )
                // cM
                .child(
                    div()
                        .w(px(60.0))
                        .text_xs()
                        .text_color(c_muted)
                        .child(SharedString::from(cm_label)),
                )
                // score badge
                .child(
                    div().w(px(55.0)).flex().items_center().child(
                        div()
                            .px_1()
                            .rounded(theme.corner(3.0))
                            .text_xs()
                            .bg(score_badge_bg(score, c_accent, c_muted, c_subtle))
                            .text_color(if score >= 30.0 { c_inv } else { c_muted })
                            .child(format!("{:.0}", score)),
                    ),
                )
                // reasons
                .child(
                    div()
                        .w(px(180.0))
                        .text_xs()
                        .text_color(c_muted)
                        .overflow_hidden()
                        .child(SharedString::from(reason_str)),
                )
                // mark analyzed button
                .child(
                    div()
                        .id(SharedString::from(format!("queue_mark_{}", rank)))
                        .w(px(110.0))
                        .px_2()
                        .py_1()
                        .rounded(theme.corner(3.0))
                        .text_xs()
                        .cursor_pointer()
                        .border_1()
                        .border_color(c_border)
                        .text_color(c_muted)
                        .hover(move |h| h.bg(c_hover))
                        .child(mark_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(ref p) = pid_for_btn {
                                this.handle_message(
                                    DnaMsg::ToggleMatchAnalyzed {
                                        person_id: p.clone(),
                                        match_name: mn_for_btn.clone(),
                                    },
                                    cx,
                                );
                            }
                        })),
                )
                .into_any_element();

            rows.push(row);
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(header)
            .child(col_header)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .children(rows),
            )
    }
}
