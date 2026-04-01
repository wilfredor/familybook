use super::*;

impl GpuiRoot {
    pub(crate) fn start_fs_auth(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if self.fs.fs_auth_in_progress || self.fs.fs_pending_auth.is_some() {
            return Ok(());
        }

        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        if config.client_id.trim().is_empty() {
            anyhow::bail!(
                "Falta client_id de FamilySearch. Define FAMILYSEARCH_CLIENT_ID o fs_client_id."
            );
        }

        reqwest::Url::parse(config.redirect_uri.trim())
            .context("parse familysearch redirect uri")?;

        // Try to start callback server in background
        // If it fails, we'll use manual callback fallback
        let runtime = shared_worker_runtime()?;

        let redirect_uri_trimmed = config.redirect_uri.trim();
        eprintln!(
            "DEBUG: start_fs_auth - redirect_uri = {}",
            redirect_uri_trimmed
        );

        let listen_addr = redirect_uri_trimmed
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or("127.0.0.1:53682");

        eprintln!(
            "DEBUG: start_fs_auth - extracted listen_addr = {}",
            listen_addr
        );

        let callback_rx =
            match familybook::sync::oauth_server::start_callback_server(listen_addr, runtime) {
                Ok(rx) => {
                    log::info!("OAuth callback server started successfully");
                    Some(rx)
                }
                Err(e) => {
                    log::warn!("Failed to start OAuth callback server: {}", e);
                    log::debug!("Failed to start OAuth callback server: {}", e);
                    None
                }
            };

        let pkce = PkceChallenge::new();
        let mut auth_url = reqwest::Url::parse(config.authorization_url.trim())
            .context("parse familysearch authorization url")?;
        auth_url
            .query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &config.client_id)
            .append_pair("redirect_uri", config.redirect_uri.trim())
            .append_pair("scope", "openid offline_access")
            .append_pair("code_challenge", &pkce.code_challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &pkce.state);

        open::that_detached(auth_url.as_str()).context("open familysearch auth url")?;

        self.fs.fs_pending_auth = Some(PendingFsAuth { config, pkce });
        self.fs.fs_callback_rx = callback_rx;
        self.fs.fs_auto_callback_received = false;
        self.fs.fs_pending_auth_started = Some(std::time::Instant::now());
        self.fs.fs_input_callback_url.update(cx, |input, _| {
            input.clear();
        });

        // Start polling for OAuth callback even before user manually completes it
        self.start_fs_auth_poller(cx);
        self.push_sync_log("FamilySearch authentication started. Opening browser...".to_string());
        self.set_info(
            "Complete login in your browser. If it opens successfully, authentication will happen automatically."
                .to_string(),
        );

        Ok(())
    }

    pub(crate) fn complete_fs_auth_from_callback(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if self.fs.fs_auth_in_progress {
            return Ok(());
        }

        let pending = self
            .fs.fs_pending_auth
            .clone()
            .ok_or_else(|| anyhow!("No pending FamilySearch authentication."))?;

        // Try to get callback from server first (non-blocking check)
        let callback = if let Some(rx) = self.fs.fs_callback_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    log::info!("Callback received from OAuth server");
                    OAuthCallback {
                        code: result.code,
                        state: result.state,
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    // No callback yet, fall back to manual input
                    let callback_input = self
                        .fs.fs_input_callback_url
                        .read(cx)
                        .content()
                        .trim()
                        .to_string();

                    if callback_input.is_empty() {
                        self.fs.fs_callback_rx = Some(rx);
                        anyhow::bail!(
                            "Esperando callback del navegador o entrada manual. Por favor ingresa la URL del callback."
                        );
                    }

                    parse_oauth_callback_input(&callback_input, pending.config.redirect_uri.trim())?
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Fallback to manual
                    let callback_input = self
                        .fs.fs_input_callback_url
                        .read(cx)
                        .content()
                        .trim()
                        .to_string();

                    if callback_input.is_empty() {
                        anyhow::bail!(
                            "The callback server disconnected and there is no manual input."
                        );
                    }

                    parse_oauth_callback_input(&callback_input, pending.config.redirect_uri.trim())?
                }
            }
        } else {
            // No callback_rx, use manual input
            let callback_input = self
                .fs.fs_input_callback_url
                .read(cx)
                .content()
                .trim()
                .to_string();
            parse_oauth_callback_input(&callback_input, pending.config.redirect_uri.trim())?
        };

        if callback.state != pending.pkce.state {
            anyhow::bail!("oauth state mismatch");
        }

        self.execute_fs_token_exchange(cx, pending, callback)
    }

    pub(crate) fn execute_fs_token_exchange(
        &mut self,
        cx: &mut Context<Self>,
        pending: PendingFsAuth,
        callback: OAuthCallback,
    ) -> Result<()> {
        let runtime = shared_worker_runtime()
            .map_err(|err| anyhow!("get worker runtime for auth: {err:#}"))?;
        let db_path = self.db_path.clone();
        let (auth_tx, auth_rx) = mpsc::channel::<FsAuthEvent>();
        self.fs.fs_auth_rx = Some(auth_rx);
        self.fs.fs_auth_in_progress = true;
        self.push_sync_log("Procesando callback FamilySearch dentro de GPUI...".to_string());
        self.start_fs_auth_poller(cx);

        runtime.spawn(async move {
            let result: Result<Option<String>> = async {
                let token_response = reqwest::Client::new()
                    .post(pending.config.token_url.trim())
                    .form(&[
                        ("grant_type", "authorization_code"),
                        ("client_id", pending.config.client_id.as_str()),
                        ("code", callback.code.as_str()),
                        ("redirect_uri", pending.config.redirect_uri.trim()),
                        ("code_verifier", pending.pkce.code_verifier.as_str()),
                    ])
                    .send()
                    .await
                    .context("exchange oauth code for token")?;

                if !token_response.status().is_success() {
                    let status = token_response.status();
                    let body = token_response
                        .text()
                        .await
                        .unwrap_or_else(|_| "<body unavailable>".to_string());
                    anyhow::bail!("oauth token exchange failed ({status}): {body}");
                }

                let payload: serde_json::Value = token_response
                    .json()
                    .await
                    .context("decode oauth token payload")?;
                let access_token = payload
                    .get("access_token")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|token| !token.is_empty())
                    .map(ToString::to_string)
                    .ok_or_else(|| anyhow!("oauth response missing access_token"))?;

                let username = FamilySearchClient::new_with_base_url(
                    access_token.clone(),
                    pending.config.api_base_url.clone(),
                )
                .get_current_user_name()
                .await
                .ok()
                .flatten();

                let db_path_for_write = db_path.clone();
                let token_for_write = access_token.clone();
                let username_for_write = username.clone();
                tokio::task::spawn_blocking(move || -> Result<()> {
                    let conn = db::open_connection(&db_path_for_write)?;
                    conn.execute(
                        "INSERT INTO metadata(key, value) VALUES('fs_access_token', ?1)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        [token_for_write.as_str()],
                    )?;
                    if let Some(name) = username_for_write.as_ref() {
                        conn.execute(
                            "INSERT INTO metadata(key, value) VALUES('fs_username', ?1)
                             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                            [name.as_str()],
                        )?;
                    }
                    Ok(())
                })
                .await
                .map_err(anyhow::Error::from)??;

                Ok(username)
            }
            .await;

            match result {
                Ok(username) => {
                    let _ = auth_tx.send(FsAuthEvent::Success { username });
                }
                Err(err) => {
                    let _ = auth_tx.send(FsAuthEvent::Failed(err.to_string()));
                }
            }
        });

        Ok(())
    }

    pub(crate) fn cancel_fs_auth(&mut self, cx: &mut Context<Self>) {
        self.fs.fs_pending_auth = None;
        self.fs.fs_pending_auth_started = None;
        self.fs.fs_auth_in_progress = false;
        self.fs.fs_auth_rx = None;
        self.fs.fs_input_callback_url.update(cx, |input, _| {
            input.clear();
        });
        self.set_info("FamilySearch authentication canceled.".to_string());
    }

    pub(crate) fn drain_fs_auth_events(&mut self, cx: &mut Context<Self>) {
        while let Some(rx) = self.fs.fs_auth_rx.as_ref() {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.fs.fs_auth_rx = None;
                    self.fs.fs_auth_in_progress = false;
                    break;
                }
            };

            match event {
                FsAuthEvent::Success { username } => {
                    self.fs.fs_auth_in_progress = false;
                    self.fs.fs_auth_rx = None;
                    self.fs.fs_pending_auth = None;
                    self.fs.fs_pending_auth_started = None;
                    self.fs.fs_auto_callback_received = false;
                    self.fs.fs_input_callback_url.update(cx, |input, _| {
                        input.clear();
                    });
                    self.fs.fs_connected = true;
                    self.fs.fs_username = username.clone();
                    self.push_sync_log("FamilySearch authentication completed.".to_string());
                    self.set_info("FamilySearch authentication completed.".to_string());
                    self.sync.loading = false;
                    self.sync.loaded = false;
                    self.load_sync_snapshot_async(cx);
                }
                FsAuthEvent::Failed(err) => {
                    self.fs.fs_auth_in_progress = false;
                    self.fs.fs_auth_rx = None;
                    self.fs.fs_pending_auth_started = None;
                    self.fs.fs_auto_callback_received = false;
                    self.push_sync_log(format!("FamilySearch authentication error: {err}"));
                    self.set_error(err);
                }
            }
        }
    }

    pub(crate) fn start_fs_auth_poller(&mut self, cx: &mut Context<Self>) {
        if self.fs.fs_auth_poller_running {
            return;
        }
        self.fs.fs_auth_poller_running = true;
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let should_stop = this
                        .update(&mut cx, |this, cx| {
                            this.drain_fs_auth_events(cx);

                            // Check for auto callback
                            this.check_auto_oauth_callback(cx);

                            cx.notify();
                            !this.fs.fs_auth_in_progress
                                && this.fs.fs_auth_rx.is_none()
                                && this.fs.fs_callback_rx.is_none()
                                && this.fs.fs_pending_auth.is_none()
                        })
                        .unwrap_or(true);

                    if should_stop {
                        let _ = this.update(&mut cx, |this, _| {
                            this.fs.fs_auth_poller_running = false;
                        });
                        break;
                    }

                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                }
            }
        })
        .detach();
    }

    pub(crate) fn check_auto_oauth_callback(&mut self, cx: &mut Context<Self>) {
        eprintln!(
            "DEBUG: check_auto_oauth_callback called: fs_auth_in_progress={}, fs_pending_auth_some={}, fs_auto_callback_received={}, fs_callback_rx_some={}",
            self.fs.fs_auth_in_progress,
            self.fs.fs_pending_auth.is_some(),
            self.fs.fs_auto_callback_received,
            self.fs.fs_callback_rx.is_some()
        );
        if let Some(start) = self.fs.fs_pending_auth_started {
            eprintln!(
                "DEBUG: fs_pending_auth_started elapsed={:?}",
                start.elapsed()
            );
        }
        // If a pending auth was started, check for timeout first
        if let Some(start) = self.fs.fs_pending_auth_started {
            if !self.fs.fs_auto_callback_received
                && !self.fs.fs_auth_in_progress
                && self.fs.fs_pending_auth.is_some()
            {
                const TIMEOUT_SECS: u64 = 60;
                if start.elapsed() > Duration::from_secs(TIMEOUT_SECS) {
                    log::info!("OAuth callback timeout reached ({}s)", TIMEOUT_SECS);
                    self.push_sync_log(
                        "Tiempo de espera para callback agotado. Por favor ingresa la URL del callback manualmente o reintenta."
                            .to_string(),
                    );
                    // Clear auto-callback receiver so UI falls back to manual
                    self.fs.fs_callback_rx = None;
                    self.fs.fs_pending_auth_started = None;
                    // Note: Don't clear fs_pending_auth - allow manual callback input to continue
                    return;
                }
            }
        }

        // Check if we have a pending auth with a callback receiver
        if self.fs.fs_auth_in_progress
            || self.fs.fs_pending_auth.is_none()
            || self.fs.fs_auto_callback_received
        {
            return;
        }

        if self.fs.fs_callback_rx.is_none() {
            log::debug!("check_auto_oauth_callback: fs_callback_rx is None");
            return;
        }

        // Try to receive callback without blocking
        if let Some(rx) = self.fs.fs_callback_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    log::info!("Auto-received OAuth callback from server");
                    self.push_sync_log("Callback received automatically from browser.".to_string());

                    // Mark that we received callback automatically to prevent double-processing
                    self.fs.fs_auto_callback_received = true;

                    let pending = self
                        .fs.fs_pending_auth
                        .clone()
                        .expect("fs_pending_auth should exist");

                    let callback = OAuthCallback {
                        code: result.code,
                        state: result.state,
                    };

                    // Validate state
                    if callback.state != pending.pkce.state {
                        self.set_error("OAuth state mismatch in automatic callback".to_string());
                        return;
                    }

                    // Clear pending start timestamp — we're processing it now
                    self.fs.fs_pending_auth_started = None;

                    log::info!("State validation passed, proceeding with token exchange");
                    // Process the callback directly
                    if let Err(err) = self.execute_fs_token_exchange(cx, pending, callback) {
                        self.set_error(format!("procesar callback FamilySearch: {err:#}"));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    log::debug!("check_auto_oauth_callback: TryRecvError::Empty");
                    // Still waiting for callback, put receiver back
                    self.fs.fs_callback_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Receiver disconnected: stop waiting for auto-callback and fall back to manual input
                    log::debug!(
                        "OAuth callback receiver disconnected - falling back to manual input"
                    );
                    self.push_sync_log(
                        "The callback server disconnected. Use manual input or retry.".to_string(),
                    );
                    self.fs.fs_callback_rx = None;
                    self.fs.fs_pending_auth = None;
                    self.fs.fs_pending_auth_started = None;
                    self.set_info("The callback server disconnected. Please paste the callback URL or try connecting again.".to_string());
                    return;
                }
            }
        }
    }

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
            .fs.fs_input_client_id
            .read(cx)
            .content()
            .trim()
            .to_string();
        let authorization_url = self
            .fs.fs_input_authorization_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let token_url = self
            .fs.fs_input_token_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let redirect_uri = self
            .fs.fs_input_redirect_uri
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
        self.set_info("Sesion FamilySearch desconectada.".to_string());
        Ok(())
    }

}
