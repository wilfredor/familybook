/// Pure render helper functions for the person-form modal.
/// Each function builds one visual section and accepts only the data it needs.
use gpui::{AnyElement, Context, FontWeight, IntoElement, Styled, div, prelude::*, px};

use crate::gui::GpuiRoot;
use crate::gui::theme::AppTheme;
use crate::gui::views::person_form_logic::date_hint_row;
use crate::gui::views::person_form_types::{DateValidity, DupSearchState, FormSaveState};
use crate::gui::ZED_MONO_FONT;

// ---------------------------------------------------------------------------
// Living toggle row
// ---------------------------------------------------------------------------

pub(crate) fn render_living_row(
    theme: &AppTheme,
    living: bool,
    cx: &mut Context<GpuiRoot>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .id("pf-living-toggle")
                .w(px(32.0))
                .h(px(16.0))
                .rounded_full()
                .cursor_pointer()
                .bg(if living {
                    theme.tokens.colors.status.success
                } else {
                    theme.tokens.colors.border.default
                })
                .flex()
                .items_center()
                .px(px(2.0))
                .child(
                    div()
                        .size(px(12.0))
                        .rounded_full()
                        .bg(theme.tokens.colors.bg.elevated)
                        .when(living, |d| d.ml_auto()),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(s) = &mut this.explorer.person_form {
                        s.living = !s.living;
                        if s.living {
                            s.death_open = false;
                        }
                    }
                    cx.notify();
                })),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.primary)
                .child(if living {
                    "Living person"
                } else {
                    "Deceased person"
                }),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Birth section
// ---------------------------------------------------------------------------

pub(crate) fn render_birth_section(
    theme: &AppTheme,
    birth_date_input: AnyElement,
    birth_place_input: AnyElement,
    birth_date_validity: DateValidity,
    birth_open: bool,
    birth_label: &'static str,
    cx: &mut Context<GpuiRoot>,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(
            div()
                .id("pf-birth-toggle")
                .flex()
                .items_center()
                .cursor_pointer()
                .py_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if birth_open {
                    theme.tokens.colors.text.primary
                } else {
                    theme.tokens.colors.text.muted
                })
                .child(if birth_open {
                    format!("▾ {}", birth_label.to_uppercase())
                } else {
                    format!("▸ {}", birth_label.to_uppercase())
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(s) = &mut this.explorer.person_form {
                        s.birth_open = !s.birth_open;
                    }
                    cx.notify();
                })),
        )
        .when(birth_open, move |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(birth_date_input)
                            .child(date_hint_row(birth_date_validity)),
                    )
                    .child(birth_place_input),
            )
        })
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Death section
// ---------------------------------------------------------------------------

pub(crate) fn render_death_section(
    theme: &AppTheme,
    death_date_input: AnyElement,
    death_place_input: AnyElement,
    death_date_validity: DateValidity,
    death_open: bool,
    living: bool,
    death_label: &'static str,
    cx: &mut Context<GpuiRoot>,
) -> AnyElement {
    if !living {
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("pf-death-toggle")
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .py_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if death_open {
                        theme.tokens.colors.text.primary
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child(if death_open {
                        format!("▾ {}", death_label.to_uppercase())
                    } else {
                        format!("▸ {}", death_label.to_uppercase())
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = &mut this.explorer.person_form {
                            s.death_open = !s.death_open;
                        }
                        cx.notify();
                    })),
            )
            .when(death_open, move |d| {
                d.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(death_date_input)
                                .child(date_hint_row(death_date_validity)),
                        )
                        .child(death_place_input),
                )
            })
            .into_any_element()
    } else {
        div().into_any_element()
    }
}

// ---------------------------------------------------------------------------
// Duplicates section
// ---------------------------------------------------------------------------

pub(crate) fn render_dup_section(
    theme: &AppTheme,
    dup_state: &DupSearchState,
    override_ids: Vec<String>,
    not_dup_label: &'static str,
    possible_dups_label: &'static str,
    cx: &mut Context<GpuiRoot>,
) -> AnyElement {
    match dup_state {
        DupSearchState::Idle => div().into_any_element(),
        DupSearchState::Error(msg) => {
            let msg = msg.clone();
            div()
                .mt_2()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.status.error.opacity(0.15))
                .border_1()
                .border_color(theme.tokens.colors.status.error.opacity(0.4))
                .rounded(px(4.0))
                .text_xs()
                .text_color(theme.tokens.colors.status.error)
                .child(format!("Search error: {msg}"))
                .into_any_element()
        }
        DupSearchState::Done(candidates) if candidates.is_empty() => div().into_any_element(),
        DupSearchState::Done(candidates) => {
            let candidates = candidates.clone();
            let override_ids_clone = override_ids.clone();

            let mut dup_col = div().mt_2().flex().flex_col().gap_1().child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.status.warning)
                    .child(format!("{} {}", candidates.len(), possible_dups_label)),
            );

            for (idx, candidate) in candidates.iter().enumerate() {
                let pid = candidate.person_id.clone();
                let label = format!(
                    "{} ({}) — {:.0}%",
                    candidate.full_name,
                    candidate.birth_display.as_deref().unwrap_or("?"),
                    candidate.score * 100.0
                );
                let is_overridden = override_ids_clone.contains(&pid);
                let blocks = candidate.confidence.blocks_save() && !is_overridden;
                let pid_for_btn = pid.clone();
                let row_id = format!("pf-dup-{idx}");
                let btn_id = format!("pf-dup-btn-{idx}");

                let row_bg = if blocks {
                    theme.tokens.colors.status.error.opacity(0.15)
                } else {
                    theme.tokens.colors.status.warning.opacity(0.1)
                };
                let row_border = if blocks {
                    theme.tokens.colors.status.error.opacity(0.4)
                } else {
                    theme.tokens.colors.border.default
                };

                let mut row = div()
                    .id(gpui::SharedString::from(row_id))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .bg(row_bg)
                    .border_1()
                    .border_color(row_border)
                    .rounded(px(4.0))
                    .child(
                        div()
                            .flex_grow()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(label),
                    );

                if !is_overridden {
                    row = row.child(
                        div()
                            .id(gpui::SharedString::from(btn_id))
                            .px_2()
                            .py_0p5()
                            .border_1()
                            .rounded(px(4.0))
                            .text_xs()
                            .cursor_pointer()
                            .border_color(theme.tokens.colors.border.default)
                            .text_color(theme.tokens.colors.status.success)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(not_dup_label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(s) = &mut this.explorer.person_form {
                                    s.override_dup_ids.push(pid_for_btn.clone());
                                }
                                cx.notify();
                            })),
                    );
                }

                dup_col = dup_col.child(row);
            }

            dup_col.into_any_element()
        }
    }
}

// ---------------------------------------------------------------------------
// Save feedback
// ---------------------------------------------------------------------------

pub(crate) fn render_save_feedback(theme: &AppTheme, save_state: &FormSaveState) -> AnyElement {
    match save_state {
        FormSaveState::Idle | FormSaveState::Saving => div().into_any_element(),
        FormSaveState::Error(msg) => {
            let msg = msg.clone();
            div()
                .mt_2()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.status.error.opacity(0.15))
                .border_1()
                .border_color(theme.tokens.colors.status.error.opacity(0.4))
                .rounded(px(4.0))
                .text_xs()
                .text_color(theme.tokens.colors.status.error)
                .child(format!("Error: {msg}"))
                .into_any_element()
        }
        FormSaveState::Success { person_id } => {
            let pid = person_id.clone();
            div()
                .mt_2()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.status.success.opacity(0.1))
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(px(4.0))
                .text_xs()
                .font_family(ZED_MONO_FONT)
                .text_color(theme.tokens.colors.status.success)
                .child(format!("✓ Person created: {pid}"))
                .into_any_element()
        }
    }
}

// ---------------------------------------------------------------------------
// Footer
// ---------------------------------------------------------------------------

pub(crate) fn render_form_footer(
    theme: &AppTheme,
    is_saving: bool,
    save_success: bool,
    save_label: &'static str,
    saving_label: &'static str,
    cx: &mut Context<GpuiRoot>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .id("pf-cancel")
                .px_3()
                .py_1()
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(px(4.0))
                .text_xs()
                .cursor_pointer()
                .bg(theme.tokens.colors.bg.panel)
                .text_color(theme.tokens.colors.text.primary)
                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                .child(if save_success { "Close" } else { "Cancel" })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_person_form(cx);
                })),
        )
        .child(
            div()
                .flex()
                .gap_1()
                .when(!save_success && !is_saving, |d| {
                    d.child(
                        div()
                            .id("pf-search-dup")
                            .px_3()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .cursor_pointer()
                            .bg(theme.tokens.colors.bg.panel)
                            .text_color(theme.tokens.colors.status.warning)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child("Find duplicates")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.person_form_search_duplicates(cx);
                            })),
                    )
                })
                .when(!save_success, |d| {
                    d.child(
                        div()
                            .id("pf-save")
                            .px_3()
                            .py_1()
                            .border_1()
                            .rounded(px(4.0))
                            .text_xs()
                            .cursor_pointer()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(if is_saving {
                                theme.tokens.colors.bg.surface
                            } else {
                                theme.tokens.colors.bg.selected
                            })
                            .text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                            .child(if is_saving { saving_label } else { save_label })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.person_form_save(cx);
                            })),
                    )
                }),
        )
        .into_any_element()
}
