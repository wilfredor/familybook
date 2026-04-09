use gpui::{Context, FontWeight, IntoElement, div, prelude::*, px};

use crate::gui::messages::ProjectMsg;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, ProjectSaveState, i18n};
use crate::gui::theme::ThemeMode;

use super::data_io::{format_backup_age, format_bytes, list_startup_backups};

// Re-export file I/O helpers so existing callers in gui/mod.rs keep working
pub(crate) use super::data_io::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, restore_full_zip_archive,
};
pub(crate) use super::data_io_archive::restore_full_7z_archive;

impl GpuiRoot {
    pub(crate) fn render_data(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fbook_busy = self.fbook_busy;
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
                    .child(t.data_title),
            )
            .child(
                div()
                    .id("data-scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                    .flex()
                    .flex_col()
                    .px_3()
                    .pb_3()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.data_export_hint),
                    )
                    // ── Backup reminder banner ────────────────────────────
                    .child(render_backup_reminder_banner(self))
                    // ── Current project panel ─────────────────────────────
                    .child(render_current_project_panel(self, cx))
                    // ── Export / backup panel ─────────────────────────────
                    .child(
                        div()
                            .p_3()
                            .bg(theme.tokens.colors.bg.panel_muted)
                            .rounded(theme.corner(3.0))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child(t.export_data),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.disabled)
                                    .child(t.data_generate_hint),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("DB: {}", self.db_path.display())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("Assets: {}", self.assets_path.display())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        button(
                                            theme,
                                            t.export_gedcom,
                                            ButtonVariant::Secondary,
                                            ControlSize::Sm,
                                            false,
                                        )
                                        .id("export_gedcom_data")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(ProjectMsg::ExportGedcom, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        button(
                                            theme,
                                            t.backup_db,
                                            ButtonVariant::Secondary,
                                            ControlSize::Sm,
                                            false,
                                        )
                                        .id("backup_sqlite_data")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(ProjectMsg::BackupSqlite, cx);
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        button(
                                            theme,
                                            t.backup_zip,
                                            ButtonVariant::Secondary,
                                            ControlSize::Sm,
                                            false,
                                        )
                                        .id("backup_zip_data")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(ProjectMsg::BackupZip, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        button(
                                            theme,
                                            t.backup_7z,
                                            ButtonVariant::Secondary,
                                            ControlSize::Sm,
                                            false,
                                        )
                                        .id("backup_7z_data")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(ProjectMsg::BackupFull7z, cx);
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div().flex().gap_2().child(
                                    button(
                                        theme,
                                        if fbook_busy {
                                            "⟳ Exportando..."
                                        } else {
                                            t.export_fbook
                                        },
                                        ButtonVariant::Primary,
                                        ControlSize::Sm,
                                        fbook_busy,
                                    )
                                    .id("export_fbook_data")
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if !this.fbook_busy {
                                                this.handle_message(ProjectMsg::ExportFbook, cx);
                                            }
                                        },
                                    )),
                                ),
                            ),
                    )
                    // ── Auto-backups panel ────────────────────────────────
                    .child(render_auto_backups_section(self, cx)),
            ) // close scrollable div
    }
}

/// Panel showing the currently open project (path + save actions).
fn render_current_project_panel(root: &GpuiRoot, cx: &mut Context<GpuiRoot>) -> impl IntoElement {
    let theme = &root.theme;
    let t = i18n::t(root.lang);
    let fbook_busy = root.fbook_busy;
    let project_dirty = root.project_dirty;

    // Header row: title + saved/unsaved badge
    let status_badge: gpui::AnyElement =
        if root.current_fbook_path.is_some() || root.workspace_recovery_mode {
            match root.project_save_state {
                ProjectSaveState::Saving => div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(6.0)).h(px(6.0)).rounded_full().bg(theme
                            .tokens
                            .colors
                            .accent
                            .default),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.data_project_saving),
                    )
                    .into_any_element(),
                ProjectSaveState::Failed => div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(6.0)).h(px(6.0)).rounded_full().bg(theme
                            .tokens
                            .colors
                            .status
                            .error),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.status.error)
                            .child(t.data_project_save_failed),
                    )
                    .into_any_element(),
                ProjectSaveState::Idle if project_dirty => div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(6.0)).h(px(6.0)).rounded_full().bg(theme
                            .tokens
                            .colors
                            .status
                            .warning),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.data_project_unsaved),
                    )
                    .into_any_element(),
                _ => div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(6.0)).h(px(6.0)).rounded_full().bg(theme
                            .tokens
                            .colors
                            .status
                            .success),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.data_project_saved),
                    )
                    .into_any_element(),
            }
        } else {
            div().into_any_element()
        };

    let mut panel = div()
        .p_3()
        .bg(theme.tokens.colors.bg.panel_muted)
        .rounded(theme.corner(3.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.data_current_project),
                )
                .child(status_badge),
        );

    match &root.current_fbook_path {
        Some(path) => {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("proyecto.fbook")
                .to_string();
            let full = path.display().to_string();
            panel = panel
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.tokens.colors.text.primary)
                                .child(name),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(full),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            button(
                                theme,
                                if fbook_busy {
                                    "⟳ Guardando..."
                                } else {
                                    t.menu_save
                                },
                                ButtonVariant::Primary,
                                ControlSize::Sm,
                                fbook_busy,
                            )
                            .id("data_save_project_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.fbook_busy {
                                    this.handle_message(ProjectMsg::SaveProject, cx);
                                }
                            })),
                        )
                        .child(
                            button(
                                theme,
                                t.menu_save_as,
                                ButtonVariant::Secondary,
                                ControlSize::Sm,
                                fbook_busy,
                            )
                            .id("data_save_as_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.fbook_busy {
                                    this.handle_message(ProjectMsg::ExportFbook, cx);
                                }
                            })),
                        )
                        .child(
                            button(
                                theme,
                                t.menu_open_project,
                                ButtonVariant::Ghost,
                                ControlSize::Sm,
                                false,
                            )
                            .id("data_open_another_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(ProjectMsg::OpenFbook, cx);
                            })),
                        ),
                );
        }
        None => {
            if root.workspace_recovery_mode {
                panel = panel
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(t.data_recovered_session),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(t.data_recovered_session_hint),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(
                                    theme,
                                    t.menu_save_as,
                                    ButtonVariant::Primary,
                                    ControlSize::Sm,
                                    fbook_busy,
                                )
                                .id("data_save_recovered_as_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.fbook_busy {
                                            this.handle_message(ProjectMsg::ExportFbook, cx);
                                        }
                                    },
                                )),
                            )
                            .child(
                                button(
                                    theme,
                                    t.menu_open_project,
                                    ButtonVariant::Ghost,
                                    ControlSize::Sm,
                                    false,
                                )
                                .id("data_open_from_recovered_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.handle_message(ProjectMsg::OpenFbook, cx);
                                    },
                                )),
                            ),
                    );
            } else {
                panel = panel
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.data_no_project_open),
                    )
                    .child(
                        button(
                            theme,
                            t.menu_open_project,
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            false,
                        )
                        .id("data_open_project_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::OpenFbook, cx);
                        })),
                    );
            }
        }
    }

    panel
}

pub(crate) fn render_auto_backups_section(
    root: &GpuiRoot,
    cx: &mut Context<GpuiRoot>,
) -> impl IntoElement {
    let theme = &root.theme;
    let t = i18n::t(root.lang);
    let mut panel = div()
        .p_3()
        .bg(theme.tokens.colors.bg.panel_muted)
        .rounded(theme.corner(3.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.secondary)
                .child(t.auto_backups),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.data_restore_hint),
        );

    if root.auto_backup_restore_confirm.is_some() {
        panel = panel.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.status.warning.opacity(0.14))
                .border_1()
                .border_color(theme.tokens.colors.status.warning.opacity(0.5))
                .text_xs()
                .text_color(theme.tokens.colors.text.secondary)
                .child(t.data_restore_warning),
        );
    }

    let backups = list_startup_backups(&root.db_path).unwrap_or_default();
    if backups.is_empty() {
        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.data_no_auto_backups),
        );
    } else {
        for backup in backups.iter().take(12) {
            let path = backup.path.clone();
            let waiting_confirm = root
                .auto_backup_restore_confirm
                .as_ref()
                .map(|p| p == &path)
                .unwrap_or(false);
            let meta = format!(
                "{} · {} · {}",
                backup.file_name,
                format_bytes(backup.bytes),
                format_backup_age(backup.modified_epoch)
            );

            let action: gpui::AnyElement = if waiting_confirm {
                let confirm_path = path.clone();
                div()
                    .flex()
                    .gap_1()
                    .child(
                        button(
                            theme,
                            t.data_confirm,
                            ButtonVariant::Danger,
                            ControlSize::Xs,
                            false,
                        )
                        .id(gpui::SharedString::from(format!(
                            "restore_auto_confirm_{}",
                            backup.file_name
                        )))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.auto_backup_restore_confirm = Some(confirm_path.clone());
                            this.handle_message(ProjectMsg::ConfirmAutoBackupRestore, cx);
                        })),
                    )
                    .child(
                        button(
                            theme,
                            t.cancel,
                            ButtonVariant::Subtle,
                            ControlSize::Xs,
                            false,
                        )
                        .id(gpui::SharedString::from(format!(
                            "restore_auto_cancel_{}",
                            backup.file_name
                        )))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::DismissAutoBackupRestore, cx);
                        })),
                    )
                    .into_any_element()
            } else {
                let pick_path = path.clone();
                button(
                    theme,
                    t.data_restore_btn,
                    ButtonVariant::Secondary,
                    ControlSize::Xs,
                    false,
                )
                .id(gpui::SharedString::from(format!(
                    "restore_auto_{}",
                    backup.file_name
                )))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(ProjectMsg::RestoreAutoBackup(pick_path.clone()), cx);
                    let t2 = crate::gui::i18n::t(this.lang);
                    this.set_info(t2.data_confirm_restore_hint);
                }))
                .into_any_element()
            };

            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(meta),
                    )
                    .child(action),
            );
        }
    }

    panel
}

// ── Backup reminder banner ────────────────────────────────────────────────────

/// Number of days without an `.fbook` save before showing the reminder banner.
const BACKUP_REMINDER_DAYS: u64 = 7;

/// Returns a banner warning the user to back up if the project hasn't been
/// saved in more than `BACKUP_REMINDER_DAYS` days.
fn render_backup_reminder_banner(root: &GpuiRoot) -> gpui::AnyElement {
    let Some(ref path) = root.current_fbook_path else {
        return div().into_any_element();
    };

    let days_since_save: Option<u64> = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|mtime| std::time::SystemTime::now().duration_since(mtime).ok())
        .map(|d| d.as_secs() / 86400);

    let Some(days) = days_since_save else {
        return div().into_any_element();
    };

    if days < BACKUP_REMINDER_DAYS {
        return div().into_any_element();
    }

    let theme = &root.theme;
    let c_warning = theme.tokens.colors.status.warning;
    let msg = match root.lang {
        crate::gui::i18n::Lang::Es => format!(
            "El proyecto no ha sido guardado/exportado en {} días. \
             Considera exportar un respaldo .fbook.",
            days
        ),
        crate::gui::i18n::Lang::En => format!(
            "Project hasn't been saved/exported in {} days. \
             Consider exporting an .fbook backup.",
            days
        ),
    };

    div()
        .px_3()
        .py_2()
        .rounded(theme.corner(3.0))
        .bg(c_warning.opacity(0.12))
        .border_1()
        .border_color(c_warning.opacity(0.5))
        .text_xs()
        .text_color(c_warning)
        .child(msg)
        .into_any_element()
}
