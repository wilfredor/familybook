//! Async handlers for Research Cases (Fase 4).

use gpui::Context;

use super::GpuiRoot;
use super::messages::AppMessage;
use familybook::db;

impl GpuiRoot {
    pub(crate) fn load_cases_for_person(
        &mut self,
        person_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dna.cases_ui.loading {
            return;
        }
        self.dna.cases_ui.loading = true;
        self.dna.cases_ui.loaded = false;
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
                            db::cases::list_cases_for_person(&conn, &pid)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(cases) => {
                            this.handle_message(
                                AppMessage::CasesLoaded {
                                    person_id: person_id.clone(),
                                    cases,
                                },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("load_cases_for_person error: {e:?}");
                            this.dna.cases_ui.loading = false;
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn create_case(
        &mut self,
        person_id: String,
        title: String,
        objective: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        let t = title.clone();
        let o = objective.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            let id = db::cases::create_case(&conn, &pid, &t, &o)?;
                            // Reload the created case
                            let cases = db::cases::list_cases_for_person(&conn, &pid)?;
                            let case = cases
                                .into_iter()
                                .find(|c| c.id == id)
                                .ok_or_else(|| anyhow::anyhow!("case not found after insert"))?;
                            anyhow::Ok(case)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(case) => {
                            this.handle_message(AppMessage::CaseCreated { case }, cx);
                        }
                        Err(e) => {
                            this.dna.cases_ui.form_error = Some(format!("{e:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn set_case_status_async(
        &mut self,
        case_id: i64,
        status: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let s = status.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::cases::set_case_status(&conn, case_id, &s)?;
                            anyhow::Ok(())
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(()) => {
                            if let Some(case) =
                                this.dna.cases_ui.cases.iter_mut().find(|case| case.id == case_id)
                            {
                                case.status = status.clone();
                            }
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(err) => {
                            this.set_error(format!("set case status: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn load_case_matches(
        &mut self,
        case_id: i64,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::cases::list_case_matches(&conn, case_id)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(matches) => {
                            this.handle_message(
                                AppMessage::CaseMatchesLoaded { case_id, matches },
                                cx,
                            );
                        }
                        Err(e) => {
                            log::error!("load_case_matches error: {e:?}");
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn add_match_to_case_async(
        &mut self,
        case_id: i64,
        match_name: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let mn = match_name.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::cases::add_match_to_case(&conn, case_id, &mn, "")?;
                            anyhow::Ok(())
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(()) => {
                            if !this
                                .dna
                                .cases_ui
                                .case_matches
                                .iter()
                                .any(|(existing, _)| existing == &match_name)
                            {
                                this.dna
                                    .cases_ui
                                    .case_matches
                                    .push((match_name.clone(), String::new()));
                            }
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(err) => {
                            this.set_error(format!("add match to case: {err:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn remove_match_from_case_async(
        &mut self,
        case_id: i64,
        match_name: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let mn = match_name.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::cases::remove_match_from_case(&conn, case_id, &mn)?;
                            anyhow::Ok(())
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(()) => {
                            this.dna
                                .cases_ui
                                .case_matches
                                .retain(|(existing, _)| existing != &match_name);
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(err) => {
                            this.set_error(format!("remove match from case: {err:#}"));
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
