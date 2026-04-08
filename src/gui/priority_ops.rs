//! Async handlers for the Match Prioritizer (Fase 3).

use std::collections::{HashMap, HashSet};

use gpui::Context;

use super::GpuiRoot;
use super::messages::DnaMsg;
use familybook::db;
use familybook::dna::{analysis, clustering, match_scorer, tree_linker};

impl GpuiRoot {
    // ── RecalculateMatchPriorities ────────────────────────────────────────────

    /// (Re)compute priority scores for every match of `person_id` and persist
    /// the results to the `dna_matches.priority_score` column.
    pub(crate) fn recalculate_match_priorities(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dna.matches_ui.priorities_loading {
            return;
        }
        self.dna.matches_ui.priorities_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                let pid = person_id.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;

                            // 1. Load matches (with segments).
                            let resp = analysis::get_dna_matches(&conn, &pid)?;
                            let items = resp.items;

                            // 2. Load link status map.
                            let all_links = tree_linker::load_all_statuses(&pid, &conn)?;
                            // all_links: HashMap<match_name, top_status>
                            // We need per-match (candidate, status) to pass to scorer.
                            // Use a simplified version: just mark pending/accepted presence.
                            let links_by_name: HashMap<
                                String,
                                Vec<(familybook::dna::TreeLinkCandidate, String)>,
                            > = HashMap::new(); // full candidate list not needed for scoring

                            // Build a simplified "has_accepted / has_pending" map.
                            let mut links_simple: HashMap<
                                String,
                                Vec<(familybook::dna::TreeLinkCandidate, String)>,
                            > = HashMap::new();
                            let _ = links_by_name; // unused, we build simplified below
                            for (mn, status) in &all_links {
                                // Insert a dummy candidate entry so the scorer can detect status.
                                links_simple.entry(mn.clone()).or_default().push((
                                    familybook::dna::TreeLinkCandidate {
                                        person_id: String::new(),
                                        name: String::new(),
                                        birth_year: None,
                                        birth_place: None,
                                        score: 0.0,
                                        reason: String::new(),
                                    },
                                    status.clone(),
                                ));
                            }

                            // 3. Compute clusters.
                            let (clusters, _stats) = clustering::compute_clusters(&items, 7.0, 5.0);
                            // Build match_name → cluster_index map.
                            let mut cluster_by_name: HashMap<String, usize> = HashMap::new();
                            for (ci, cl) in clusters.iter().enumerate() {
                                for mn in &cl.match_names {
                                    cluster_by_name.insert(mn.clone(), ci);
                                }
                            }

                            // 4. Load analyzed set from DB.
                            let mut analyzed_set: HashSet<String> = HashSet::new();
                            {
                                let mut stmt = conn.prepare(
                                    "SELECT match_name FROM dna_matches \
                                     WHERE person_id = ?1 AND analyzed = 1",
                                )?;
                                let names = stmt
                                    .query_map(rusqlite::params![pid], |r| r.get::<_, String>(0))?
                                    .collect::<rusqlite::Result<Vec<_>>>()?;
                                analyzed_set.extend(names);
                            }

                            // 5. Score all matches.
                            let scored = match_scorer::score_all_matches(
                                &items,
                                &links_simple,
                                &cluster_by_name,
                                &clusters,
                                &analyzed_set,
                            );

                            // 6. Persist scores to DB.
                            {
                                let mut upd = conn.prepare(
                                    "UPDATE dna_matches SET priority_score = ?1 \
                                     WHERE person_id = ?2 AND match_name = ?3",
                                )?;
                                for (mn, sc) in &scored {
                                    if let Err(e) = upd.execute(rusqlite::params![sc.score, pid, mn]) {
                                        log::warn!("failed to update priority_score for {mn}: {e:#}");
                                    }
                                }
                            }

                            // 7. Build return maps.
                            let mut scores: HashMap<String, f32> = HashMap::new();
                            let mut reasons: HashMap<String, Vec<String>> = HashMap::new();
                            for (mn, sc) in scored {
                                scores.insert(mn.clone(), sc.score);
                                reasons.insert(mn, sc.reasons);
                            }

                            anyhow::Ok((scores, reasons, analyzed_set))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok((scores, reasons, analyzed)) => {
                            this.handle_message(
                                DnaMsg::MatchPrioritiesLoaded {
                                    person_id: person_id.clone(),
                                    scores,
                                    reasons,
                                    analyzed,
                                },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("RecalculateMatchPriorities error: {e:?}");
                            this.dna.matches_ui.priorities_loading = false;
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    // ── ToggleMatchAnalyzed ───────────────────────────────────────────────────

    /// Flip the `analyzed` flag for one match (both in DB and in-memory).
    pub(crate) fn toggle_match_analyzed(
        &mut self,
        person_id: String,
        match_name: String,
        cx: &mut Context<Self>,
    ) {
        let currently_analyzed = self.dna.matches_ui.analyzed_set.contains(&match_name);
        let new_value = if currently_analyzed { 0i64 } else { 1i64 };

        // Update in-memory immediately.
        if currently_analyzed {
            self.dna.matches_ui.analyzed_set.remove(&match_name);
        } else {
            self.dna.matches_ui.analyzed_set.insert(match_name.clone());
        }
        cx.notify();

        // Persist to DB in background and only mark the project dirty if it succeeds.
        let db_path = self.db_path.clone();
        let mn = match_name.clone();
        let pid = person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            conn.execute(
                                "UPDATE dna_matches SET analyzed = ?1 \
                                 WHERE person_id = ?2 AND match_name = ?3",
                                rusqlite::params![new_value, pid, mn],
                            )?;
                            anyhow::Ok(())
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(()) => {
                            this.mark_project_dirty();
                            this.recalculate_match_priorities(person_id, cx);
                        }
                        Err(err) => {
                            if currently_analyzed {
                                this.dna.matches_ui.analyzed_set.insert(match_name.clone());
                            } else {
                                this.dna.matches_ui.analyzed_set.remove(&match_name);
                            }
                            this.set_error(format!("toggle analyzed match: {err:#}"));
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
