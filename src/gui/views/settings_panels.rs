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

    pub(crate) fn render_settings_fs_panel(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let _settings_field_w = gpui::px(320.0);
        let fs_config_path = self.fs.fs_config_path.display().to_string();
        let fs_connected = self.fs.fs_connected;
        let fs_auth_in_progress = self.fs.fs_auth_in_progress;
        let fs_auth_pending = self.fs.fs_pending_auth.is_some();
        let t_borrow = i18n::t(self.lang);
        let fs_status_text = if fs_auth_in_progress {
            t_borrow.fs_connecting.to_string()
        } else if fs_auth_pending {
            t_borrow.fs_waiting_callback.to_string()
        } else if fs_connected {
            format!("{}{}", t_borrow.fs_connected_prefix,
                self.fs.fs_username.as_deref().map(|n| format!(" ({n})")).unwrap_or_default())
        } else {
            t_borrow.fs_inactive.to_string()
        };
        let fs_status_bg = if fs_auth_in_progress {
            theme.tokens.colors.status.warning.opacity(0.2)
        } else if fs_auth_pending {
            theme.tokens.colors.status.info.opacity(0.2)
        } else if fs_connected {
            theme.tokens.colors.status.success.opacity(0.2)
        } else {
            theme.tokens.colors.bg.selected_inactive
        };
        let fs_status_fg = if fs_auth_in_progress {
            theme.tokens.colors.status.warning
        } else if fs_auth_pending {
            theme.tokens.colors.status.info
        } else if fs_connected {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.text.disabled
        };
        let fs_client_input = self.fs.fs_input_client_id.clone();
        let fs_authorization_input = self.fs.fs_input_authorization_url.clone();
        let fs_token_input = self.fs.fs_input_token_url.clone();
        let fs_redirect_input = self.fs.fs_input_redirect_uri.clone();
        let fs_callback_input = self.fs.fs_input_callback_url.clone();

        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(3.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.fs_integration),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Optional. You can also import from GEDCOM or from a backup in the Data section."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .bg(fs_status_bg)
                            .text_xs()
                            .text_color(fs_status_fg)
                            .child(fs_status_text),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Config: {fs_config_path}")),
                    ),
            )
            .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child("Client ID"))
            .child(fs_client_input.clone())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Authorization URL"),
            )
            .child(fs_authorization_input.clone())
            .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child("Token URL"))
            .child(fs_token_input.clone())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Redirect URI"),
            )
            .child(fs_redirect_input.clone())
            .when(fs_auth_pending, |section| {
                section
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Callback manual"),
                    )
                    .child(fs_callback_input.clone())
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(
                                "Paste the final browser URL or only the query with code and state; if the browser shows an error after redirecting, still copy the URL from the address bar.",
                            ),
                    )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button(
                            theme,
                            "Reload",
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            false,
                        )
                        .id("fs_reload_config_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.fs.fs_config_loaded = false;
                            this.load_fs_settings_if_needed(cx);
                        })),
                    )
                    .child(
                        button(
                            theme,
                            "Save settings",
                            ButtonVariant::Primary,
                            ControlSize::Sm,
                            false,
                        )
                        .id("fs_save_config_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Err(err) = this.save_fs_settings(cx) {
                                this.set_error(format!(
                                    "save FamilySearch config: {err:#}"
                                ));
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        button(
                            theme,
                            if fs_auth_in_progress {
                                t.fs_connecting
                            } else if fs_auth_pending {
                                t.fs_waiting_callback
                            } else {
                                t.fs_connect
                            },
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            fs_connected || fs_auth_in_progress || fs_auth_pending,
                        )
                        .id("fs_connect_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.fs.fs_connected || this.fs.fs_auth_in_progress || this.fs.fs_pending_auth.is_some() {
                                return;
                            }
                            if let Err(err) = this.start_fs_auth(cx) {
                                this.set_error(format!(
                                    "iniciar oauth familysearch: {err:#}"
                                ));
                            }
                            cx.notify();
                        })),
                    )
                    .when(fs_auth_pending, |row| {
                        row.child(
                            button(
                                theme,
                                if fs_auth_in_progress {
                                    "Procesando callback..."
                                } else {
                                    "Complete authentication"
                                },
                                ButtonVariant::Primary,
                                ControlSize::Sm,
                                fs_auth_in_progress,
                            )
                            .id("fs_complete_auth_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.fs.fs_auth_in_progress || this.fs.fs_pending_auth.is_none() {
                                    return;
                                }
                                if let Err(err) = this.complete_fs_auth_from_callback(cx) {
                                    this.set_error(format!(
                                        "completar oauth familysearch: {err:#}"
                                    ));
                                }
                                cx.notify();
                            })),
                        )
                        .child(
                            button(
                                theme,
                                "Cancel auth",
                                ButtonVariant::Subtle,
                                ControlSize::Sm,
                                fs_auth_in_progress,
                            )
                            .id("fs_cancel_auth_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.fs.fs_auth_in_progress || this.fs.fs_pending_auth.is_none() {
                                    return;
                                }
                                this.cancel_fs_auth(cx);
                                cx.notify();
                            })),
                        )
                    })
                    .child(
                        button(
                            theme,
                            t.fs_disconnect,
                            ButtonVariant::Danger,
                            ControlSize::Sm,
                            !fs_connected || fs_auth_in_progress || fs_auth_pending,
                        )
                        .id("fs_disconnect_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.fs.fs_connected || this.fs.fs_auth_in_progress || this.fs.fs_pending_auth.is_some() {
                                return;
                            }
                            if let Err(err) = this.disconnect_familysearch(cx) {
                                this.set_error(format!(
                                    "desconectar familysearch: {err:#}"
                                ));
                            }
                            cx.notify();
                        })),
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
