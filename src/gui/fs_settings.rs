use super::*;

impl GpuiRoot {
    pub(crate) fn load_fs_settings_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.fs.fs_config_loaded {
            return;
        }
        match self.do_load_fs_settings(cx) {
            Ok(()) => self.fs.fs_config_loaded = true,
            Err(err) => self.set_error(format!("familysearch settings: {err:#}")),
        }
        cx.notify();
    }

    pub(crate) fn do_load_fs_settings(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        self.fs.fs_config_path = config.config_path.clone();

        self.fs.fs_input_client_id.update(cx, |input, _| {
            input.set_content(config.client_id.clone());
        });
        self.fs.fs_input_authorization_url.update(cx, |input, _| {
            input.set_content(config.authorization_url.clone());
        });
        self.fs.fs_input_token_url.update(cx, |input, _| {
            input.set_content(config.token_url.clone());
        });
        self.fs.fs_input_redirect_uri.update(cx, |input, _| {
            input.set_content(config.redirect_uri.clone());
        });
        self.refresh_fs_session_state()?;
        Ok(())
    }

    pub(crate) fn save_fs_settings(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let path = self.fs.fs_config_path.clone();
        let client_id = self
            .fs
            .fs_input_client_id
            .read(cx)
            .content()
            .trim()
            .to_string();
        let authorization_url = self
            .fs
            .fs_input_authorization_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let token_url = self
            .fs
            .fs_input_token_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let redirect_uri = self
            .fs
            .fs_input_redirect_uri
            .read(cx)
            .content()
            .trim()
            .to_string();

        let form = FsConfigForm {
            client_id: client_id.clone(),
            authorization_url: authorization_url.clone(),
            token_url: token_url.clone(),
            redirect_uri: redirect_uri.clone(),
        };
        write_fs_config_file(&path, &form)?;

        let inferred_api_base_url =
            infer_fs_api_base_url_from_identity_urls(&authorization_url, &token_url)
                .unwrap_or_else(|| "https://api.familysearch.org".to_string());

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_client_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [client_id.as_str()],
        )
        .context("upsert metadata.fs_client_id")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_authorization_url', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [authorization_url.as_str()],
        )
        .context("upsert metadata.fs_authorization_url")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_token_url', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [token_url.as_str()],
        )
        .context("upsert metadata.fs_token_url")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_redirect_uri', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [redirect_uri.as_str()],
        )
        .context("upsert metadata.fs_redirect_uri")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_api_base_url', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [inferred_api_base_url.as_str()],
        )
        .context("upsert metadata.fs_api_base_url")?;

        self.set_info(format!(
            "Configuracion FamilySearch guardada en {}",
            path.display()
        ));
        Ok(())
    }

    pub(crate) fn disconnect_familysearch(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if let Some(token) = self.sync.cancel_token.as_ref() {
            token.cancel();
        }
        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        conn.execute("DELETE FROM metadata WHERE key = 'fs_access_token'", [])
            .context("delete metadata.fs_access_token")?;
        conn.execute("DELETE FROM metadata WHERE key = 'fs_username'", [])
            .context("delete metadata.fs_username")?;
        self.fs.fs_connected = false;
        self.fs.fs_username = None;
        self.reset_sync_runtime_state();
        self.sync.poller_running = false;
        self.fs.fs_pending_auth = None;
        self.fs.fs_auth_in_progress = false;
        self.fs.fs_auth_rx = None;
        self.fs.fs_auth_poller_running = false;
        self.fs.fs_auto_callback_received = false;
        self.fs.fs_input_callback_url.update(cx, |input, _| {
            input.clear();
        });
        self.set_info(i18n::t(self.lang).status_fs_disconnected.to_string());
        Ok(())
    }
}
