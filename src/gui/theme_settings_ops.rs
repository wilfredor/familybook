use super::*;

impl GpuiRoot {
    pub(crate) fn sync_settings_input_placeholders(&mut self, cx: &mut Context<Self>) {
        let t = i18n::t(self.lang);

        self.fs.fs_input_client_id.update(cx, |input, _| {
            input.placeholder = t.fs_client_id.into();
        });
        self.fs.fs_input_authorization_url.update(cx, |input, _| {
            input.placeholder = t.fs_auth_url.into();
        });
        self.fs.fs_input_token_url.update(cx, |input, _| {
            input.placeholder = t.fs_token_url.into();
        });
        self.fs.fs_input_redirect_uri.update(cx, |input, _| {
            input.placeholder = t.fs_redirect_uri.into();
        });
        self.fs.fs_input_callback_url.update(cx, |input, _| {
            input.placeholder = t.fs_callback_placeholder.into();
        });
        self.fs.settings_root_input.update(cx, |input, _| {
            input.placeholder = t.root_person_id_placeholder.into();
        });
        self.settings_search_input.update(cx, |input, _| {
            input.placeholder = t.settings_search_placeholder.into();
        });
    }

    pub(crate) fn set_theme_mode(
        &mut self,
        mode: crate::gui::theme::ThemeMode,
        cx: &mut Context<Self>,
    ) {
        self.theme.set_mode(mode);
        self.layout.theme_combo_open = false;
        cx.set_global(self.theme.mode);
        cx.update_global::<crate::gui::theme::AppTheme, _>(|theme, _| {
            theme.set_mode(mode);
        });
        // Pre-rasterize the map for the new theme so it's ready when user opens Map.
        self.warmup_map_image(cx);
    }

    pub(crate) fn cycle_theme_mode(&mut self, cx: &mut Context<Self>) {
        let next = self.theme.mode.next();
        self.set_theme_mode(next, cx);
    }

    pub(crate) fn set_lang(&mut self, lang: i18n::Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.layout.lang_combo_open = false;
        self.sync_settings_input_placeholders(cx);
        // Rebuild the native menu bar in the new language.
        cx.set_menus(super::app_wiring::build_menus(lang));
        let db_path = self.db_path.clone();
        let new_lang_code = lang.code().to_string();
        cx.background_executor()
            .spawn(async move {
                if let Ok(conn) = db::open_connection(&db_path) {
                    if let Err(e) = familybook::db::metadata::set(&conn, "ui_lang", &new_lang_code) {
                        log::warn!("failed to persist ui_lang: {e:#}");
                    }
                    // If stored historical events are in a different language, purge them
                    // so the next sync re-downloads in the new language.
                    let stored_lang =
                        familybook::db::metadata::get(&conn, "historical_events_lang")
                            .ok()
                            .flatten()
                            .unwrap_or_default();
                    if !stored_lang.is_empty() && stored_lang != new_lang_code {
                        if let Err(e) = familybook::db::events::delete_service_events(&conn) {
                            log::warn!("purge historical service events on lang change: {e:#}");
                        } else {
                            if let Err(e) = familybook::db::metadata::set(&conn, "historical_events_lang", "") {
                                log::warn!("failed to clear historical_events_lang: {e:#}");
                            }
                        }
                    }
                }
            })
            .detach();
        // Reset the loaded flag so events reload on next visit.
        self.historical.loaded = false;
        cx.notify();
    }
}
