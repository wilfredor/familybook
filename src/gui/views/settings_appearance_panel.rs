use gpui::{Entity, IntoElement, Window, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::ui::forms::toggle;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_appearance_panel(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let t = i18n::t(self.lang);
        let section_hit = self.settings_matches_query(query, &[t.appearance]);
        let show_theme = section_hit
            || self.settings_matches_query(query, &[t.app_theme, t.settings_app_theme_desc]);
        let show_language = section_hit
            || self.settings_matches_query(query, &[t.language_label, t.settings_language_desc]);
        let show_reduce = section_hit
            || self.settings_matches_query(
                query,
                &[t.settings_reduce_effects, t.settings_reduce_effects_desc],
            );

        if !show_theme && !show_language && !show_reduce {
            return None;
        }

        let render_trigger = |id: &'static str, label: &'static str, open: bool| {
            div()
                .id(id)
                .w(px(220.0))
                .h(theme.control_sm())
                .px_2()
                .rounded(theme.corner(6.0))
                .border_1()
                .border_color(if open {
                    theme.tokens.colors.border.selected
                } else {
                    theme.tokens.colors.border.muted
                })
                .bg(theme.tokens.colors.bg.surface)
                .text_xs()
                .text_color(theme.tokens.colors.text.primary)
                .cursor_pointer()
                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                .flex()
                .justify_between()
                .items_center()
                .child(label)
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child("⌄"),
                )
        };

        let theme_control = div().flex().justify_end().child(
            div()
                .w(px(220.0))
                .flex()
                .flex_col()
                .gap_1()
                .relative() // anchor for absolute dropdown
                .child(
                    render_trigger(
                        "theme_combo_trigger",
                        match self.theme.mode {
                            crate::gui::theme::ThemeMode::Dark => t.theme_dark,
                            crate::gui::theme::ThemeMode::Light => t.theme_light,
                            crate::gui::theme::ThemeMode::Win95 => t.theme_win95,
                        },
                        self.layout.theme_combo_open,
                    )
                    .on_click(window.listener_for(root, |this, _, _, cx| {
                        this.layout.lang_combo_open = false;
                        this.layout.theme_combo_open = !this.layout.theme_combo_open;
                        cx.notify();
                    })),
                )
                .when(self.layout.theme_combo_open, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(24.0)) // float below trigger, no layout push
                            .left_0()
                            .w_full()
                            .child(
                                div()
                                    .bg(theme.tokens.colors.bg.elevated)
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.strong)
                                    .rounded(theme.corner(6.0))
                                    .when(!reduce_fx, |d| d.shadow_md())
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id("theme_option_dark")
                                            .px_2()
                                            .h(theme.control_sm())
                                            .text_xs()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .bg(
                                                if self.theme.mode
                                                    == crate::gui::theme::ThemeMode::Dark
                                                {
                                                    theme.tokens.colors.bg.selected.opacity(0.44)
                                                } else {
                                                    theme.tokens.colors.bg.elevated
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
                                            .child(
                                                if self.theme.mode
                                                    == crate::gui::theme::ThemeMode::Dark
                                                {
                                                    "✓"
                                                } else {
                                                    ""
                                                },
                                            )
                                            .on_click(window.listener_for(
                                                root,
                                                |this, _, _, cx| {
                                                    this.set_theme_mode(
                                                        crate::gui::theme::ThemeMode::Dark,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("theme_option_light")
                                            .px_2()
                                            .h(theme.control_sm())
                                            .text_xs()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .bg(
                                                if self.theme.mode
                                                    == crate::gui::theme::ThemeMode::Light
                                                {
                                                    theme.tokens.colors.bg.selected.opacity(0.44)
                                                } else {
                                                    theme.tokens.colors.bg.elevated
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
                                            .child(
                                                if self.theme.mode
                                                    == crate::gui::theme::ThemeMode::Light
                                                {
                                                    "✓"
                                                } else {
                                                    ""
                                                },
                                            )
                                            .on_click(window.listener_for(
                                                root,
                                                |this, _, _, cx| {
                                                    this.set_theme_mode(
                                                        crate::gui::theme::ThemeMode::Light,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("theme_option_win95")
                                            .px_2()
                                            .h(theme.control_sm())
                                            .text_xs()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .bg(
                                                if self.theme.mode
                                                    == crate::gui::theme::ThemeMode::Win95
                                                {
                                                    theme.tokens.colors.bg.selected.opacity(0.44)
                                                } else {
                                                    theme.tokens.colors.bg.elevated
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
                                            .child(
                                                if self.theme.mode
                                                    == crate::gui::theme::ThemeMode::Win95
                                                {
                                                    "✓"
                                                } else {
                                                    ""
                                                },
                                            )
                                            .on_click(window.listener_for(
                                                root,
                                                |this, _, _, cx| {
                                                    this.set_theme_mode(
                                                        crate::gui::theme::ThemeMode::Win95,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                },
                                            )),
                                    ),
                            ),
                    ) // close .child( of absolute wrapper
                }),
        );

        let lang_control = div().flex().justify_end().child(
            div()
                .w(px(220.0))
                .flex()
                .flex_col()
                .gap_1()
                .relative() // anchor for absolute dropdown
                .child(
                    render_trigger(
                        "lang_combo_trigger",
                        match self.lang {
                            i18n::Lang::Es => t.language_es,
                            i18n::Lang::En => t.language_en,
                        },
                        self.layout.lang_combo_open,
                    )
                    .on_click(window.listener_for(root, |this, _, _, cx| {
                        this.layout.theme_combo_open = false;
                        this.layout.lang_combo_open = !this.layout.lang_combo_open;
                        cx.notify();
                    })),
                )
                .when(self.layout.lang_combo_open, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(24.0)) // float below trigger, no layout push
                            .left_0()
                            .w_full()
                            .child(
                                div()
                                    .bg(theme.tokens.colors.bg.elevated)
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.strong)
                                    .rounded(theme.corner(6.0))
                                    .when(!reduce_fx, |d| d.shadow_md())
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id("lang_option_es")
                                            .px_2()
                                            .h(theme.control_sm())
                                            .text_xs()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .bg(if self.lang == i18n::Lang::Es {
                                                theme.tokens.colors.bg.selected.opacity(0.44)
                                            } else {
                                                theme.tokens.colors.bg.elevated
                                            })
                                            .text_color(if self.lang == i18n::Lang::Es {
                                                theme.tokens.colors.text.primary
                                            } else {
                                                theme.tokens.colors.text.secondary
                                            })
                                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            .child(t.language_es)
                                            .child(if self.lang == i18n::Lang::Es {
                                                "✓"
                                            } else {
                                                ""
                                            })
                                            .on_click(window.listener_for(
                                                root,
                                                |this, _, _, cx| {
                                                    this.set_lang(i18n::Lang::Es, cx);
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("lang_option_en")
                                            .px_2()
                                            .h(theme.control_sm())
                                            .text_xs()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .bg(if self.lang == i18n::Lang::En {
                                                theme.tokens.colors.bg.selected.opacity(0.44)
                                            } else {
                                                theme.tokens.colors.bg.elevated
                                            })
                                            .text_color(if self.lang == i18n::Lang::En {
                                                theme.tokens.colors.text.primary
                                            } else {
                                                theme.tokens.colors.text.secondary
                                            })
                                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            .child(t.language_en)
                                            .child(if self.lang == i18n::Lang::En {
                                                "✓"
                                            } else {
                                                ""
                                            })
                                            .on_click(window.listener_for(
                                                root,
                                                |this, _, _, cx| {
                                                    this.set_lang(i18n::Lang::En, cx);
                                                },
                                            )),
                                    ),
                            ),
                    ) // close .child( of absolute wrapper
                }),
        );

        let mut section = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_section_header(t.appearance));

        if show_theme {
            section = section.child(self.render_settings_row(
                t.app_theme,
                t.settings_app_theme_desc,
                theme_control.into_any_element(),
                show_language,
            ));
        }

        if show_language {
            section = section.child(self.render_settings_row(
                t.language_label,
                t.settings_language_desc,
                lang_control.into_any_element(),
                show_reduce,
            ));
        }

        if show_reduce {
            let reduce_on = reduce_fx;
            let reduce_toggle = div().flex().justify_end().child(
                div()
                    .cursor_pointer()
                    .id("reduce_effects_toggle")
                    .on_click(window.listener_for(root, move |this, _, _, cx| {
                        this.handle_message(AppMessage::ToggleReduceEffects, cx);
                    }))
                    .child(toggle(&self.theme, reduce_on, None)),
            );
            section = section.child(self.render_settings_row(
                t.settings_reduce_effects,
                t.settings_reduce_effects_desc,
                reduce_toggle.into_any_element(),
                false,
            ));
        }

        Some(section.into_any_element())
    }
}
