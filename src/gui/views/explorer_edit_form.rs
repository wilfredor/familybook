use gpui::{IntoElement, MouseButton, div, prelude::*, rgb};

use crate::gui::{GpuiRoot, i18n, messages::ExplorerMsg};

impl GpuiRoot {
    pub(crate) fn render_person_edit_section(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let edit_mode = self.explorer.person_edit.mode;
        let edit_name_input = self.explorer.person_edit.input_name.clone();
        let edit_given_name_input = self.explorer.person_edit.input_given_name.clone();
        let edit_surname_input = self.explorer.person_edit.input_surname.clone();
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
        let birth_query = self
            .explorer
            .person_edit
            .input_birth_place
            .read(cx)
            .content()
            .to_string();
        let death_query = self
            .explorer
            .person_edit
            .input_death_place
            .read(cx)
            .content()
            .to_string();
        let birth_suggestions = self.explorer.places_birth_suggestions.clone();
        let death_suggestions = self.explorer.places_death_suggestions.clone();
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
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("Nombre(s)"),
                                )
                                .child(edit_given_name_input),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("Apellido(s)"),
                                )
                                .child(edit_surname_input),
                        ),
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
                        .child({
                            let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
                            if is_win95 {
                                use crate::gui::ui::forms::radio;
                                let radio_m = radio(theme, edit_gender == "M", t.male)
                                    .id("edit-gender-m")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.person_edit.gender = "M".to_string();
                                        cx.notify();
                                    }));
                                let radio_f = radio(theme, edit_gender == "F", t.female)
                                    .id("edit-gender-f")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.person_edit.gender = "F".to_string();
                                        cx.notify();
                                    }));
                                let radio_u = radio(theme, edit_gender == "U" || edit_gender.is_empty(), t.gender_unknown)
                                    .id("edit-gender-u")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.person_edit.gender = "U".to_string();
                                        cx.notify();
                                    }));
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(radio_m)
                                    .child(radio_f)
                                    .child(radio_u)
                            } else {
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("edit-gender-m")
                                            .px_2()
                                            .py_0p5()
                                            .border_1()
                                            .rounded(theme.corner(4.0))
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
                                            .rounded(theme.corner(4.0))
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
                                            .rounded(theme.corner(4.0))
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
                                    )
                            }
                        }),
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
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .child(div().flex_1().child(edit_birth_place_input))
                                        .child(
                                            div()
                                                .id("places-search-birth")
                                                .px_1()
                                                .py_0p5()
                                                .border_1()
                                                .border_color(theme.tokens.colors.border.default)
                                                .text_xs()
                                                .cursor_pointer()
                                                .text_color(theme.tokens.colors.text.muted)
                                                .child("🔍")
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.handle_message(
                                                            ExplorerMsg::PlacesSearchBirth(
                                                                birth_query.clone(),
                                                            ),
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        ),
                                )
                                .when(!birth_suggestions.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .border_1()
                                            .border_color(theme.tokens.colors.border.default)
                                            .bg(theme.tokens.colors.bg.app)
                                            .children(birth_suggestions.iter().enumerate().map(
                                                |(i, place)| {
                                                    let text = place.display_path.clone();
                                                    let text2 = text.clone();
                                                    div()
                                                        .id(("places-birth-item", i))
                                                        .px_2()
                                                        .py_0p5()
                                                        .text_xs()
                                                        .cursor_pointer()
                                                        .text_color(
                                                            theme.tokens.colors.text.primary,
                                                        )
                                                        .hover(|s| {
                                                            s.bg(theme.tokens.colors.bg.selected)
                                                        })
                                                        .child(text2)
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.handle_message(
                                                                    ExplorerMsg::PlacesSelectBirth(
                                                                        text.clone(),
                                                                    ),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                },
                                            )),
                                    )
                                }),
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
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .child(div().flex_1().child(edit_death_place_input))
                                        .child(
                                            div()
                                                .id("places-search-death")
                                                .px_1()
                                                .py_0p5()
                                                .border_1()
                                                .border_color(theme.tokens.colors.border.default)
                                                .text_xs()
                                                .cursor_pointer()
                                                .text_color(theme.tokens.colors.text.muted)
                                                .child("🔍")
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.handle_message(
                                                            ExplorerMsg::PlacesSearchDeath(
                                                                death_query.clone(),
                                                            ),
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        ),
                                )
                                .when(!death_suggestions.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .border_1()
                                            .border_color(theme.tokens.colors.border.default)
                                            .bg(theme.tokens.colors.bg.app)
                                            .children(death_suggestions.iter().enumerate().map(
                                                |(i, place)| {
                                                    let text = place.display_path.clone();
                                                    let text2 = text.clone();
                                                    div()
                                                        .id(("places-death-item", i))
                                                        .px_2()
                                                        .py_0p5()
                                                        .text_xs()
                                                        .cursor_pointer()
                                                        .text_color(
                                                            theme.tokens.colors.text.primary,
                                                        )
                                                        .hover(|s| {
                                                            s.bg(theme.tokens.colors.bg.selected)
                                                        })
                                                        .child(text2)
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.handle_message(
                                                                    ExplorerMsg::PlacesSelectDeath(
                                                                        text.clone(),
                                                                    ),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                },
                                            )),
                                    )
                                }),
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
                                .rounded(theme.corner(4.0))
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
                                .rounded(theme.corner(4.0))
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
