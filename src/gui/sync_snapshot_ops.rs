use super::*;

impl GpuiRoot {
    pub(crate) fn load_sync_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.sync.loading || self.sync.loaded {
            return;
        }
        self.load_sync_snapshot_async(cx);
    }

    pub(crate) fn load_fs_session_snapshot_from_conn(
        conn: &rusqlite::Connection,
    ) -> FsSessionSnapshot {
        FsSessionSnapshot {
            token: familybook::db::metadata::get(conn, "fs_access_token")
                .ok()
                .flatten(),
            username: familybook::db::metadata::get(conn, "fs_username")
                .ok()
                .flatten(),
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
        let queue_count = db::sync::count_sync_queue(&conn).context("count sync queue")?;
        let stub_count = db::runs::get_stub_count(&conn).context("get stub count")?;
        let fs_session = Self::load_fs_session_snapshot_from_conn(&conn);

        Ok(SyncSnapshot {
            runs,
            queue_count,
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
}
