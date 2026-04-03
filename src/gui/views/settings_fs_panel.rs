use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_fs_panel(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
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
            format!(
                "{}{}",
                t_borrow.fs_connected_prefix,
                self.fs
                    .fs_username
                    .as_deref()
                    .map(|n| format!(" ({n})"))
                    .unwrap_or_default()
            )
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
                            .child(t.fs_optional_hint),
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
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.fs_client_id),
            )
            .child(fs_client_input.clone())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.fs_auth_url),
            )
            .child(fs_authorization_input.clone())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.fs_token_url),
            )
            .child(fs_token_input.clone())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.fs_redirect_uri),
            )
            .child(fs_redirect_input.clone())
            .when(fs_auth_pending, |section| {
                section
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.fs_callback_manual),
                    )
                    .child(fs_callback_input.clone())
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.fs_callback_hint),
                    )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button(
                            theme,
                            t.fs_reload,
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
                            t.fs_save_settings,
                            ButtonVariant::Primary,
                            ControlSize::Sm,
                            false,
                        )
                        .id("fs_save_config_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Err(err) = this.save_fs_settings(cx) {
                                this.set_error(format!("save FamilySearch config: {err:#}"));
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
                            if this.fs.fs_connected
                                || this.fs.fs_auth_in_progress
                                || this.fs.fs_pending_auth.is_some()
                            {
                                return;
                            }
                            if let Err(err) = this.start_fs_auth(cx) {
                                this.set_error(format!("iniciar oauth familysearch: {err:#}"));
                            }
                            cx.notify();
                        })),
                    )
                    .when(fs_auth_pending, |row| {
                        row.child(
                            button(
                                theme,
                                if fs_auth_in_progress {
                                    t.fs_processing_callback
                                } else {
                                    t.fs_complete_auth
                                },
                                ButtonVariant::Primary,
                                ControlSize::Sm,
                                fs_auth_in_progress,
                            )
                            .id("fs_complete_auth_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.fs.fs_auth_in_progress || this.fs.fs_pending_auth.is_none()
                                {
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
                                t.fs_cancel_auth,
                                ButtonVariant::Subtle,
                                ControlSize::Sm,
                                fs_auth_in_progress,
                            )
                            .id("fs_cancel_auth_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.fs.fs_auth_in_progress || this.fs.fs_pending_auth.is_none()
                                {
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
                            if !this.fs.fs_connected
                                || this.fs.fs_auth_in_progress
                                || this.fs.fs_pending_auth.is_some()
                            {
                                return;
                            }
                            if let Err(err) = this.disconnect_familysearch(cx) {
                                this.set_error(format!("desconectar familysearch: {err:#}"));
                            }
                            cx.notify();
                        })),
                    ),
            )
            .into_any_element()
    }
}
