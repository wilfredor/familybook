use gpui::Context;

use super::messages::{
    AppMessage, BookMsg, DnaMsg, ExplorerMsg, FactsMsg, HistoricalMsg, MediaMsg, NotesMsg,
    ProjectMsg, SourcesMsg, SyncMsg, TreeMsg, UiMsg,
};
use super::{GpuiRoot, PendingProjectAction, View, i18n};

impl GpuiRoot {
    pub(crate) fn handle_settings_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── UI / Theme / Language / Settings ────────────────────────────────
            AppMessage::ToggleTheme => {
                self.cycle_theme_mode(cx);
            }
            AppMessage::SetTheme(mode) => {
                self.set_theme_mode(mode, cx);
            }
            AppMessage::ToggleThemeCombo => {
                self.layout.theme_combo_open = !self.layout.theme_combo_open;
                cx.notify();
            }
            AppMessage::SetLanguage(lang) => {
                self.set_lang(lang, cx);
            }
            AppMessage::ToggleLangCombo => {
                self.layout.lang_combo_open = !self.layout.lang_combo_open;
                cx.notify();
            }
            AppMessage::Ui(UiMsg::DismissNotice) | AppMessage::DismissNotice => {
                self.notice = None;
                cx.notify();
            }
            AppMessage::Ui(UiMsg::SetReopenLastProject(enabled))
            | AppMessage::SetReopenLastProject(enabled) => {
                self.reopen_last_project = enabled;
                let db_path = self.db_path.clone();
                let val = if enabled { "1" } else { "0" };
                cx.background_executor()
                    .spawn(async move {
                        if let Ok(conn) = familybook::db::open_connection(&db_path) {
                            if let Err(e) = familybook::db::metadata::set(&conn, "reopen_last_project", val) {
                                log::warn!("failed to persist reopen_last_project: {e:#}");
                            }
                        }
                    })
                    .detach();
                cx.notify();
            }
            _ => {}
        }
    }
}
