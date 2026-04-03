use super::*;

impl GpuiRoot {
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
                    self.push_sync_log(i18n::t(self.lang).status_fs_auth_completed.to_string());
                    self.set_info(i18n::t(self.lang).status_fs_auth_completed.to_string());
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
                        .fs
                        .fs_pending_auth
                        .clone()
                        .expect("fs_pending_auth should exist");

                    let callback = OAuthCallback {
                        code: result.code,
                        state: result.state,
                    };

                    // Validate state
                    if callback.state != pending.pkce.state {
                        self.set_error(i18n::t(self.lang).status_fs_oauth_mismatch.to_string());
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
                    self.set_info(
                        i18n::t(self.lang)
                            .status_fs_callback_disconnected
                            .to_string(),
                    );
                    return;
                }
            }
        }
    }
}
