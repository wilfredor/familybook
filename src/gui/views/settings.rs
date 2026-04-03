use gpui::{Context, IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let _root_id = self.explorer.root_person_id.clone();
        let _db_path = self.db_path.display().to_string();
        let _fs_config_path = self.fs.fs_config_path.display().to_string();
        let fs_connected = self.fs.fs_connected;
        let fs_auth_in_progress = self.fs.fs_auth_in_progress;
        let fs_auth_pending = self.fs.fs_pending_auth.is_some();
        let _fs_status_text = if fs_auth_in_progress {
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
                    .map(|name| format!(" ({name})"))
                    .unwrap_or_default()
            )
        } else {
            t.fs_inactive.to_string()
        };
        let _fs_status_bg = if fs_auth_in_progress {
            theme.tokens.colors.status.warning.opacity(0.2)
        } else if fs_auth_pending {
            theme.tokens.colors.status.info.opacity(0.2)
        } else if fs_connected {
            theme.tokens.colors.status.success.opacity(0.2)
        } else {
            theme.tokens.colors.bg.selected_inactive
        };
        let _fs_status_fg = if fs_auth_in_progress {
            theme.tokens.colors.status.warning
        } else if fs_auth_pending {
            theme.tokens.colors.status.info
        } else if fs_connected {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.text.disabled
        };
        let _fs_client_input = self.fs.fs_input_client_id.clone();
        let _fs_authorization_input = self.fs.fs_input_authorization_url.clone();
        let _fs_token_input = self.fs.fs_input_token_url.clone();
        let _fs_redirect_input = self.fs.fs_input_redirect_uri.clone();
        let _fs_callback_input = self.fs.fs_input_callback_url.clone();
        let _settings_root_input = self.fs.settings_root_input.clone();
        let _tree_loading = self.tree.tree_loading;
        let _people_lookup_loading = self.explorer.people_lookup_loading;

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child(t.settings_title),
            )
            .child(
                div()
                    .id("settings-scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .scrollbar_width(gpui::px(8.0))
                    .flex()
                    .flex_col()
                    .px_3()
                    .pb_3()
                    .gap_2()
                    .child(self.render_settings_db_panel())
                    .child(self.render_settings_tree_panel(cx))
                    .child(self.render_settings_appearance_panel(cx))
                    .child(self.render_settings_fs_panel(cx))
                    .child(self.render_settings_actions_panel(cx)),
            ) // close scrollable div
    }
}
