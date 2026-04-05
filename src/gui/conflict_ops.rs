//! Async handlers for the Conflict Detector (Fase 5).

use gpui::Context;

use super::GpuiRoot;
use super::messages::AppMessage;
use familybook::db;
use familybook::dna::conflict_detector;

impl GpuiRoot {
    /// Run conflict detection for `person_id` and persist new conflicts.
    ///
    /// Loads the resulting conflict list back into `conflicts_ui`.
    pub(crate) fn run_conflict_detection(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dna.conflicts_ui.loading {
            return;
        }
        self.dna.conflicts_ui.loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            let detected =
                                conflict_detector::detect_tree_dna_conflicts(&pid, &conn)?;
                            conflict_detector::save_conflicts(&pid, &detected, &conn)?;
                            conflict_detector::load_conflicts(&pid, &conn)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(conflicts) => {
                            this.handle_message(
                                AppMessage::ConflictsLoaded {
                                    person_id: person_id.clone(),
                                    conflicts,
                                },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("run_conflict_detection error: {e:?}");
                            this.dna.conflicts_ui.loading = false;
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Set the status of a conflict and reload the list.
    pub(crate) fn set_conflict_status(
        &mut self,
        conflict_id: i64,
        status: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let person_id = match self.dna.person_id.clone() {
            Some(p) => p,
            None => return,
        };
        let pid = person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            conflict_detector::set_conflict_status(conflict_id, &status, &conn)?;
                            conflict_detector::load_conflicts(&pid, &conn)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(conflicts) => {
                            this.handle_message(
                                AppMessage::ConflictsLoaded {
                                    person_id: person_id.clone(),
                                    conflicts,
                                },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("set_conflict_status error: {e:?}");
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
