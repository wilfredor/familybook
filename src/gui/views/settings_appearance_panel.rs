use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_appearance_panel(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(3.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.appearance),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(150.0))
                            .child(t.app_theme),
                    )
                    .child(
                        div()
                            .w(px(220.0))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .id("theme_combo_trigger")
                                    .px_2()
                                    .py_1()
                                    .bg(theme.tokens.colors.bg.surface)
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.muted)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .flex()
                                    .justify_between()
                                    .items_center()
                                    .child(match self.theme.mode {
                                        crate::gui::theme::ThemeMode::Dark => t.theme_dark,
                                        crate::gui::theme::ThemeMode::Light => t.theme_light,
                                        crate::gui::theme::ThemeMode::Win95 => t.theme_win95,
                                    })
                                    .child("v")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.theme_combo_open = !this.theme_combo_open;
                                        cx.notify();
                                    })),
                            )
                            .when(self.theme_combo_open, |d| {
                                d.child(
                                    div()
                                        .bg(theme.tokens.colors.bg.panel_muted)
                                        .rounded(px(3.0))
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .id("theme_option_dark")
                                                .px_2()
                                                .py_1()
                                                .text_sm()
                                                .cursor_pointer()
                                                .bg(
                                                    if self.theme.mode
                                                        == crate::gui::theme::ThemeMode::Dark
                                                    {
                                                        theme.tokens.colors.bg.selected_inactive
                                                    } else {
                                                        theme.tokens.colors.bg.panel
                                                    },
                                                )
                                                .text_color(
                                                    if self.theme.mode
                                                        == crate::gui::theme::ThemeMode::Dark
                                                    {
                                                        theme.tokens.colors.text.primary
                                                    } else {
                                                        theme.tokens.colors.text.secondary
                                                    },
                                                )
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.theme_dark)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_theme_mode(
                                                        crate::gui::theme::ThemeMode::Dark,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("theme_option_light")
                                                .px_2()
                                                .py_1()
                                                .text_sm()
                                                .cursor_pointer()
                                                .bg(
                                                    if self.theme.mode
                                                        == crate::gui::theme::ThemeMode::Light
                                                    {
                                                        theme.tokens.colors.bg.selected_inactive
                                                    } else {
                                                        theme.tokens.colors.bg.panel
                                                    },
                                                )
                                                .text_color(
                                                    if self.theme.mode
                                                        == crate::gui::theme::ThemeMode::Light
                                                    {
                                                        theme.tokens.colors.text.primary
                                                    } else {
                                                        theme.tokens.colors.text.secondary
                                                    },
                                                )
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.theme_light)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_theme_mode(
                                                        crate::gui::theme::ThemeMode::Light,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("theme_option_win95")
                                                .px_2()
                                                .py_1()
                                                .text_sm()
                                                .cursor_pointer()
                                                .bg(
                                                    if self.theme.mode
                                                        == crate::gui::theme::ThemeMode::Win95
                                                    {
                                                        theme.tokens.colors.bg.selected_inactive
                                                    } else {
                                                        theme.tokens.colors.bg.panel
                                                    },
                                                )
                                                .text_color(
                                                    if self.theme.mode
                                                        == crate::gui::theme::ThemeMode::Win95
                                                    {
                                                        theme.tokens.colors.text.primary
                                                    } else {
                                                        theme.tokens.colors.text.secondary
                                                    },
                                                )
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.theme_win95)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_theme_mode(
                                                        crate::gui::theme::ThemeMode::Win95,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(150.0))
                            .child(t.language_label),
                    )
                    .child(
                        div()
                            .w(px(220.0))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .id("lang_combo_trigger")
                                    .px_2()
                                    .py_1()
                                    .bg(theme.tokens.colors.bg.surface)
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.muted)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .flex()
                                    .justify_between()
                                    .items_center()
                                    .child(match self.lang {
                                        i18n::Lang::Es => t.language_es,
                                        i18n::Lang::En => t.language_en,
                                    })
                                    .child("v")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lang_combo_open = !this.lang_combo_open;
                                        cx.notify();
                                    })),
                            )
                            .when(self.lang_combo_open, |d| {
                                d.child(
                                    div()
                                        .bg(theme.tokens.colors.bg.panel_muted)
                                        .rounded(px(3.0))
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .id("lang_option_es")
                                                .px_2()
                                                .py_1()
                                                .text_sm()
                                                .cursor_pointer()
                                                .bg(if self.lang == i18n::Lang::Es {
                                                    theme.tokens.colors.bg.selected_inactive
                                                } else {
                                                    theme.tokens.colors.bg.panel
                                                })
                                                .text_color(if self.lang == i18n::Lang::Es {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.text.secondary
                                                })
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.language_es)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_lang(i18n::Lang::Es, cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("lang_option_en")
                                                .px_2()
                                                .py_1()
                                                .text_sm()
                                                .cursor_pointer()
                                                .bg(if self.lang == i18n::Lang::En {
                                                    theme.tokens.colors.bg.selected_inactive
                                                } else {
                                                    theme.tokens.colors.bg.panel
                                                })
                                                .text_color(if self.lang == i18n::Lang::En {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.text.secondary
                                                })
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.language_en)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_lang(i18n::Lang::En, cx);
                                                })),
                                        ),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}
