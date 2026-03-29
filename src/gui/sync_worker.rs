use super::*;

impl GpuiRoot {
    pub(super) fn load_sync_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.sync_loading {
            return;
        }
        self.load_sync_snapshot_async(cx);
    }

    pub(super) fn metadata_value(conn: &rusqlite::Connection, key: &str) -> Option<String> {
        conn.query_row(
            "SELECT value FROM metadata WHERE key = ?1 LIMIT 1",
            [key],
            |row| row.get(0),
        )
        .ok()
    }

    pub(super) fn load_fs_session_snapshot_from_conn(conn: &rusqlite::Connection) -> FsSessionSnapshot {
        FsSessionSnapshot {
            token: Self::metadata_value(conn, "fs_access_token"),
            username: Self::metadata_value(conn, "fs_username"),
        }
    }

    pub(super) fn load_fs_session_snapshot(db_path: &Path) -> Result<FsSessionSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        Ok(Self::load_fs_session_snapshot_from_conn(&conn))
    }

    pub(super) fn apply_fs_session_snapshot(&mut self, snapshot: FsSessionSnapshot) {
        self.fs_connected = snapshot.is_connected();
        self.fs_username = snapshot.username;
    }

    pub(super) fn load_sync_snapshot(db_path: &Path) -> Result<SyncSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let runs = db::sync::list_sync_runs(&conn, 20).context("list sync runs")?;
        let queue = db::sync::list_sync_queue(&conn, 9999).context("list sync queue")?;
        let stub_count = db::runs::get_stub_count(&conn).context("get stub count")?;
        let fs_session = Self::load_fs_session_snapshot_from_conn(&conn);

        Ok(SyncSnapshot {
            runs,
            queue_count: queue.len(),
            stub_count,
            fs_connected: fs_session.is_connected(),
            fs_username: fs_session.username,
        })
    }

    pub(super) fn load_sync_snapshot_async(&mut self, cx: &mut Context<Self>) {
        self.sync_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_sync_snapshot(&db_path) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.sync_loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.sync_runs = snapshot.runs;
                            this.sync_queue_count = snapshot.queue_count;
                            this.sync_stub_count = snapshot.stub_count;
                            this.fs_connected = snapshot.fs_connected;
                            this.fs_username = snapshot.fs_username;
                            this.sync_loaded = true;
                        }
                        Err(err) => this.set_error(format!("sync: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub(super) fn refresh_fs_session_state(&mut self) -> Result<()> {
        let snapshot = Self::load_fs_session_snapshot(&self.db_path)?;
        self.apply_fs_session_snapshot(snapshot);
        Ok(())
    }

    pub(super) fn load_fs_token_for_worker(&self) -> Result<String> {
        let session = Self::load_fs_session_snapshot(&self.db_path)?;
        session
            .token
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| anyhow!("No hay token FamilySearch. Conecta la cuenta primero."))
    }

    pub(super) fn load_fs_api_base_url_for_worker(&self) -> Result<String> {
        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        Ok(config.api_base_url)
    }

    pub(super) fn enqueue_stub_sync_queue(db_path: &Path, limit: usize) -> Result<(usize, usize)> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let stub_total_raw = db::runs::get_stub_count(&conn).context("get stub count")?;
        if stub_total_raw <= 0 {
            return Ok((0, 0));
        }

        let stub_total = usize::try_from(stub_total_raw).unwrap_or(usize::MAX);
        let stub_ids = db::runs::list_stub_person_ids(&conn, limit).context("list stub ids")?;
        let enqueued = db::sync::enqueue_persons_for_sync(&conn, &stub_ids, 100)
            .context("enqueue stub persons")?;

        Ok((stub_total, enqueued))
    }

    pub(crate) fn sync_single_person(&mut self, person_id: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        match db::open_connection(&db_path) {
            Err(e) => {
                self.set_error(format!("No se pudo abrir la base de datos: {e:#}"));
                return;
            }
            Ok(conn) => {
                let ids = vec![person_id.clone()];
                match db::sync::enqueue_persons_for_sync(&conn, &ids, 1) {
                    Err(e) => {
                        self.set_error(format!("Error al encolar persona: {e:#}"));
                        return;
                    }
                    Ok(_) => {}
                }
            }
        }

        self.syncing_person_ids.insert(person_id.clone());

        if self.sync_running {
            cx.notify();
        } else {
            if let Err(e) = self.start_sync_worker(FsWorkerMode::Sync, cx) {
                self.syncing_person_ids.remove(&person_id);
                self.set_error(format!("No se pudo iniciar la sincronización: {e:#}"));
            }
        }
    }

    pub(super) fn push_sync_log(&mut self, summary: impl Into<String>) {
        let id = self.sync_log_next_id;
        self.sync_log_next_id = self.sync_log_next_id.saturating_add(1);
        self.sync_log.push(SyncLogEntry {
            id,
            summary: summary.into(),
        });
    }

    pub(super) fn reset_sync_runtime_state(&mut self) {
        self.sync_running = false;
        self.sync_worker_mode = None;
        self.sync_cancel_token = None;
        self.sync_progress_rx = None;
    }

    pub(super) fn handle_sync_worker_done(
        &mut self,
        mode: Option<FsWorkerMode>,
        count: u32,
        cx: &mut Context<Self>,
    ) {
        self.reset_sync_runtime_state();
        if self.sync_progress_total > 0 {
            self.sync_progress_completed = self.sync_progress_total;
        }
        self.push_sync_log(match mode {
            Some(FsWorkerMode::ImportTree) => {
                format!("Importacion FamilySearch completada ({count} personas).")
            }
            Some(FsWorkerMode::StubSync) => {
                format!("Sync de perfiles faltantes completado ({count} personas).")
            }
            _ => format!("Sincronizacion completada ({count} personas)."),
        });

        // If we were syncing specific persons from the detail view, reload the detail.
        let had_person_syncs = !self.syncing_person_ids.is_empty();
        self.syncing_person_ids.clear();

        self.sync_loading = false;
        self.sync_loaded = false;
        self.load_sync_snapshot_async(cx);
        self.load_people_lookup_async(true, cx);

        if had_person_syncs {
            if count == 0 {
                // Sync ran but fetched nothing — most likely the FamilySearch token expired.
                self.set_error(
                    "No se pudieron obtener los datos de FamilySearch. \
                     El token puede haber expirado — ve a Sincronización para reconectarte."
                        .to_string(),
                );
            }
            // Reload the currently open person detail so names appear immediately.
            if let Some(pid) = self
                .person_detail
                .as_ref()
                .map(|d| d.person.person_id.clone())
            {
                self.load_person_detail_for_id(pid, cx);
            }
            // Start a follow-up sync pass in case the person was enqueued while a previous sync
            // was already running (the running sync's batch would have been fetched before the
            // new item was inserted, so it wouldn't have been included in that run).
            // If nothing is pending this returns Done(0) immediately and has no visible effect.
            let _ = self.start_sync_worker(FsWorkerMode::Sync, cx);
        }

        if matches!(mode, Some(FsWorkerMode::ImportTree)) {
            let import_root = self
                .sync_input_root
                .read(cx)
                .content()
                .trim()
                .to_uppercase();
            if !import_root.is_empty() {
                self.selected_person_id = Some(import_root.clone());
                self.load_tree_for_root_async(import_root, true, cx);
            }
        }
    }

    pub(super) fn handle_sync_worker_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.reset_sync_runtime_state();
        self.syncing_person_ids.clear();
        self.push_sync_log(format!("Error en proceso de sync: {error}"));
        self.set_error(error);
        self.sync_loading = false;
        self.sync_loaded = false;
        self.load_sync_snapshot_async(cx);
    }

    pub(super) fn start_sync_worker(&mut self, mode: FsWorkerMode, cx: &mut Context<Self>) -> Result<()> {
        if self.sync_running {
            return Ok(());
        }

        if mode == FsWorkerMode::StubSync {
            let (stub_total, enqueued) = Self::enqueue_stub_sync_queue(&self.db_path, 5000)
                .context("encolar perfiles faltantes")?;
            if stub_total == 0 {
                self.set_info("No hay perfiles faltantes para sincronizar.");
                cx.notify();
                return Ok(());
            }
            if enqueued > 0 {
                self.set_info(format!(
                    "Perfiles faltantes encolados: {enqueued} de {stub_total}."
                ));
            } else {
                self.set_info(format!(
                    "Perfiles faltantes detectados ({stub_total}), pero ya estaban en cola."
                ));
            }
            self.push_sync_log(format!(
                "Stub sync preparado: {stub_total} faltantes, {enqueued} encolados."
            ));
        }

        let token = self.load_fs_token_for_worker()?;
        let api_base_url = self.load_fs_api_base_url_for_worker()?;
        let request = if mode == FsWorkerMode::ImportTree {
            let fallback_root = self.root_person_id.trim().to_uppercase();
            let root = self
                .sync_input_root
                .read(cx)
                .content()
                .trim()
                .to_uppercase();
            let root_person_id = if root.is_empty() { fallback_root } else { root };
            if root_person_id.is_empty() {
                anyhow::bail!("Define Person ID raiz para la importacion.");
            }
            Some(TreeImportRequest {
                root_person_id: root_person_id.clone(),
                ancestors_generations: parse_generation_input(
                    self.sync_input_ancestors.read(cx).content(),
                    4,
                ),
                collateral_generations: parse_generation_input(
                    self.sync_input_collateral.read(cx).content(),
                    2,
                ),
                descendants_generations: parse_generation_input(
                    self.sync_input_descendants.read(cx).content(),
                    3,
                ),
            })
        } else {
            None
        };

        let db_path = self.db_path.clone();
        let assets_path_for_sync = self.assets_path.clone();
        let cancel_token = CancellationToken::new();
        let cancel_for_worker = cancel_token.clone();
        let (progress_tx, progress_rx) = mpsc::channel::<SyncProgressEvent>();
        self.sync_progress_rx = Some(progress_rx);
        self.sync_cancel_token = Some(cancel_token);
        self.sync_running = true;
        self.sync_worker_mode = Some(mode);
        self.sync_log_autoscroll = true;
        self.sync_progress_completed = 0;
        self.sync_progress_total = 0;
        self.sync_progress_detail = match mode {
            FsWorkerMode::ImportTree => "Preparando importacion...".to_string(),
            FsWorkerMode::StubSync => "Preparando sync de perfiles faltantes...".to_string(),
            FsWorkerMode::Sync => "Preparando sincronizacion...".to_string(),
        };
        self.push_sync_log(self.sync_progress_detail.clone());
        self.start_sync_poller(cx);

        let runtime = match shared_worker_runtime() {
            Ok(runtime) => runtime,
            Err(err) => {
                self.reset_sync_runtime_state();
                self.sync_poller_running = false;
                return Err(anyhow!("obtener runtime worker para sync: {err:#}"));
            }
        };

        runtime.spawn(async move {
            let (worker_tx, mut worker_rx) =
                tokio::sync::mpsc::unbounded_channel::<SyncProgressEvent>();
            let progress_tx_for_forward = progress_tx.clone();
            let forward = tokio::spawn(async move {
                while let Some(event) = worker_rx.recv().await {
                    let _ = progress_tx_for_forward.send(event);
                }
            });

            let provider: std::sync::Arc<dyn familybook::sync::provider::PersonDataProvider> =
                std::sync::Arc::new(
                    familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                        token,
                        api_base_url,
                    ),
                );
            let result = match request {
                Some(request) => familybook::sync::tree_import::run_tree_import_worker(
                    db_path,
                    provider,
                    assets_path_for_sync,
                    request,
                    worker_tx.clone(),
                    cancel_for_worker,
                )
                .await
                .map(|_| ()),
                None => familybook::sync::queue::run_sync_worker(
                    db_path,
                    provider,
                    assets_path_for_sync,
                    worker_tx.clone(),
                    cancel_for_worker,
                )
                .await
                .map(|_| ()),
            };

            if let Err(err) = result {
                let _ = progress_tx.send(SyncProgressEvent::Failed(err.to_string()));
            }
            drop(worker_tx);
            let _ = forward.await;
        });

        Ok(())
    }

    pub(super) fn request_stop_sync_worker(&mut self) {
        if let Some(token) = self.sync_cancel_token.as_ref() {
            token.cancel();
            self.push_sync_log("Solicitud de detencion enviada al proceso activo.");
        }
    }

    pub(super) fn drain_sync_progress_events(&mut self, cx: &mut Context<Self>) {
        let mut received_done = false;
        while let Some(rx) = self.sync_progress_rx.as_ref() {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.sync_progress_rx = None;
                    // Worker exited without sending Done/Failed (panic or early drop).
                    // Treat it as a completion so syncing_person_ids is cleared and UI resets.
                    let mode = self.sync_worker_mode;
                    self.handle_sync_worker_done(mode, 0, cx);
                    received_done = true;
                    break;
                }
            };

            match event {
                SyncProgressEvent::Line(line) => {
                    self.push_sync_log(line);
                }
                SyncProgressEvent::Progress {
                    completed,
                    total,
                    detail,
                } => {
                    self.sync_progress_completed = completed;
                    self.sync_progress_total = total;
                    self.sync_progress_detail = detail;
                }
                SyncProgressEvent::Done(count) => {
                    let mode = self.sync_worker_mode;
                    self.handle_sync_worker_done(mode, count, cx);
                    received_done = true;
                }
                SyncProgressEvent::Failed(err) => {
                    self.handle_sync_worker_failed(err, cx);
                    received_done = true;
                }
            }
        }

        if received_done {
            self.sync_poller_running = false;
        }
    }

    pub(super) fn start_sync_poller(&mut self, cx: &mut Context<Self>) {
        if self.sync_poller_running {
            return;
        }
        self.sync_poller_running = true;
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let should_stop = this
                        .update(&mut cx, |this, cx| {
                            this.drain_sync_progress_events(cx);
                            cx.notify();
                            !this.sync_running && this.sync_progress_rx.is_none()
                        })
                        .unwrap_or(true);

                    if should_stop {
                        let _ = this.update(&mut cx, |this, _| {
                            this.sync_poller_running = false;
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
}
