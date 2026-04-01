use super::*;

impl GpuiRoot {
    pub(crate) fn load_db_status_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.db_status.is_some() || self.db_status_loading {
            return;
        }
        self.db_status_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            let status =
                                db::status::get_status(&conn, db_path.to_str().unwrap_or(""))?;
                            Ok::<_, anyhow::Error>(status)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.db_status_loading = false;
                        match result {
                            Ok(status) => this.db_status = Some(status),
                            Err(err) => this.set_error(format!("load status: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn find_connection(&mut self, cx: &mut Context<Self>) {
        let (Some(src), Some(tgt)) = (self.conn_source_id.clone(), self.conn_target_id.clone())
        else {
            return;
        };
        self.conn_loading = true;
        self.conn_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let src_id = src.clone();
                let tgt_id = tgt.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let conn_result =
                            db::connection::get_connection_view(&conn, &src_id, &tgt_id, 15, 3)
                                .context("get connection")?
                                .map(Arc::new);
                        Ok::<_, anyhow::Error>(conn_result)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.conn_loading = false;
                    match result {
                        Ok(conn_result) => {
                            this.conn_result = conn_result;
                        }
                        Err(err) => this.set_error(format!("relationship: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub(crate) fn find_hub_connections(&mut self, cx: &mut Context<Self>) {
        let Some(hub_id) = self.conn_hub_id.clone() else {
            return;
        };
        if self.conn_hub_people.is_empty() {
            return;
        }
        self.conn_hub_loading = true;
        self.conn_hub_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        let target_ids = self.conn_hub_people.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let entries = db::connection::get_hub_connection_view(
                            &conn,
                            &hub_id,
                            &target_ids,
                            15,
                            3,
                        )
                        .context("get hub connections")?;
                        Ok::<_, anyhow::Error>(Arc::new(entries))
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.conn_hub_loading = false;
                    match result {
                        Ok(hub_result) => {
                            this.conn_hub_result = Some(hub_result);
                        }
                        Err(err) => this.set_error(format!("hub relationship: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}
