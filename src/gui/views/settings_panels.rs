use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, View, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_db_panel(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let root_id = self.explorer.root_person_id.clone();
        let db_path = self.db_path.display().to_string();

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
                    .child(t.db_config),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(120.0))
                            .child(t.db_path_label),
                    )
                    .child(div().text_color(theme.tokens.colors.text.primary).child(db_path)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(120.0))
                            .child(t.tree_root_label),
                    )
                    .child(div().text_color(theme.tokens.colors.text.primary).child(root_id)),
            )

        .into_any_element()
    }

    pub(crate) fn render_settings_tree_panel(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let _settings_field_w = gpui::px(320.0);
        let settings_root_input = self.fs.settings_root_input.clone();
        let tree_loading = self.tree.tree_loading;
        let people_lookup_loading = self.explorer.people_lookup_loading;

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
                    .child(t.family_tree),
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
                            .child(t.pedigree_depth),
                    )
                    .child(
                        button(theme, "−", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("depth_minus")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.tree.pedigree_depth > 3 {
                                    this.tree.pedigree_depth -= 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .w(px(20.0))
                            .text_center()
                            .child(format!("{}", self.tree.pedigree_depth)),
                    )
                    .child(
                        button(theme, "+", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("depth_plus")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.tree.pedigree_depth < 10 {
                                    this.tree.pedigree_depth += 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                    cx.notify();
                                }
                            })),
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
                            .child("Root Person ID (persistent)"),
                    )
                    .child(settings_root_input.clone())
                    .child(
                        button(
                            theme,
                            if tree_loading {
                                t.applying_root
                            } else {
                                t.apply_root
                            },
                            ButtonVariant::Primary,
                            ControlSize::Sm,
                            tree_loading || people_lookup_loading,
                        )
                        .id("apply_root_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                                if this.tree.tree_loading || this.explorer.people_lookup_loading {
                                    return;
                                }
                                this.apply_root_from_settings(cx);
                            })),
                    ),
            )

        .into_any_element()
    }

    pub(crate) fn render_settings_appearance_panel(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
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
                                                .bg(if self.theme.mode == crate::gui::theme::ThemeMode::Dark {
                                                    theme.tokens.colors.bg.selected_inactive
                                                } else {
                                                    theme.tokens.colors.bg.panel
                                                })
                                                .text_color(if self.theme.mode == crate::gui::theme::ThemeMode::Dark {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.text.secondary
                                                })
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.theme_dark)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_theme_mode(crate::gui::theme::ThemeMode::Dark, cx);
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
                                                .bg(if self.theme.mode == crate::gui::theme::ThemeMode::Light {
                                                    theme.tokens.colors.bg.selected_inactive
                                                } else {
                                                    theme.tokens.colors.bg.panel
                                                })
                                                .text_color(if self.theme.mode == crate::gui::theme::ThemeMode::Light {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.text.secondary
                                                })
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.theme_light)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_theme_mode(crate::gui::theme::ThemeMode::Light, cx);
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
                                                .bg(if self.theme.mode == crate::gui::theme::ThemeMode::Win95 {
                                                    theme.tokens.colors.bg.selected_inactive
                                                } else {
                                                    theme.tokens.colors.bg.panel
                                                })
                                                .text_color(if self.theme.mode == crate::gui::theme::ThemeMode::Win95 {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.text.secondary
                                                })
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child(t.theme_win95)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_theme_mode(crate::gui::theme::ThemeMode::Win95, cx);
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

    pub(crate) fn render_settings_actions_panel(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let people_lookup_loading = self.explorer.people_lookup_loading;

        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(3.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_sm().text_color(theme.tokens.colors.text.secondary).child(t.section_actions))
            .child(
                button(
                    theme,
                    if people_lookup_loading {
                        "Reloading people..."
                    } else {
                        "Reload people list"
                    },
                    ButtonVariant::Secondary,
                    ControlSize::Sm,
                    people_lookup_loading,
                )
                .id("reload_people_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.explorer.people_lookup_loading {
                        return;
                    }
                    this.load_people_lookup_async(false, cx);
                    this.set_info("Reloading people list...");
                    cx.notify();
                })),
            )
            .child(
                button(
                    theme,
                    "Show database in Finder",
                    ButtonVariant::Secondary,
                    ControlSize::Sm,
                    false,
                )
                .id("open_db_finder_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(parent) = this.db_path.parent() {
                        let _ = open::that_detached(parent);
                    }
                    cx.notify();
                })),
            )
            .child(
                button(
                    theme,
                    "Go to Tree",
                    ButtonVariant::Primary,
                    ControlSize::Sm,
                    false,
                )
                .id("go_tree_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(AppMessage::NavigateTo(View::Tree), cx);
                })),
            )

        .into_any_element()
    }
}
