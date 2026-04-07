use super::*;

impl GpuiRoot {
    /// Asynchronously load (person_id, birth_place, death_place) rows for the map view.
    pub(crate) fn load_map_people_async(&mut self, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        cx.spawn(
            |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            familybook::db::people::list_people_for_map(&conn)
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        match result {
                            Ok(rows) => {
                                this.map_people = rows;
                                this.map_people_loaded = true;
                            }
                            Err(e) => {
                                log::warn!("load map people failed: {e:#}");
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
