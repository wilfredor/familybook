use gpui::{Entity, IntoElement, Window, div, prelude::*};

use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_fs_panel(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fs_config_path = self.fs.fs_config_path.display().to_string();
        let fs_connected = self.fs.fs_connected;
        let fs_auth_in_progress = self.fs.fs_auth_in_progress;
        let fs_auth_pending = self.fs.fs_pending_auth.is_some();
        let fs_status_text = if fs_auth_in_progress {
            t.fs_connecting.to_string()
        } else if fs_auth_pending {
            t.fs_waiting_callback.to_string()
        } else if fs_connected {
            format!(
                "{}{}",
                t.fs_connected_prefix,
                self.fs
                    .fs_username
                    .as_deref()
                    .map(|n| format!(" ({n})"))
                    .unwrap_or_default()
            )
        } else {
            t.fs_inactive.to_string()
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
        let section_hit = self.settings_matches_query(query, &[t.fs_integration]);
        let show_status =
            section_hit || self.settings_matches_query(query, &[t.settings_fs_status, t.settings_fs_status_desc]);
        let show_client =
            section_hit || self.settings_matches_query(query, &[t.fs_client_id, t.settings_fs_client_id_desc]);
        let show_auth =
            section_hit || self.settings_matches_query(query, &[t.fs_auth_url, t.settings_fs_auth_url_desc]);
        let show_token =
            section_hit || self.settings_matches_query(query, &[t.fs_token_url, t.settings_fs_token_url_desc]);
        let show_redirect =
            section_hit || self.settings_matches_query(query, &[t.fs_redirect_uri, t.settings_fs_redirect_uri_desc]);
        let show_callback = fs_auth_pending
            && (section_hit
                || self.settings_matches_query(
                    query,
                    &[t.fs_callback_manual, t.settings_fs_callback_manual_desc],
                ));
        let show_actions =
            section_hit || self.settings_matches_query(query, &[t.settings_fs_actions, t.settings_fs_actions_desc]);

        if !show_status
            && !show_client
            && !show_auth
            && !show_token
            && !show_redirect
            && !show_callback
            && !show_actions
        {
            return None;
        }

        let status_control = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_status_badge(fs_status_text, fs_status_bg, fs_status_fg))
            .child(self.render_settings_value(fs_config_path));

        let actions_control = div()
            .flex()
            .flex_wrap()
            .gap_2()
                    .child(
                        button(
                            theme,
                            t.fs_reload,
                            ButtonVariant::Secondary,
                            ControlSize::Xs,
                            false,
                        )
                        .id("fs_reload_config_btn")
                        .on_click(window.listener_for(root, |this, _, _, cx| {
                            this.fs.fs_config_loaded = false;
                            this.load_fs_settings_if_needed(cx);
                        })),
                    )
                    .child(
                        button(
                            theme,
                            t.fs_save_settings,
                            ButtonVariant::Primary,
                            ControlSize::Xs,
                            false,
                        )
                        .id("fs_save_config_btn")
                        .on_click(window.listener_for(root, |this, _, _, cx| {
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
                            ControlSize::Xs,
                            fs_connected || fs_auth_in_progress || fs_auth_pending,
                        )
                        .id("fs_connect_btn")
                        .on_click(window.listener_for(root, |this, _, _, cx| {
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
                                ControlSize::Xs,
                                fs_auth_in_progress,
                            )
                            .id("fs_complete_auth_btn")
                            .on_click(window.listener_for(root, |this, _, _, cx| {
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
                                ControlSize::Xs,
                                fs_auth_in_progress,
                            )
                            .id("fs_cancel_auth_btn")
                            .on_click(window.listener_for(root, |this, _, _, cx| {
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
                            ControlSize::Xs,
                            !fs_connected || fs_auth_in_progress || fs_auth_pending,
                        )
                        .id("fs_disconnect_btn")
                        .on_click(window.listener_for(root, |this, _, _, cx| {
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
                        }))
                    );

        let mut section = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.render_settings_section_header(t.fs_integration))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                                .child(t.fs_optional_hint),
                    ),
            );

        let trailing_rows = [
            show_client,
            show_auth,
            show_token,
            show_redirect,
            show_callback,
            show_actions,
        ];

        if show_status {
            section = section.child(self.render_settings_row_stacked(
                t.settings_fs_status,
                t.settings_fs_status_desc,
                status_control.into_any_element(),
                trailing_rows.into_iter().any(|flag| flag),
            ));
        }

        let trailing_rows = [show_auth, show_token, show_redirect, show_callback, show_actions];
        if show_client {
            section = section.child(self.render_settings_row_stacked(
                t.fs_client_id,
                t.settings_fs_client_id_desc,
                self.render_settings_input_control_full(fs_client_input.clone()),
                trailing_rows.into_iter().any(|flag| flag),
            ));
        }

        let trailing_rows = [show_token, show_redirect, show_callback, show_actions];
        if show_auth {
            section = section.child(self.render_settings_row_stacked(
                t.fs_auth_url,
                t.settings_fs_auth_url_desc,
                self.render_settings_input_control_full(fs_authorization_input.clone()),
                trailing_rows.into_iter().any(|flag| flag),
            ));
        }

        let trailing_rows = [show_redirect, show_callback, show_actions];
        if show_token {
            section = section.child(self.render_settings_row_stacked(
                t.fs_token_url,
                t.settings_fs_token_url_desc,
                self.render_settings_input_control_full(fs_token_input.clone()),
                trailing_rows.into_iter().any(|flag| flag),
            ));
        }

        let trailing_rows = [show_callback, show_actions];
        if show_redirect {
            section = section.child(self.render_settings_row_stacked(
                t.fs_redirect_uri,
                t.settings_fs_redirect_uri_desc,
                self.render_settings_input_control_full(fs_redirect_input.clone()),
                trailing_rows.into_iter().any(|flag| flag),
            ));
        }

        if show_callback {
            section = section.child(self.render_settings_row_stacked(
                t.fs_callback_manual,
                t.settings_fs_callback_manual_desc,
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.render_settings_input_control_full(fs_callback_input.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.fs_callback_hint),
                    )
                    .into_any_element(),
                show_actions,
            ));
        }

        if show_actions {
            section = section.child(self.render_settings_row_stacked(
                t.settings_fs_actions,
                t.settings_fs_actions_desc,
                actions_control.into_any_element(),
                false,
            ));
        }

        Some(section.into_any_element())
    }
}
