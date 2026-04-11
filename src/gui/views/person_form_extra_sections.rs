/// Pure render helper functions for the person-form modal (extra sections).
/// Contains: render_dup_section, render_save_feedback, render_form_footer.
use gpui::{AnyElement, Entity, FontWeight, IntoElement, Window, div, prelude::*};

use crate::gui::GpuiRoot;
use crate::gui::ZED_MONO_FONT;
use crate::gui::theme::AppTheme;
use crate::gui::views::person_form_types::{DupSearchState, FormSaveState};

// ---------------------------------------------------------------------------
// Duplicates section
// ---------------------------------------------------------------------------

pub(crate) fn render_dup_section(
    theme: &AppTheme,
    dup_state: &DupSearchState,
    override_ids: Vec<String>,
    not_dup_label: &'static str,
    possible_dups_label: &'static str,
    root: &Entity<GpuiRoot>,
    window: &mut Window,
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
                .rounded(theme.corner(4.0))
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
                    .rounded(theme.corner(4.0))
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
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .cursor_pointer()
                            .border_color(theme.tokens.colors.border.default)
                            .text_color(theme.tokens.colors.status.success)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(not_dup_label)
                            .on_click(window.listener_for(root, move |this, _, _, cx| {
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
                .rounded(theme.corner(4.0))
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
                .rounded(theme.corner(4.0))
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
    find_dups_label: &'static str,
    root: &Entity<GpuiRoot>,
    window: &mut Window,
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
                .rounded(theme.corner(4.0))
                .text_xs()
                .cursor_pointer()
                .bg(theme.tokens.colors.bg.panel)
                .text_color(theme.tokens.colors.text.primary)
                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                .child(if save_success { "Close" } else { "Cancel" })
                .on_click(window.listener_for(root, |this, _, window, cx| {
                    this.close_person_form(cx);
                    window.remove_window();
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
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .cursor_pointer()
                            .bg(theme.tokens.colors.bg.panel)
                            .text_color(theme.tokens.colors.status.warning)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(find_dups_label)
                            .on_click(window.listener_for(root, |this, _, _, cx| {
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
                            .rounded(theme.corner(4.0))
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
                            .on_click(window.listener_for(root, |this, _, _, cx| {
                                this.person_form_save(cx);
                            })),
                    )
                }),
        )
        .into_any_element()
}
