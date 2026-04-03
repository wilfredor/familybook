use gpui::{IntoElement, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_person_edit_section(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let edit_mode = self.explorer.person_edit.mode;
        let edit_name_input = self.explorer.person_edit.input_name.clone();
        let edit_gender = self.explorer.person_edit.gender.clone();
        let edit_birth_date_input = self.explorer.person_edit.input_birth_date.clone();
        let edit_birth_place_input = self.explorer.person_edit.input_birth_place.clone();
        let edit_death_date_input = self.explorer.person_edit.input_death_date.clone();
        let edit_death_place_input = self.explorer.person_edit.input_death_place.clone();
        let edit_birth_date_validity = crate::gui::views::person_form::validate_date(
            self.explorer
                .person_edit
                .input_birth_date
                .read(cx)
                .content(),
        );
        let edit_death_date_validity = crate::gui::views::person_form::validate_date(
            self.explorer
                .person_edit
                .input_death_date
                .read(cx)
                .content(),
        );
        let edit_blocking = self.explorer.person_edit.validation.blocking.clone();
        let edit_warnings = self.explorer.person_edit.validation.warnings.clone();
        if edit_mode {
            div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.edit_person),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.name_label),
                        )
                        .child(edit_name_input),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.gender_label),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(
                                    div()
                                        .id("edit-gender-m")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .cursor_pointer()
                                        .border_color(if edit_gender == "M" {
                                            theme.tokens.colors.accent.default
                                        } else {
                                            theme.tokens.colors.border.default
                                        })
                                        .bg(if edit_gender == "M" {
                                            theme.tokens.colors.bg.selected
                                        } else {
                                            theme.tokens.colors.bg.panel
                                        })
                                        .text_color(if edit_gender == "M" {
                                            theme.tokens.colors.accent.default
                                        } else {
                                            theme.tokens.colors.text.muted
                                        })
                                        .child(t.male)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.explorer.person_edit.gender = "M".to_string();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("edit-gender-f")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .cursor_pointer()
                                        .border_color(if edit_gender == "F" {
                                            theme.tokens.colors.tech.code_inline
                                        } else {
                                            theme.tokens.colors.border.default
                                        })
                                        .bg(if edit_gender == "F" {
                                            theme.tokens.colors.bg.selected
                                        } else {
                                            theme.tokens.colors.bg.panel
                                        })
                                        .text_color(if edit_gender == "F" {
                                            theme.tokens.colors.tech.code_inline
                                        } else {
                                            theme.tokens.colors.text.muted
                                        })
                                        .child(t.female)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.explorer.person_edit.gender = "F".to_string();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("edit-gender-u")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .cursor_pointer()
                                        .border_color(
                                            if edit_gender == "U" || edit_gender.is_empty() {
                                                theme.tokens.colors.status.success
                                            } else {
                                                theme.tokens.colors.border.default
                                            },
                                        )
                                        .bg(if edit_gender == "U" || edit_gender.is_empty() {
                                            theme.tokens.colors.status.success.opacity(0.1)
                                        } else {
                                            theme.tokens.colors.bg.panel
                                        })
                                        .text_color(
                                            if edit_gender == "U" || edit_gender.is_empty() {
                                                theme.tokens.colors.status.success
                                            } else {
                                                theme.tokens.colors.text.muted
                                            },
                                        )
                                        .child(t.desc_label)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.explorer.person_edit.gender = "U".to_string();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.birth_date),
                                )
                                .child(edit_birth_date_input)
                                .child(date_hint_inline(edit_birth_date_validity)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.birth_place),
                                )
                                .child(edit_birth_place_input),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.death_date),
                                )
                                .child(edit_death_date_input)
                                .child(date_hint_inline(edit_death_date_validity)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.death_place),
                                )
                                .child(edit_death_place_input),
                        ),
                )
                // Inline validation messages
                .when(!edit_blocking.is_empty(), |d| {
                    edit_blocking.iter().fold(d, |d, msg| {
                        d.child(
                            div()
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.status.error.opacity(0.15))
                                .border_1()
                                .border_color(theme.tokens.colors.status.error.opacity(0.4))
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.status.error)
                                .child(format!("✗ {msg}")),
                        )
                    })
                })
                .when(!edit_warnings.is_empty(), |d| {
                    edit_warnings.iter().fold(d, |d, msg| {
                        d.child(
                            div()
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .child(format!("⚠ {msg}")),
                        )
                    })
                })
                .into_any_element()
        } else {
            div().into_any_element()
        }
    }
}

fn date_hint_inline(
    validity: crate::gui::views::person_form::DateValidity,
) -> impl gpui::IntoElement {
    use crate::gui::views::person_form::DateValidity;
    let (color, text) = match validity {
        DateValidity::Empty => (rgb(0x3E4451u32), ""),
        DateValidity::Valid => (rgb(0x98C379u32), "✓"),
        DateValidity::Partial => (rgb(0xE5C07Bu32), "⚠ Incompleta"),
        DateValidity::Invalid => (rgb(0xE06C75u32), "✗ Invalid format - Example: 15 MAR 1935"),
    };
    div().text_xs().text_color(color).child(text)
}
