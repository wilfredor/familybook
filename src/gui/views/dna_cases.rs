use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};
use serde_json;

use crate::gui::messages::DnaMsg;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(crate) fn render_dna_cases(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_app = theme.tokens.colors.bg.app;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inverse = theme.tokens.colors.text.inverse;
        let c_success = theme.tokens.colors.status.success;
        let c_warning = theme.tokens.colors.status.warning;
        let c_error = theme.tokens.colors.status.error;

        let loading = self.dna.cases_ui.loading;
        let form_open = self.dna.cases_ui.form_open;
        let selected = self.dna.cases_ui.selected;
        let cases = self.dna.cases_ui.cases.clone();
        let case_matches = self.dna.cases_ui.case_matches.clone();
        let form_error = self.dna.cases_ui.form_error.clone();
        let form_title_input = self.dna.cases_ui.form_title.clone();
        let form_obj_input = self.dna.cases_ui.form_objective.clone();
        let history = self.dna.cases_ui.history.clone();
        let history_loading = self.dna.cases_ui.history_loading;
        let note_input = self.dna.cases_ui.note_input.clone();
        // Currently selected match name (from Tab 2) to add to a case.
        let selected_match_name = self.dna.matches_ui.selected.clone();

        let pid = self.dna.person_id.clone().unwrap_or_default();

        // ── LEFT PANEL: case list ─────────────────────────────────────────────
        let mut left_panel = div()
            .w(px(240.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c_border)
            // Header row
            .child(
                div()
                    .px_2()
                    .py_1p5()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(c_border)
                    .child(div().text_xs().text_color(c_secondary).child(t.cases_title))
                    .child(
                        button(
                            theme,
                            t.cases_new,
                            ButtonVariant::Secondary,
                            ControlSize::Xs,
                            false,
                        )
                        .id("cases_new_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(DnaMsg::ToggleCaseForm, cx);
                        })),
                    ),
            );

        // New case form
        if form_open {
            let pid2 = pid.clone();
            let mut form = div()
                .px_2()
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .border_b_1()
                .border_color(c_border)
                .bg(c_panel)
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_muted)
                        .child(t.cases_form_title_label),
                )
                .child(form_title_input)
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_muted)
                        .child(t.cases_form_obj_label),
                )
                .child(form_obj_input);

            if let Some(ref err) = form_error {
                form = form.child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_error)
                        .child(err.clone()),
                );
            }

            form = form.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .child(
                        button(
                            theme,
                            t.cases_form_save,
                            ButtonVariant::Primary,
                            ControlSize::Xs,
                            false,
                        )
                        .id("cases_form_save")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let title = this
                                .dna
                                .cases_ui
                                .form_title
                                .read(cx)
                                .content()
                                .trim()
                                .to_string();
                            if title.is_empty() {
                                this.dna.cases_ui.form_error =
                                    Some("El título es obligatorio".to_string());
                                cx.notify();
                                return;
                            }
                            let objective = this
                                .dna
                                .cases_ui
                                .form_objective
                                .read(cx)
                                .content()
                                .trim()
                                .to_string();
                            this.handle_message(
                                DnaMsg::NewCase {
                                    person_id: pid2.clone(),
                                    title,
                                    objective,
                                },
                                cx,
                            );
                        })),
                    )
                    .child(
                        button(
                            theme,
                            t.cancel,
                            ButtonVariant::Subtle,
                            ControlSize::Xs,
                            false,
                        )
                        .id("cases_form_cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(DnaMsg::ToggleCaseForm, cx);
                        })),
                    ),
            );

            left_panel = left_panel.child(form);
        }

        // Case list rows
        if loading {
            left_panel = left_panel.child(
                div()
                    .px_2()
                    .py_2()
                    .text_xs()
                    .text_color(c_dim)
                    .child(t.cases_loading),
            );
        } else if cases.is_empty() {
            left_panel = left_panel.child(
                div()
                    .px_2()
                    .py_3()
                    .text_xs()
                    .text_color(c_dim)
                    .child(t.cases_empty),
            );
        } else {
            for (i, case) in cases.iter().enumerate() {
                let is_selected = selected == Some(i);
                let status_color = match case.status.as_str() {
                    "active" => c_success,
                    "paused" => c_warning,
                    _ => c_dim,
                };
                let title = case.title.clone();
                let status = case.status.clone();
                let status_text = match status.as_str() {
                    "active" => t.cases_status_active,
                    "paused" => t.cases_status_paused,
                    _ => t.cases_status_closed,
                };
                left_panel = left_panel.child(
                    div()
                        .id(SharedString::from(format!("case_row_{i}")))
                        .px_2()
                        .py_1p5()
                        .cursor_pointer()
                        .border_b_1()
                        .border_color(c_border)
                        .when(is_selected, |d| d.bg(c_accent).text_color(c_inverse))
                        .when(!is_selected, move |d| {
                            d.text_color(c_primary).hover(move |h| h.bg(c_hover))
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(status_color),
                        )
                        .child(
                            div()
                                .flex_grow()
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(if is_selected { c_inverse } else { c_primary })
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(if is_selected {
                                            c_inverse.opacity(0.7)
                                        } else {
                                            c_dim
                                        })
                                        .child(status_text),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(DnaMsg::SelectCase { index: Some(i) }, cx);
                        })),
                );
            }
        }

        // ── RIGHT PANEL: case detail ──────────────────────────────────────────
        let right_panel: gpui::AnyElement = if let Some(idx) = selected {
            if let Some(case) = cases.get(idx) {
                let case_id = case.id;
                let status = case.status.clone();
                let is_active = status == "active";
                let is_paused = status == "paused";
                let is_closed = status == "closed";
                let status_color = match status.as_str() {
                    "active" => c_success,
                    "paused" => c_warning,
                    _ => c_dim,
                };
                let status_text = match status.as_str() {
                    "active" => t.cases_status_active,
                    "paused" => t.cases_status_paused,
                    _ => t.cases_status_closed,
                };

                let mut detail = div()
                    .flex_grow()
                    .h_full()
                    .id("case_detail_scroll")
                    .overflow_scroll()
                    .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    // Header
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_grow()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(c_secondary)
                                            .child(case.title.clone()),
                                    )
                                    .when(!case.objective.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(c_muted)
                                                .child(case.objective.clone()),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(theme.corner(3.0))
                                    .bg(status_color.opacity(0.15))
                                    .text_size(px(9.0))
                                    .text_color(status_color)
                                    .flex_shrink_0()
                                    .child(status_text),
                            ),
                    )
                    // Status actions
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .when(!is_active, |d| {
                                d.child(
                                    button(
                                        theme,
                                        t.cases_action_reopen,
                                        ButtonVariant::Secondary,
                                        ControlSize::Xs,
                                        false,
                                    )
                                    .id("case_reopen_btn")
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.handle_message(
                                                DnaMsg::SetCaseStatus {
                                                    case_id,
                                                    status: "active".to_string(),
                                                },
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            })
                            .when(!is_paused, |d| {
                                d.child(
                                    button(
                                        theme,
                                        t.cases_action_pause,
                                        ButtonVariant::Secondary,
                                        ControlSize::Xs,
                                        false,
                                    )
                                    .id("case_pause_btn")
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.handle_message(
                                                DnaMsg::SetCaseStatus {
                                                    case_id,
                                                    status: "paused".to_string(),
                                                },
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            })
                            .when(!is_closed, |d| {
                                d.child(
                                    button(
                                        theme,
                                        t.cases_action_close,
                                        ButtonVariant::Secondary,
                                        ControlSize::Xs,
                                        false,
                                    )
                                    .id("case_close_btn")
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.handle_message(
                                                DnaMsg::SetCaseStatus {
                                                    case_id,
                                                    status: "closed".to_string(),
                                                },
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            }),
                    );

                // Notes section
                detail = detail.child(
                    div()
                        .p_2()
                        .bg(c_panel)
                        .border_1()
                        .border_color(c_border)
                        .rounded(theme.corner(3.0))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(t.cases_notes_label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if case.notes.is_empty() {
                                    c_dim
                                } else {
                                    c_muted
                                })
                                .child(if case.notes.is_empty() {
                                    t.cases_notes_empty.to_string()
                                } else {
                                    case.notes.clone()
                                }),
                        ),
                );

                // Linked matches section
                let mut matches_section = div()
                    .p_2()
                    .bg(c_app)
                    .border_1()
                    .border_color(c_border)
                    .rounded(theme.corner(3.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(c_muted).child(format!(
                                "{} ({})",
                                t.cases_matches_label,
                                case_matches.len()
                            )))
                            .when(selected_match_name.is_some(), |d| {
                                let mn = selected_match_name.clone().unwrap_or_default();
                                let already_in = case_matches.iter().any(|(m, _)| m == &mn);
                                if already_in {
                                    d
                                } else {
                                    d.child(
                                        button(
                                            theme,
                                            t.cases_add_match,
                                            ButtonVariant::Secondary,
                                            ControlSize::Xs,
                                            false,
                                        )
                                        .id("case_add_match_btn")
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(mn) =
                                                    this.dna.matches_ui.selected.clone()
                                                {
                                                    let selected_case_id = this
                                                        .dna
                                                        .cases_ui
                                                        .selected
                                                        .and_then(|i| {
                                                            this.dna.cases_ui.cases.get(i)
                                                        })
                                                        .map(|c| c.id);
                                                    if let Some(cid) = selected_case_id {
                                                        this.handle_message(
                                                            DnaMsg::AddMatchToCase {
                                                                case_id: cid,
                                                                match_name: mn,
                                                            },
                                                            cx,
                                                        );
                                                    }
                                                }
                                            }),
                                        ),
                                    )
                                }
                            }),
                    );

                if case_matches.is_empty() {
                    matches_section = matches_section.child(
                        div()
                            .text_xs()
                            .text_color(c_dim)
                            .child(t.cases_matches_empty),
                    );
                } else {
                    for (mn, _note) in &case_matches {
                        let mn_clone = mn.clone();
                        matches_section = matches_section.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .py_0p5()
                                .border_b_1()
                                .border_color(c_border)
                                .child(div().text_xs().text_color(c_muted).child(mn.clone()))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("case_rm_match_{mn_clone}")))
                                        .px_1()
                                        .text_size(px(9.0))
                                        .text_color(c_dim)
                                        .cursor_pointer()
                                        .hover(move |h| h.text_color(c_error))
                                        .child("✕")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                DnaMsg::RemoveMatchFromCase {
                                                    case_id,
                                                    match_name: mn_clone.clone(),
                                                },
                                                cx,
                                            );
                                        })),
                                ),
                        );
                    }
                }

                // ── History section ───────────────────────────────────────
                let mut history_section = div()
                    .p_2()
                    .bg(c_panel)
                    .border_1()
                    .border_color(c_border)
                    .rounded(theme.corner(3.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    // Header row: label + "Add note" button
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_muted)
                                    .child(t.case_history_title),
                            )
                            .child(
                                button(
                                    theme,
                                    t.case_history_add_note,
                                    ButtonVariant::Secondary,
                                    ControlSize::Xs,
                                    false,
                                )
                                .id("case_add_note_btn")
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        let text = this
                                            .dna
                                            .cases_ui
                                            .note_input
                                            .read(cx)
                                            .content()
                                            .trim()
                                            .to_string();
                                        if !text.is_empty() {
                                            this.handle_message(
                                                DnaMsg::AddCaseNote { case_id, text },
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            ),
                    )
                    // Note input
                    .child(note_input);

                if history_loading {
                    history_section = history_section.child(
                        div()
                            .text_size(px(9.0))
                            .text_color(c_dim)
                            .child(t.cases_loading),
                    );
                } else if history.is_empty() {
                    history_section = history_section.child(
                        div()
                            .text_size(px(9.0))
                            .text_color(c_dim)
                            .child(t.case_history_empty),
                    );
                } else {
                    for event in history.iter().rev() {
                        let label = match event.event_type.as_str() {
                            "status_changed" => t.case_history_event_status_changed,
                            "match_linked" => t.case_history_event_match_linked,
                            "match_removed" => t.case_history_event_match_removed,
                            "hypothesis_added" => t.case_history_event_hypothesis_added,
                            "hypothesis_accepted" => t.case_history_event_hypothesis_accepted,
                            "hypothesis_rejected" => t.case_history_event_hypothesis_rejected,
                            _ => t.case_history_event_note_added,
                        };
                        let icon = match event.event_type.as_str() {
                            "status_changed" => "⟳",
                            "match_linked" => "＋",
                            "match_removed" => "−",
                            "hypothesis_added" => "⬡",
                            "hypothesis_accepted" => "✓",
                            "hypothesis_rejected" => "✗",
                            _ => "✎",
                        };
                        // Parse note text from payload if present
                        let detail_text: Option<String> = if event.event_type == "note_added" {
                            serde_json::from_str::<serde_json::Value>(&event.payload)
                                .ok()
                                .and_then(|v| v["text"].as_str().map(|s| s.to_string()))
                        } else {
                            None
                        };
                        let ts = event
                            .created_at
                            .get(..16)
                            .unwrap_or(&event.created_at)
                            .to_string();
                        history_section = history_section.child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .items_start()
                                .py_0p5()
                                .border_b_1()
                                .border_color(c_border)
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(c_accent)
                                        .flex_shrink_0()
                                        .w(px(12.0))
                                        .child(icon),
                                )
                                .child(
                                    div()
                                        .flex_grow()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(9.0))
                                                        .text_color(c_secondary)
                                                        .child(label),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(8.0))
                                                        .text_color(c_dim)
                                                        .child(ts),
                                                ),
                                        )
                                        .when(detail_text.is_some(), |d| {
                                            d.child(
                                                div()
                                                    .text_size(px(9.0))
                                                    .text_color(c_muted)
                                                    .child(detail_text.unwrap_or_default()),
                                            )
                                        }),
                                ),
                        );
                    }
                }

                detail = detail.child(matches_section).child(history_section).child(
                    div().text_size(px(9.0)).text_color(c_dim).child(format!(
                        "{}: {}",
                        t.cases_created_label,
                        case.created_at.get(..10).unwrap_or(&case.created_at)
                    )),
                );

                detail.into_any_element()
            } else {
                div()
                    .flex_grow()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().text_sm().text_color(c_dim).child(t.cases_select_hint))
                    .into_any_element()
            }
        } else {
            div()
                .flex_grow()
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_sm().text_color(c_dim).child(t.cases_select_hint))
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(c_app)
            .child(left_panel)
            .child(right_panel)
    }
}
