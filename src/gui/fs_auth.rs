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
            .fs
            .fs_pending_auth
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
                        .fs
                        .fs_input_callback_url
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
                        .fs
                        .fs_input_callback_url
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
                .fs
                .fs_input_callback_url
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
        self.set_info(i18n::t(self.lang).status_fs_auth_canceled.to_string());
    }
}
