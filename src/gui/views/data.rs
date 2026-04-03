use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use familybook::db;

use super::data_io::{
    format_backup_age, format_bytes, list_startup_backups,
};

// Re-export file I/O helpers so existing callers in gui/mod.rs keep working
pub(crate) use super::data_io::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, restore_full_zip_archive,
};
pub(crate) use super::data_io_archive::{import_sqlite_from_7z, import_sqlite_from_zip};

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
                .overflow_scroll().scrollbar_width(gpui::px(8.0))
                .flex()
                .flex_col()
                .px_3()
                .pb_3()
                .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Import or export FamilyBook data."),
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
                            .child(t.export_data),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Generate export and backup files to save or move information."),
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
                                button(theme, t.export_gedcom, ButtonVariant::Secondary, ControlSize::Sm, false)
                                    .id("export_gedcom_data")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::ExportGedcom, cx);
                                    })),
                            )
                            .child(
                                button(theme, t.backup_db, ButtonVariant::Secondary, ControlSize::Sm, false)
                                    .id("backup_sqlite_data")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::BackupSqlite, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(theme, t.backup_zip, ButtonVariant::Secondary, ControlSize::Sm, false)
                                    .id("backup_zip_data")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::BackupZip, cx);
                                    })),
                            )
                            .child(
                                button(theme, t.backup_7z, ButtonVariant::Secondary, ControlSize::Sm, false)
                                    .id("backup_7z_data")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::BackupFull7z, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(theme, if fbook_busy { "⟳ Exportando..." } else { t.export_fbook }, ButtonVariant::Primary, ControlSize::Sm, fbook_busy)
                                    .id("export_fbook_data")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.fbook_busy {
                                            this.handle_message(AppMessage::ExportFbook, cx);
                                        }
                                    })),
                            ),
                    ),
            )
            .child(render_auto_backups_section(self, cx))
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
                            .child(t.import_backup),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(
                                "Select a backup to replace the current database and reload the app.",
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(theme, t.select_backup, ButtonVariant::Secondary, ControlSize::Sm, false)
                                    .id("import_backup_btn")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::ImportBackup, cx);
                                    })),
                            )
                            .child(
                                button(theme, if fbook_busy { "⟳ Importando..." } else { t.import_fbook }, ButtonVariant::Primary, ControlSize::Sm, fbook_busy)
                                    .id("import_fbook_btn")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.fbook_busy {
                                            this.handle_message(AppMessage::ImportFbook, cx);
                                        }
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
                            .child(t.import_gedcom),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Import a .ged file from GEDCOM 5.5.1. Add people and families without overwriting existing data."),
                    )
                    .child(
                        div().flex().child(
                        button(theme, t.select_gedcom, ButtonVariant::Primary, ControlSize::Sm, false)
                            .id("import_gedcom_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let Some(path) = rfd::FileDialog::new()
                                    .add_filter("GEDCOM", &["ged", "gedcom"])
                                    .pick_file()
                                else {
                                    return;
                                };
                                match std::fs::read(&path) {
                                    Err(err) => {
                                        this.set_error(format!("leer gedcom: {err:#}"));
                                    }
                                    Ok(bytes) => {
                                        match familybook::gedcom::parser::parse_gedcom_records(&bytes) {
                                            Err(err) => {
                                                this.set_error(format!("parsear gedcom: {err:#}"));
                                            }
                                            Ok((individuals, families)) => {
                                                match db::open_connection(&this.db_path)
                                                    .and_then(|conn| {
                                                        familybook::gedcom::importer::import_gedcom(
                                                            &conn,
                                                            &individuals,
                                                            &families,
                                                        )
                                                    })
                                                {
                                                    Err(err) => {
                                                        this.set_error(format!("importar gedcom: {err:#}"));
                                                    }
                                                    Ok(report) => {
                                                        this.load_people_lookup_async(false, cx);
                                                        let t = crate::gui::i18n::t(this.lang);
                                                        this.set_info(format!(
                                                            "{}: {} {}, {} {}, {} {}, {} {}",
                                                            t.gedcom_imported_label,
                                                            report.created, t.gedcom_created,
                                                            report.updated, t.gedcom_updated,
                                                            report.skipped, t.gedcom_skipped,
                                                            report.errors.len(), t.gedcom_errors_label,
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                cx.notify();
                            }))),
                        ),
            )
            ) // close scrollable div
    }
}

fn render_auto_backups_section(root: &GpuiRoot, cx: &mut Context<GpuiRoot>) -> impl IntoElement {
    let theme = &root.theme;
    let t = i18n::t(root.lang);
    let mut panel = div()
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
                .child(t.auto_backups),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Restore a recent automatic backup (DB + assets)."),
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
                .child("Warning: confirming will replace the current database and assets."),
        );
    }

    let backups = list_startup_backups(&root.db_path).unwrap_or_default();
    if backups.is_empty() {
        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child("No automatic backups available."),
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
                            "Confirmar",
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
                            this.handle_message(AppMessage::ConfirmAutoBackupRestore, cx);
                        })),
                    )
                    .child(
                        button(
                            theme,
                            "Cancel",
                            ButtonVariant::Subtle,
                            ControlSize::Xs,
                            false,
                        )
                        .id(gpui::SharedString::from(format!(
                            "restore_auto_cancel_{}",
                            backup.file_name
                        )))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(AppMessage::DismissAutoBackupRestore, cx);
                        })),
                    )
                    .into_any_element()
            } else {
                let pick_path = path.clone();
                button(
                    theme,
                    "Restaurar",
                    ButtonVariant::Secondary,
                    ControlSize::Xs,
                    false,
                )
                .id(gpui::SharedString::from(format!(
                    "restore_auto_{}",
                    backup.file_name
                )))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(AppMessage::RestoreAutoBackup(pick_path.clone()), cx);
                    this.set_info("Confirm restoration of the selected automatic backup.");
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
