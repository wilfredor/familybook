//! Async handlers for the Match → Tree-person linker (Fase 2).

use gpui::Context;

use super::GpuiRoot;
use super::messages::AppMessage;
use familybook::db;
use familybook::dna::tree_linker;

impl GpuiRoot {
    // ── SuggestMatchLinks ─────────────────────────────────────────────────────

    /// Loads existing candidates from the DB for `match_name`; if none, runs
    /// the scoring algorithm and saves the results.  Fires `MatchLinksLoaded`
    /// when done.
    pub(crate) fn suggest_match_links(&mut self, match_name: String, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        if self.dna.matches_ui.link_loading {
            return;
        }
        self.dna.matches_ui.link_loading = true;
        self.dna.matches_ui.link_candidates = Vec::new();
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let mn = match_name.clone();
                    let pid = person_id.clone();

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;

                            // Try loading existing candidates first.
                            let existing = tree_linker::load_saved_candidates(&mn, &pid, &conn)?;

                            let candidates = if existing.is_empty() {
                                // Run scoring and persist.
                                let fresh = tree_linker::suggest_tree_links(&mn, &pid, &conn)?;
                                tree_linker::save_candidates(&mn, &pid, &fresh, &conn)?;
                                // Reload as (candidate, status) pairs.
                                tree_linker::load_saved_candidates(&mn, &pid, &conn)?
                            } else {
                                existing
                            };

                            let status_map = tree_linker::load_all_statuses(&pid, &conn)?;
                            anyhow::Ok((candidates, status_map))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((candidates, status_map)) => {
                            this.handle_message(
                                AppMessage::MatchLinksLoaded {
                                    match_name: match_name.clone(),
                                    candidates,
                                    status_map,
                                },
                                cx,
                            );
                        }
                        Err(err) => {
                            this.dna.matches_ui.link_loading = false;
                            this.set_error(format!("link suggestion: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── AcceptMatchLink ───────────────────────────────────────────────────────

    pub(crate) fn accept_match_link(
        &mut self,
        match_name: String,
        candidate_person_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let mn = match_name.clone();
                    let cpid = candidate_person_id.clone();
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            tree_linker::accept_link(&mn, &pid, &cpid, &conn)?;
                            let candidates = tree_linker::load_saved_candidates(&mn, &pid, &conn)?;
                            let status_map = tree_linker::load_all_statuses(&pid, &conn)?;
                            anyhow::Ok((mn, candidates, status_map))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((mn, candidates, status_map)) => {
                            this.mark_project_dirty();
                            this.handle_message(
                                AppMessage::MatchLinksLoaded {
                                    match_name: mn,
                                    candidates,
                                    status_map,
                                },
                                cx,
                            );
                        }
                        Err(err) => {
                            this.set_error(format!("accept link: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── RejectMatchLink ───────────────────────────────────────────────────────

    pub(crate) fn reject_match_link(
        &mut self,
        match_name: String,
        candidate_person_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let mn = match_name.clone();
                    let cpid = candidate_person_id.clone();
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            tree_linker::reject_link(&mn, &pid, &cpid, &conn)?;
                            let candidates = tree_linker::load_saved_candidates(&mn, &pid, &conn)?;
                            let status_map = tree_linker::load_all_statuses(&pid, &conn)?;
                            anyhow::Ok((mn, candidates, status_map))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((mn, candidates, status_map)) => {
                            this.mark_project_dirty();
                            this.handle_message(
                                AppMessage::MatchLinksLoaded {
                                    match_name: mn,
                                    candidates,
                                    status_map,
                                },
                                cx,
                            );
                        }
                        Err(err) => {
                            this.set_error(format!("reject link: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── DeferMatchLinks ───────────────────────────────────────────────────────

    pub(crate) fn defer_match_links(&mut self, match_name: String, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            return;
        };
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let mn = match_name.clone();
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            tree_linker::defer_links(&mn, &pid, &conn)?;
                            let candidates = tree_linker::load_saved_candidates(&mn, &pid, &conn)?;
                            let status_map = tree_linker::load_all_statuses(&pid, &conn)?;
                            anyhow::Ok((mn, candidates, status_map))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((mn, candidates, status_map)) => {
                            this.mark_project_dirty();
                            this.handle_message(
                                AppMessage::MatchLinksLoaded {
                                    match_name: mn,
                                    candidates,
                                    status_map,
                                },
                                cx,
                            );
                        }
                        Err(err) => {
                            this.set_error(format!("defer links: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
