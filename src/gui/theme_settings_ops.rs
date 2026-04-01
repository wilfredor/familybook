use super::*;

impl GpuiRoot {
    pub(crate) fn set_theme_mode(&mut self, mode: crate::gui::theme::ThemeMode, cx: &mut Context<Self>) {
        self.theme.set_mode(mode);
        self.theme_combo_open = false;
        cx.set_global(self.theme.mode);
        cx.update_global::<crate::gui::theme::AppTheme, _>(|theme, _| {
            theme.set_mode(mode);
        });
    }

    pub(crate) fn cycle_theme_mode(&mut self, cx: &mut Context<Self>) {
        let next = self.theme.mode.next();
        self.set_theme_mode(next, cx);
    }

    pub(crate) fn set_lang(&mut self, lang: i18n::Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.lang_combo_open = false;
        let db_path = self.db_path.clone();
        cx.background_executor()
            .spawn(async move {
                if let Ok(conn) = db::open_connection(&db_path) {
                    let _ = conn.execute(
                        "INSERT INTO metadata(key, value) VALUES('ui_lang', ?1)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        [lang.code()],
                    );
                }
            })
            .detach();
        cx.notify();
    }
}
