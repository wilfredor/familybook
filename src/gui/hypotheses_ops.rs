//! Async handlers for MRCA Hypotheses (Fase 6).

use gpui::Context;

use super::GpuiRoot;
use super::messages::DnaMsg;
use familybook::db;
use familybook::dna::mrca;

impl GpuiRoot {
    /// Generate + persist + load MRCA hypotheses for the given case.
    pub(crate) fn generate_mrca_hypotheses(
        &mut self,
        case_id: i64,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dna.hypotheses_ui.loading {
            return;
        }
        self.dna.hypotheses_ui.loading = true;
        self.dna.hypotheses_ui.loaded = false;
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
                            // Regenerate: clear stale, generate fresh, save, load.
                            mrca::clear_hypotheses(case_id, &conn)?;
                            let fresh = mrca::generate_hypotheses(case_id, &pid, &conn)?;
                            let count = fresh.len();
                            mrca::save_hypotheses(case_id, &fresh, &conn)?;
                            let payload = format!(r#"{{"count":{}}}"#, count);
                            if let Err(e) = db::case_events::append_case_event(
                                &conn,
                                case_id,
                                "hypothesis_added",
                                &payload,
                            ) {
                                log::warn!("failed to append hypothesis_added case event: {e:#}");
                            }
                            mrca::load_hypotheses(case_id, &conn)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(hypotheses) => {
                            this.handle_message(
                                DnaMsg::MrcaHypothesesLoaded {
                                    case_id,
                                    hypotheses,
                                },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("generate_mrca_hypotheses error: {e:?}");
                            this.dna.hypotheses_ui.loading = false;
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Update the status of a hypothesis and reload the list.
    pub(crate) fn set_hypothesis_status(
        &mut self,
        hypothesis_id: i64,
        status: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        // Find the case_id from the current hypotheses list.
        let case_id = self
            .dna
            .hypotheses_ui
            .hypotheses
            .first()
            .map(|h| h.case_id)
            .unwrap_or(0);
        if case_id == 0 {
            return;
        }
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            mrca::set_hypothesis_status(hypothesis_id, &status, &conn)?;
                            let event_type = match status.as_str() {
                                "accepted" => "hypothesis_accepted",
                                "rejected" => "hypothesis_rejected",
                                _ => "hypothesis_added",
                            };
                            if let Err(e) = db::case_events::append_case_event(
                                &conn, case_id, event_type, "{}",
                            ) {
                                log::warn!("failed to append {event_type} case event: {e:#}");
                            }
                            mrca::load_hypotheses(case_id, &conn)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(hypotheses) => {
                            this.handle_message(
                                DnaMsg::MrcaHypothesesLoaded {
                                    case_id,
                                    hypotheses,
                                },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("set_hypothesis_status error: {e:?}");
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
