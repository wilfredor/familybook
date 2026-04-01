use super::*;

impl GpuiRoot {
    pub(crate) fn load_sync_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.sync.loading {
            return;
        }
        self.load_sync_snapshot_async(cx);
    }

    pub(crate) fn metadata_value(conn: &rusqlite::Connection, key: &str) -> Option<String> {
        conn.query_row(
            "SELECT value FROM metadata WHERE key = ?1 LIMIT 1",
            [key],
            |row| row.get(0),
        )
        .ok()
    }

    pub(crate) fn load_fs_session_snapshot_from_conn(conn: &rusqlite::Connection) -> FsSessionSnapshot {
        FsSessionSnapshot {
            token: Self::metadata_value(conn, "fs_access_token"),
            username: Self::metadata_value(conn, "fs_username"),
        }
    }

    pub(crate) fn load_fs_session_snapshot(db_path: &Path) -> Result<FsSessionSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        Ok(Self::load_fs_session_snapshot_from_conn(&conn))
    }

    pub(crate) fn apply_fs_session_snapshot(&mut self, snapshot: FsSessionSnapshot) {
        self.fs.fs_connected = snapshot.is_connected();
        self.fs.fs_username = snapshot.username;
    }

    pub(crate) fn load_sync_snapshot(db_path: &Path) -> Result<SyncSnapshot> {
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

    pub(crate) fn load_sync_snapshot_async(&mut self, cx: &mut Context<Self>) {
        self.sync.loading = true;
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
                    this.sync.loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.sync.runs = snapshot.runs;
                            this.sync.queue_count = snapshot.queue_count;
                            this.sync.stub_count = snapshot.stub_count;
                            this.fs.fs_connected = snapshot.fs_connected;
                            this.fs.fs_username = snapshot.fs_username;
                            this.sync.loaded = true;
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

    pub(crate) fn refresh_fs_session_state(&mut self) -> Result<()> {
        let snapshot = Self::load_fs_session_snapshot(&self.db_path)?;
        self.apply_fs_session_snapshot(snapshot);
        Ok(())
    }

    pub(crate) fn load_fs_token_for_worker(&self) -> Result<String> {
        let session = Self::load_fs_session_snapshot(&self.db_path)?;
        session
            .token
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| anyhow!("No FamilySearch token. Connect your account first."))
    }

    pub(crate) fn load_fs_api_base_url_for_worker(&self) -> Result<String> {
        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        Ok(config.api_base_url)
    }

    pub(crate) fn enqueue_stub_sync_queue(db_path: &Path, limit: usize) -> Result<(usize, usize)> {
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
                self.set_error(format!("Could not open database: {e:#}"));
                return;
            }
            Ok(conn) => {
                let ids = vec![person_id.clone()];
                match db::sync::enqueue_persons_for_sync(&conn, &ids, 1) {
                    Err(e) => {
                        self.set_error(format!("Error queueing person: {e:#}"));
                        return;
                    }
                    Ok(_) => {}
                }
            }
        }

        self.sync.syncing_person_ids.insert(person_id.clone());

        if self.sync.running {
            cx.notify();
        } else {
            if let Err(e) = self.start_sync_worker(FsWorkerMode::Sync, cx) {
                self.sync.syncing_person_ids.remove(&person_id);
                self.set_error(format!("Could not start sync: {e:#}"));
            }
        }
    }

    pub(crate) fn push_sync_log(&mut self, summary: impl Into<String>) {
        let id = self.sync.log_next_id;
        self.sync.log_next_id = self.sync.log_next_id.saturating_add(1);
        self.sync.log.push(SyncLogEntry {
            id,
            summary: summary.into(),
        });
    }

    pub(crate) fn reset_sync_runtime_state(&mut self) {
        self.sync.running = false;
        self.sync.worker_mode = None;
        self.sync.cancel_token = None;
        self.sync.progress_rx = None;
    }

    pub(crate) fn handle_sync_worker_done(
        &mut self,
        mode: Option<FsWorkerMode>,
        count: u32,
        cx: &mut Context<Self>,
    ) {
        self.reset_sync_runtime_state();
        if self.sync.progress_total > 0 {
            self.sync.progress_completed = self.sync.progress_total;
        }
        self.push_sync_log(match mode {
            Some(FsWorkerMode::ImportTree) => {
                format!("FamilySearch import completed ({count} people).")
            }
            Some(FsWorkerMode::StubSync) => {
                format!("Missing profile sync completed ({count} people).")
            }
            _ => format!("Sync completed ({count} people)."),
        });

        // If we were syncing specific persons from the detail view, reload the detail.
        let had_person_syncs = !self.sync.syncing_person_ids.is_empty();
        self.sync.syncing_person_ids.clear();

        self.sync.loading = false;
        self.sync.loaded = false;
        self.load_sync_snapshot_async(cx);
        self.load_people_lookup_async(true, cx);

        if had_person_syncs {
            if count == 0 {
                // Sync ran but fetched nothing — most likely the FamilySearch token expired.
                self.set_error(
                    "Could not retrieve FamilySearch data. \
                     The token may have expired - go to Sync to reconnect."
                        .to_string(),
                );
            }
            // Reload the currently open person detail so names appear immediately.
            if let Some(pid) = self
                .explorer.person_detail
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
                .sync.input_root
                .read(cx)
                .content()
                .trim()
                .to_uppercase();
            if !import_root.is_empty() {
                self.explorer.selected_person_id = Some(import_root.clone());
                self.load_tree_for_root_async(import_root, true, cx);
            }
        }
    }

    pub(crate) fn handle_sync_worker_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.reset_sync_runtime_state();
        self.sync.syncing_person_ids.clear();
        self.push_sync_log(format!("Error in sync process: {error}"));
        self.set_error(error);
        self.sync.loading = false;
        self.sync.loaded = false;
        self.load_sync_snapshot_async(cx);
    }

    pub(crate) fn start_sync_worker(&mut self, mode: FsWorkerMode, cx: &mut Context<Self>) -> Result<()> {
        if self.sync.running {
            return Ok(());
        }

        if mode == FsWorkerMode::StubSync {
            let (stub_total, enqueued) = Self::enqueue_stub_sync_queue(&self.db_path, 5000)
                .context("enqueue missing profiles")?;
            if stub_total == 0 {
                self.set_info("No missing profiles to sync.");
                cx.notify();
                return Ok(());
            }
            if enqueued > 0 {
                self.set_info(format!(
                    "Missing profiles queued: {enqueued} of {stub_total}."
                ));
            } else {
                self.set_info(format!(
                    "Missing profiles detected ({stub_total}), but they were already in queue."
                ));
            }
            self.push_sync_log(format!(
                "Stub sync prepared: {stub_total} missing, {enqueued} queued."
            ));
        }

        let token = self.load_fs_token_for_worker()?;
        let api_base_url = self.load_fs_api_base_url_for_worker()?;
        let provider: std::sync::Arc<dyn familybook::sync::provider::PersonDataProvider> =
            std::sync::Arc::new(
                familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                    token,
                    api_base_url,
                ),
            );

        let request = if mode == FsWorkerMode::ImportTree {
            let fallback_root = self.explorer.root_person_id.trim().to_uppercase();
            let root = self
                .sync.input_root
                .read(cx)
                .content()
                .trim()
                .to_uppercase();
            let root_person_id = if root.is_empty() { fallback_root } else { root };
            if root_person_id.is_empty() {
                anyhow::bail!("Define a root Person ID for import.");
            }
            Some(TreeImportRequest {
                root_person_id: root_person_id.clone(),
                ancestors_generations: parse_generation_input(
                    self.sync.input_ancestors.read(cx).content(),
                    4,
                ),
                collateral_generations: parse_generation_input(
                    self.sync.input_collateral.read(cx).content(),
                    2,
                ),
                descendants_generations: parse_generation_input(
                    self.sync.input_descendants.read(cx).content(),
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
        self.sync.progress_rx = Some(progress_rx);
        self.sync.cancel_token = Some(cancel_token);
        self.sync.running = true;
        self.sync.worker_mode = Some(mode);
        self.sync.progress_completed = 0;
        self.sync.progress_total = 0;
        self.sync.progress_detail = match mode {
            FsWorkerMode::ImportTree => "Preparing import...".to_string(),
            FsWorkerMode::StubSync => "Preparing missing profile sync...".to_string(),
            FsWorkerMode::Sync => "Preparing sync...".to_string(),
        };
        self.push_sync_log(self.sync.progress_detail.clone());
        self.start_sync_poller(cx);

        let runtime = match shared_worker_runtime() {
            Ok(runtime) => runtime,
            Err(err) => {
                self.reset_sync_runtime_state();
                self.sync.poller_running = false;
                return Err(anyhow!("get worker runtime for sync: {err:#}"));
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

            let result = match request {
                Some(request) => familybook::sync::tree_import::run_tree_import_worker(
                    db_path,
                    provider.clone(),
                    assets_path_for_sync,
                    request,
                    worker_tx.clone(),
                    cancel_for_worker,
                )
                .await
                .map(|_| ()),
                None => familybook::sync::queue::run_sync_worker(
                    db_path,
                    provider.clone(),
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

    pub(crate) fn request_stop_sync_worker(&mut self) {
        if let Some(token) = self.sync.cancel_token.as_ref() {
            token.cancel();
            self.push_sync_log("Stop request sent to the active process.");
        }
    }

    pub(crate) fn drain_sync_progress_events(&mut self, cx: &mut Context<Self>) {
        let mut received_done = false;
        while let Some(rx) = self.sync.progress_rx.as_ref() {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.sync.progress_rx = None;
                    // Worker exited without sending Done/Failed (panic or early drop).
                    // Treat it as a completion so syncing_person_ids is cleared and UI resets.
                    let mode = self.sync.worker_mode;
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
                    self.sync.progress_completed = completed;
                    self.sync.progress_total = total;
                    self.sync.progress_detail = detail;
                }
                SyncProgressEvent::Done(count) => {
                    let mode = self.sync.worker_mode;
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
            self.sync.poller_running = false;
        }
    }

    pub(crate) fn start_sync_poller(&mut self, cx: &mut Context<Self>) {
        if self.sync.poller_running {
            return;
        }
        self.sync.poller_running = true;
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let should_stop = this
                        .update(&mut cx, |this, cx| {
                            this.drain_sync_progress_events(cx);
                            cx.notify();
                            !this.sync.running && this.sync.progress_rx.is_none()
                        })
                        .unwrap_or(true);

                    if should_stop {
                        let _ = this.update(&mut cx, |this, _| {
                            this.sync.poller_running = false;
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
