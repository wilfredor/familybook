/// Pure render helper functions for the person-form modal.
/// Each function builds one visual section and accepts only the data it needs.
use gpui::{AnyElement, Entity, FontWeight, IntoElement, Window, div, prelude::*, px};

use crate::gui::GpuiRoot;
use crate::gui::theme::AppTheme;
use crate::gui::views::person_form_logic::date_hint_row;
use crate::gui::views::person_form_types::DateValidity;

// ---------------------------------------------------------------------------
// Living toggle row
// ---------------------------------------------------------------------------

pub(crate) fn render_living_row(
    theme: &AppTheme,
    living: bool,
    root: &Entity<GpuiRoot>,
    window: &mut Window,
) -> AnyElement {
    use crate::gui::ui::forms::radio;

    if theme.mode == crate::gui::theme::ThemeMode::Win95 {
        // Win95: two radio buttons — "Living person" / "Deceased person"
        return div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                radio(theme, living, "Living person")
                    .id("pf-living-yes")
                    .cursor_pointer()
                    .on_click(window.listener_for(root, |this, _, _, cx| {
                        if let Some(s) = &mut this.explorer.person_form {
                            s.living = true;
                            s.death_open = false;
                        }
                        cx.notify();
                    })),
            )
            .child(
                radio(theme, !living, "Deceased person")
                    .id("pf-living-no")
                    .cursor_pointer()
                    .on_click(window.listener_for(root, |this, _, _, cx| {
                        if let Some(s) = &mut this.explorer.person_form {
                            s.living = false;
                        }
                        cx.notify();
                    })),
            )
            .into_any_element();
    }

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
                .on_click(window.listener_for(root, |this, _, _, cx| {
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
    root: &Entity<GpuiRoot>,
    window: &mut Window,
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
                .on_click(window.listener_for(root, |this, _, _, cx| {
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
    root: &Entity<GpuiRoot>,
    window: &mut Window,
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
                    .on_click(window.listener_for(root, |this, _, _, cx| {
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
