use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as AnyhowContext, Result};
use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{
    FS_CONFIG_FILENAME, FS_CONFIG_LEGACY_FILENAME, FS_DEFAULT_REDIRECT_URI, GpuiRoot, i18n,
};
use familybook::db;
use familybook::sync::oauth::{FAMILYSEARCH_AUTHORIZATION_URL, FAMILYSEARCH_TOKEN_URL};

#[derive(Debug, Clone)]
pub(crate) struct FsRuntimeConfig {
    pub(crate) config_path: PathBuf,
    pub(crate) client_id: String,
    pub(crate) api_base_url: String,
    pub(crate) authorization_url: String,
    pub(crate) token_url: String,
    pub(crate) redirect_uri: String,
}

#[derive(Debug, Clone)]
pub(crate) struct FsConfigForm {
    pub(crate) client_id: String,
    pub(crate) authorization_url: String,
    pub(crate) token_url: String,
    pub(crate) redirect_uri: String,
}

pub(crate) fn read_fs_runtime_config_blocking(db_path: &Path) -> Result<FsRuntimeConfig> {
    let config_path = resolve_fs_config_path(db_path);
    let file_values = parse_env_file_if_exists(&config_path)?;
    let (
        metadata_client_id,
        metadata_auth_url,
        metadata_token_url,
        metadata_redirect_uri,
        metadata_api_base_url,
    ) = read_fs_metadata_defaults(db_path);

    let authorization_url = pick_first_non_empty(&[
        file_values.get("FAMILYSEARCH_AUTHORIZATION_URL").cloned(),
        metadata_auth_url,
        std::env::var("FAMILYSEARCH_AUTHORIZATION_URL").ok(),
        Some(FAMILYSEARCH_AUTHORIZATION_URL.to_string()),
    ])
    .unwrap_or_else(|| FAMILYSEARCH_AUTHORIZATION_URL.to_string());

    let token_url = pick_first_non_empty(&[
        file_values.get("FAMILYSEARCH_TOKEN_URL").cloned(),
        metadata_token_url,
        std::env::var("FAMILYSEARCH_TOKEN_URL").ok(),
        Some(FAMILYSEARCH_TOKEN_URL.to_string()),
    ])
    .unwrap_or_else(|| FAMILYSEARCH_TOKEN_URL.to_string());

    let api_base_url = pick_first_non_empty(&[
        file_values.get("FAMILYSEARCH_API_BASE_URL").cloned(),
        file_values.get("FS_BASE_URL").cloned(),
        metadata_api_base_url,
        std::env::var("FAMILYSEARCH_API_BASE_URL").ok(),
        std::env::var("FS_BASE_URL").ok(),
        infer_fs_api_base_url_from_identity_urls(authorization_url.as_str(), token_url.as_str()),
    ])
    .unwrap_or_else(|| "https://api.familysearch.org".to_string());

    let client_id = pick_first_non_empty(&[
        file_values.get("FAMILYSEARCH_CLIENT_ID").cloned(),
        file_values.get("FAMILYSEARCH_APP_KEY").cloned(),
        file_values.get("FS_OAUTH_CLIENT_ID").cloned(),
        metadata_client_id,
        std::env::var("FAMILYSEARCH_CLIENT_ID").ok(),
        std::env::var("FAMILYSEARCH_APP_KEY").ok(),
        std::env::var("FS_OAUTH_CLIENT_ID").ok(),
    ])
    .unwrap_or_default();

    let redirect_uri = pick_first_non_empty(&[
        file_values.get("FAMILYSEARCH_REDIRECT_URI").cloned(),
        file_values.get("FS_OAUTH_REDIRECT_URI").cloned(),
        metadata_redirect_uri,
        std::env::var("FAMILYSEARCH_REDIRECT_URI").ok(),
        std::env::var("FS_OAUTH_REDIRECT_URI").ok(),
        Some(FS_DEFAULT_REDIRECT_URI.to_string()),
    ])
    .unwrap_or_else(|| FS_DEFAULT_REDIRECT_URI.to_string());

    Ok(FsRuntimeConfig {
        config_path,
        client_id,
        api_base_url,
        authorization_url,
        token_url,
        redirect_uri,
    })
}

pub(crate) fn resolve_fs_config_path(db_path: &Path) -> PathBuf {
    if let Ok(path) = std::env::var("FAMILYSEARCH_CONFIG_PATH")
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    if let Ok(cwd) = std::env::current_dir() {
        if let Some(candidate) = resolve_existing_fs_config_in_dir(&cwd) {
            return candidate;
        }
    }

    if let Some(output_dir) = db_path.parent()
        && let Some(project_dir) = output_dir.parent()
    {
        if let Some(candidate) = resolve_existing_fs_config_in_dir(project_dir) {
            return candidate;
        }
        return project_dir.join(FS_CONFIG_FILENAME);
    }

    PathBuf::from(FS_CONFIG_FILENAME)
}

fn resolve_existing_fs_config_in_dir(dir: &Path) -> Option<PathBuf> {
    for file_name in [FS_CONFIG_FILENAME, FS_CONFIG_LEGACY_FILENAME] {
        let candidate = dir.join(file_name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

pub(crate) fn parse_env_file_if_exists(path: &Path) -> Result<HashMap<String, String>> {
    if !path.exists() {
        return Ok(HashMap::new());
    }

    let raw = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(parse_env_lines(&raw))
}

pub(crate) fn parse_env_lines(raw: &str) -> HashMap<String, String> {
    let mut values = HashMap::<String, String>::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let no_export = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        let Some((raw_key, raw_value)) = no_export.split_once('=') else {
            continue;
        };

        let key = raw_key.trim();
        if key.is_empty() {
            continue;
        }

        values.insert(key.to_string(), parse_env_value(raw_value.trim()));
    }

    values
}

pub(crate) fn parse_env_value(raw: &str) -> String {
    let value = raw.trim();
    let unquoted = if (value.starts_with('"') && value.ends_with('"'))
        || (value.starts_with('\'') && value.ends_with('\''))
    {
        value[1..value.len().saturating_sub(1)].to_string()
    } else {
        value.to_string()
    };

    unquoted.replace("\\\"", "\"").replace("\\'", "'")
}

pub(crate) fn pick_first_non_empty(values: &[Option<String>]) -> Option<String> {
    for value in values {
        if let Some(value) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            return Some(value.to_string());
        }
    }
    None
}

#[allow(clippy::type_complexity)]
pub(crate) fn read_fs_metadata_defaults(
    db_path: &Path,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let Ok(conn) = db::open_connection(db_path) else {
        return (None, None, None, None, None);
    };

    let client_id = query_metadata_value(&conn, "fs_client_id");
    let auth_url = query_metadata_value(&conn, "fs_authorization_url");
    let token_url = query_metadata_value(&conn, "fs_token_url");
    let redirect_uri = query_metadata_value(&conn, "fs_redirect_uri");
    let api_base_url = query_metadata_value(&conn, "fs_api_base_url");
    (client_id, auth_url, token_url, redirect_uri, api_base_url)
}

pub(crate) fn query_metadata_value(conn: &rusqlite::Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM metadata WHERE key = ?1 LIMIT 1",
        [key],
        |row| row.get::<_, String>(0),
    )
    .ok()
}

pub(crate) fn infer_fs_api_base_url_from_identity_urls(
    authorization_url: &str,
    token_url: &str,
) -> Option<String> {
    for raw in [authorization_url, token_url] {
        let Ok(url) = reqwest::Url::parse(raw.trim()) else {
            continue;
        };
        let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
            continue;
        };

        if host == "identbeta.familysearch.org" {
            return Some("https://beta.familysearch.org".to_string());
        }
        if host == "ident.familysearch.org" {
            return Some("https://api.familysearch.org".to_string());
        }
    }

    None
}

pub(crate) fn write_fs_config_file(path: &Path, form: &FsConfigForm) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }

    let api_base_url = infer_fs_api_base_url_from_identity_urls(
        form.authorization_url.as_str(),
        form.token_url.as_str(),
    )
    .unwrap_or_else(|| "https://api.familysearch.org".to_string());

    let content = format!(
        "# FamilySearch Beta - FamilyBook RS\n\
         # Cargar en la shell antes de ejecutar:\n\
         #   source {}\n\n\
         export FAMILYSEARCH_CLIENT_ID=\"{}\"\n\
         export FAMILYSEARCH_APP_KEY=\"{}\"\n\n\
         export FAMILYSEARCH_API_BASE_URL=\"{}\"\n\
         export FS_BASE_URL=\"{}\"\n\
         export FAMILYSEARCH_AUTHORIZATION_URL=\"{}\"\n\
         export FAMILYSEARCH_TOKEN_URL=\"{}\"\n\
         export FAMILYSEARCH_REDIRECT_URI=\"{}\"\n\n\
         export FS_OAUTH_CLIENT_ID=\"{}\"\n\
         export FS_OAUTH_REDIRECT_URI=\"{}\"\n",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(FS_CONFIG_FILENAME),
        escape_env_value(&form.client_id),
        escape_env_value(&form.client_id),
        escape_env_value(&api_base_url),
        escape_env_value(&api_base_url),
        escape_env_value(&form.authorization_url),
        escape_env_value(&form.token_url),
        escape_env_value(&form.redirect_uri),
        escape_env_value(&form.client_id),
        escape_env_value(&form.redirect_uri),
    );

    std::fs::write(path, content).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

pub(crate) fn escape_env_value(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::{
        read_fs_runtime_config_blocking, resolve_existing_fs_config_in_dir, resolve_fs_config_path,
    };
    use crate::gui::{FS_CONFIG_FILENAME, FS_CONFIG_LEGACY_FILENAME};

    struct EnvGuard {
        key: &'static str,
        original: Option<String>,
    }

    impl EnvGuard {
        #[allow(dead_code)]
        fn set(key: &'static str, value: &str) -> Self {
            let original = std::env::var(key).ok();
            unsafe {
                std::env::set_var(key, value);
            }
            EnvGuard { key, original }
        }

        fn unset(key: &'static str) -> Self {
            let original = std::env::var(key).ok();
            unsafe {
                std::env::remove_var(key);
            }
            EnvGuard { key, original }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            if let Some(original) = &self.original {
                unsafe {
                    std::env::set_var(self.key, original);
                }
            } else {
                unsafe {
                    std::env::remove_var(self.key);
                }
            }
        }
    }

    #[test]
    fn resolve_existing_fs_config_in_dir_prefers_new_filename() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();

        std::fs::write(dir.join(FS_CONFIG_LEGACY_FILENAME), "legacy").expect("write legacy");
        std::fs::write(dir.join(FS_CONFIG_FILENAME), "new").expect("write new");

        let resolved = resolve_existing_fs_config_in_dir(dir).expect("config should exist");
        assert_eq!(resolved, dir.join(FS_CONFIG_FILENAME));
    }

    struct FileGuard {
        original_path: std::path::PathBuf,
        backup_path: std::path::PathBuf,
        backed_up: bool,
    }

    impl FileGuard {
        fn backup_if_exists(path: &std::path::Path) -> Option<Self> {
            if !path.exists() {
                return None;
            }

            // Use a timestamp-based suffix to avoid collisions
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let backup_path = path.to_path_buf().with_file_name(format!(
                "{}.bk{}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                now
            ));

            match std::fs::rename(&path, &backup_path) {
                Ok(_) => Some(FileGuard {
                    original_path: path.to_path_buf(),
                    backup_path,
                    backed_up: true,
                }),
                Err(_) => None,
            }
        }
    }

    impl Drop for FileGuard {
        fn drop(&mut self) {
            if self.backed_up && self.backup_path.exists() {
                // Remove any file at original path
                let _ = std::fs::remove_file(&self.original_path);
                // Restore backup
                let _ = std::fs::rename(&self.backup_path, &self.original_path);
            }
        }
    }

    #[test]
    fn resolve_fs_config_path_falls_back_to_legacy_file_if_present() {
        let cwd = std::env::current_dir().expect("current dir");
        // Temporarily backup any existing config files in current dir
        let _backup1 = FileGuard::backup_if_exists(&cwd.join(FS_CONFIG_FILENAME));
        let _backup2 = FileGuard::backup_if_exists(&cwd.join(FS_CONFIG_LEGACY_FILENAME));

        let temp = tempfile::tempdir().expect("tempdir");
        let project_dir = temp.path();
        let output_dir = project_dir.join("target");
        std::fs::create_dir_all(&output_dir).expect("create output dir");
        std::fs::write(project_dir.join(FS_CONFIG_LEGACY_FILENAME), "legacy")
            .expect("write legacy");

        let _guard1 = EnvGuard::unset("FAMILYSEARCH_CONFIG_PATH");

        let db_path = output_dir.join("familybook.sqlite");
        let resolved = resolve_fs_config_path(&db_path);

        assert_eq!(resolved, project_dir.join(FS_CONFIG_LEGACY_FILENAME));
    }

    #[test]
    fn read_fs_runtime_config_picks_explicit_api_base_url_from_file_over_inference() {
        let cwd = std::env::current_dir().expect("current dir");
        // Temporarily backup any existing config files in current dir
        let _backup1 = FileGuard::backup_if_exists(&cwd.join(FS_CONFIG_FILENAME));
        let _backup2 = FileGuard::backup_if_exists(&cwd.join(FS_CONFIG_LEGACY_FILENAME));

        let _guard1 = EnvGuard::unset("FAMILYSEARCH_CONFIG_PATH");
        let _guard2 = EnvGuard::unset("FAMILYSEARCH_API_BASE_URL");
        let temp = tempfile::tempdir().expect("tempdir");
        let project_dir = temp.path();
        let output_dir = project_dir.join("target");
        std::fs::create_dir_all(&output_dir).expect("create output dir");

        // beta identity URLs would normally infer "https://beta.familysearch.org",
        // but an explicit FAMILYSEARCH_API_BASE_URL must take priority.
        std::fs::write(
            project_dir.join(FS_CONFIG_FILENAME),
            "export FAMILYSEARCH_AUTHORIZATION_URL=\"https://identbeta.familysearch.org/cis-web/oauth2/v3/authorization\"\n\
             export FAMILYSEARCH_TOKEN_URL=\"https://identbeta.familysearch.org/cis-web/oauth2/v3/token\"\n\
             export FAMILYSEARCH_API_BASE_URL=\"https://custom-override.familysearch.org\"\n",
        )
        .expect("write config file");

        let db_path = output_dir.join("familybook.sqlite");
        let config = read_fs_runtime_config_blocking(&db_path).expect("read config");

        assert_eq!(
            config.api_base_url,
            "https://custom-override.familysearch.org"
        );
        // Confirm inference would have given a different value without the override
        assert!(config.authorization_url.contains("identbeta"));
    }

    #[test]
    fn read_fs_runtime_config_infers_beta_api_base_url_when_no_explicit_override() {
        let _guard1 = EnvGuard::unset("FAMILYSEARCH_CONFIG_PATH");
        let _guard2 = EnvGuard::unset("FAMILYSEARCH_API_BASE_URL");
        let _guard3 = EnvGuard::unset("FS_BASE_URL");
        let temp = tempfile::tempdir().expect("tempdir");
        let project_dir = temp.path();
        let output_dir = project_dir.join("target");
        std::fs::create_dir_all(&output_dir).expect("create output dir");

        std::fs::write(
            project_dir.join(FS_CONFIG_FILENAME),
            "export FAMILYSEARCH_AUTHORIZATION_URL=\"https://identbeta.familysearch.org/cis-web/oauth2/v3/authorization\"\n\
             export FAMILYSEARCH_TOKEN_URL=\"https://identbeta.familysearch.org/cis-web/oauth2/v3/token\"\n",
        )
        .expect("write config file");

        let db_path = output_dir.join("familybook.sqlite");
        let config = read_fs_runtime_config_blocking(&db_path).expect("read config");

        assert_eq!(config.api_base_url, "https://beta.familysearch.org");
    }
}

impl GpuiRoot {
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let root_id = self.root_person_id.clone();
        let db_path = self.db_path.display().to_string();
        let fs_config_path = self.fs_config_path.display().to_string();
        let fs_connected = self.fs_connected;
        let fs_auth_in_progress = self.fs_auth_in_progress;
        let fs_auth_pending = self.fs_pending_auth.is_some();
        let fs_status_text = if fs_auth_in_progress {
            t.fs_connecting.to_string()
        } else if fs_auth_pending {
            t.fs_waiting_callback.to_string()
        } else if fs_connected {
            format!(
                "{}{}",
                t.fs_connected_prefix,
                self.fs_username
                    .as_deref()
                    .map(|name| format!(" ({name})"))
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
        let fs_client_input = self.fs_input_client_id.clone();
        let fs_authorization_input = self.fs_input_authorization_url.clone();
        let fs_token_input = self.fs_input_token_url.clone();
        let fs_redirect_input = self.fs_input_redirect_uri.clone();
        let fs_callback_input = self.fs_input_callback_url.clone();
        let settings_root_input = self.settings_root_input.clone();
        let tree_loading = self.tree_loading;
        let people_lookup_loading = self.people_lookup_loading;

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
                .overflow_scroll().scrollbar_width(gpui::px(8.0))
                .flex()
                .flex_col()
                .px_3()
                .pb_3()
                .gap_2()
            .child(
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
                    ),
            )
            .child(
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
                                        if this.pedigree_depth > 3 {
                                            this.pedigree_depth -= 1;
                                            let root = this.root_person_id.clone();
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
                                    .child(format!("{}", self.pedigree_depth)),
                            )
                            .child(
                                button(theme, "+", ButtonVariant::Subtle, ControlSize::Xs, false)
                                    .id("depth_plus")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.pedigree_depth < 10 {
                                            this.pedigree_depth += 1;
                                            let root = this.root_person_id.clone();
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
                                        if this.tree_loading || this.people_lookup_loading {
                                            return;
                                        }
                                        this.apply_root_from_settings(cx);
                                    })),
                            ),
                    ),
            )
            .child(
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
                    ),
            )
            .child(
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
                                    this.fs_config_loaded = false;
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
                                    if this.fs_connected || this.fs_auth_in_progress || this.fs_pending_auth.is_some() {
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
                                        if this.fs_auth_in_progress || this.fs_pending_auth.is_none() {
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
                                        if this.fs_auth_in_progress || this.fs_pending_auth.is_none() {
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
                                    if !this.fs_connected || this.fs_auth_in_progress || this.fs_pending_auth.is_some() {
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
                    ),
            )
            .child(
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
                            if this.people_lookup_loading {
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
                            this.active_view = crate::gui::View::Tree;
                            cx.notify();
                        })),
                    ),
            )
            ) // close scrollable div
    }
}
