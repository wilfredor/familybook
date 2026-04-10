use gpui::Context;

use super::messages::{
    AppMessage, ExplorerMsg, HistoricalMsg, UiMsg,
};
use super::{GpuiRoot, View};

impl GpuiRoot {
    pub(crate) fn handle_explorer_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── Navigation ────────────────────────────────────────────────────
            AppMessage::Ui(UiMsg::NavigateTo(view)) | AppMessage::NavigateTo(view) => {
                // Settings is an overlay — allow it even without a project.
                if view == View::Settings {
                    self.layout.settings_open = true;
                    self.load_fs_settings_if_needed(cx);
                    cx.notify();
                    return;
                }
                if !self.workspace_active {
                    return;
                }
                self.active_view = view;
                if view == View::Map {
                    self.load_map_people_if_needed(cx);
                }
                if view == View::Anniversaries && !self.anniversaries_loaded {
                    self.handle_message(HistoricalMsg::LoadAnniversaries, cx);
                }
                cx.notify();
            }

            // ─── Person / Explorer ─────────────────────────────────────────────
            AppMessage::Explorer(ExplorerMsg::SelectPerson(pid))
            | AppMessage::SelectPerson(pid) => {
                self.select_person_from_list(pid, cx);
            }
            AppMessage::Explorer(ExplorerMsg::NavigateToPerson(pid))
            | AppMessage::NavigateToPerson(pid) => {
                self.load_person_detail_for_id(pid, cx);
            }
            AppMessage::Explorer(ExplorerMsg::NavigateBack) | AppMessage::NavigateBack => {
                self.navigate_back(cx);
            }
            AppMessage::Explorer(ExplorerMsg::NavigateForward) => {
                self.tab_navigate_forward(cx);
            }
            AppMessage::RefreshPersonDetail => {
                if let Some(pid) = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                {
                    self.load_person_detail_internal(pid, cx);
                }
            }
            AppMessage::Explorer(ExplorerMsg::BeginPersonEdit) | AppMessage::BeginPersonEdit => {
                self.begin_person_edit(cx);
            }
            AppMessage::Explorer(ExplorerMsg::CancelPersonEdit) | AppMessage::CancelPersonEdit => {
                self.cancel_person_edit(cx);
            }
            AppMessage::Explorer(ExplorerMsg::SavePersonEdit) | AppMessage::SavePersonEdit => {
                self.save_person_edits(cx);
            }
            AppMessage::Explorer(ExplorerMsg::ConfirmDeletePerson(pid))
            | AppMessage::ConfirmDeletePerson(pid) => {
                self.explorer.person_delete_confirm = Some(pid);
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DismissDeletePersonConfirm)
            | AppMessage::DismissDeletePersonConfirm => {
                self.explorer.person_delete_confirm = None;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DeletePerson(_pid))
            | AppMessage::DeletePerson(_pid) => {
                self.do_delete_person(cx);
            }

            // ─── Person tabs ────────────────────────────────────────────────────
            AppMessage::Explorer(ExplorerMsg::ClosePersonTab(idx)) => {
                self.close_person_tab(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::SwitchPersonTab(idx)) => {
                self.switch_person_tab(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::PinPersonTab(idx)) => {
                self.pin_person_tab(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::UnpinPersonTab(idx)) => {
                self.unpin_person_tab(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::CloseOtherPersonTabs(idx)) => {
                self.close_other_person_tabs(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::ClosePersonTabsToRight(idx)) => {
                self.close_person_tabs_to_right(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::ClosePersonTabsToLeft(idx)) => {
                self.close_person_tabs_to_left(idx, cx);
            }
            AppMessage::Explorer(ExplorerMsg::CloseAllPersonTabs) => {
                self.close_all_person_tabs(cx);
            }
            AppMessage::Explorer(ExplorerMsg::NextPersonTab) => {
                self.next_person_tab(cx);
            }
            AppMessage::Explorer(ExplorerMsg::PrevPersonTab) => {
                self.prev_person_tab(cx);
            }
            AppMessage::Explorer(ExplorerMsg::ReopenClosedPersonTab) => {
                self.reopen_closed_person_tab(cx);
            }
            AppMessage::Explorer(ExplorerMsg::NavigateForward) => {
                self.navigate_forward(cx);
            }

            // ─── Relationship management ────────────────────────────────────────
            // NOTE: OpenRelLinkMode was removed from AppMessage because
            // open_rel_link_mode requires a &mut Window arg that is not available
            // here. Call this.open_rel_link_mode(...) directly from view listeners.
            AppMessage::Explorer(ExplorerMsg::CloseRelLinkMode) | AppMessage::CloseRelLinkMode => {
                self.rel_link.mode = None;
                self.rel_link.input.update(cx, |i, _| i.clear());
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DoLinkExistingPerson(related_pid))
            | AppMessage::DoLinkExistingPerson(related_pid) => {
                self.do_link_existing_person(related_pid, cx);
            }
            AppMessage::ToggleHistoricalEvent(key) => {
                if self.explorer.expanded_historical_events.contains(&key) {
                    self.explorer.expanded_historical_events.remove(&key);
                } else {
                    self.explorer.expanded_historical_events.insert(key);
                }
                cx.notify();
            }
            AppMessage::HoverRelative(pid) => {
                self.explorer.hovered_relative = pid;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ConfirmDeleteRel {
                person_id,
                relation_type,
                related_person_id,
            })
            | AppMessage::ConfirmDeleteRel {
                person_id,
                relation_type,
                related_person_id,
            } => {
                self.explorer.rel_delete_confirm =
                    Some((person_id, relation_type, related_person_id));
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DismissDeleteRelConfirm)
            | AppMessage::DismissDeleteRelConfirm => {
                self.explorer.rel_delete_confirm = None;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DeleteRel {
                person_id,
                relation_type,
                related_person_id,
            })
            | AppMessage::DeleteRel {
                person_id,
                relation_type,
                related_person_id,
            } => {
                let _ = (person_id, relation_type, related_person_id);
                self.do_delete_relationship(cx);
            }

            // ─── Person form (modal) ─────────────────────────────────────────────
            AppMessage::OpenPersonForm(context) => {
                self.open_person_form(context, cx);
            }
            AppMessage::ClosePersonForm => {
                self.close_person_form(cx);
            }
            AppMessage::SubmitPersonForm => {
                self.person_form_save(cx);
            }

            // ─── People list / search ────────────────────────────────────────────
            AppMessage::SetPeopleFilter(filter) => {
                self.explorer.people_last_filter = filter;
                self.explorer.people_page = 0;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::SetPeoplePage(page))
            | AppMessage::SetPeoplePage(page) => {
                self.explorer.people_page = page;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ToggleBatchMode) | AppMessage::ToggleBatchMode => {
                self.explorer.batch_mode = !self.explorer.batch_mode;
                self.explorer.batch_selected.clear();
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchTogglePerson(pid))
            | AppMessage::BatchTogglePerson(pid) => {
                if self.explorer.batch_selected.contains(&pid) {
                    self.explorer.batch_selected.remove(&pid);
                } else {
                    self.explorer.batch_selected.insert(pid);
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchSelectAll) | AppMessage::BatchSelectAll => {
                for p in &self.explorer.person_lookup {
                    self.explorer.batch_selected.insert(p.person_id.clone());
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchClearSelection)
            | AppMessage::BatchClearSelection => {
                self.explorer.batch_selected.clear();
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchApplyDeathPlace(place))
            | AppMessage::BatchApplyDeathPlace(place) => {
                let ids: Vec<String> = self.explorer.batch_selected.iter().cloned().collect();
                let db_path = self.db_path.clone();
                let place_clone = place.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::people::batch_set_death_place(
                                        &conn,
                                        &ids,
                                        &place_clone,
                                    )
                                })
                                .await;
                            let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                                match result {
                                    Ok(n) => {
                                        this.explorer.batch_selected.clear();
                                        this.explorer.batch_mode = false;
                                        this.load_people_lookup_async(false, cx);
                                        this.load_map_people(cx);
                                        this.mark_project_dirty();
                                        this.set_info(format!(
                                            "Death place updated for {n} persons"
                                        ));
                                    }
                                    Err(e) => this.set_error(format!("batch death place: {e:#}")),
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::Explorer(ExplorerMsg::BatchMarkDeceased)
            | AppMessage::BatchMarkDeceased => {
                let ids: Vec<String> = self.explorer.batch_selected.iter().cloned().collect();
                let db_path = self.db_path.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::people::batch_mark_deceased(&conn, &ids)
                                })
                                .await;
                            let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                                match result {
                                    Ok(n) => {
                                        this.explorer.batch_selected.clear();
                                        this.explorer.batch_mode = false;
                                        this.load_people_lookup_async(false, cx);
                                        this.mark_project_dirty();
                                        this.set_info(format!("Marked {n} persons as deceased"));
                                    }
                                    Err(e) => this.set_error(format!("batch mark deceased: {e:#}")),
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }

            AppMessage::Explorer(ExplorerMsg::QuickSetBirthPlace(person_id, place))
            | AppMessage::QuickSetBirthPlace(person_id, place) => {
                let (p_name, p_gender, p_birth_date, p_death_date, p_death_place) = {
                    let Some(d) = self.explorer.person_detail.as_ref() else {
                        return;
                    };
                    if d.person.person_id != person_id {
                        return;
                    }
                    (
                        d.person.name.clone(),
                        d.person.gender.clone(),
                        d.person.birth_date.clone(),
                        d.person.death_date.clone(),
                        d.person.death_place.clone(),
                    )
                };
                let new_place = if place.trim().is_empty() {
                    None
                } else {
                    Some(place.as_str())
                };
                let profile = familybook::db::people::PersonProfileUpdate {
                    name: p_name.as_deref(),
                    gender: p_gender.as_deref(),
                    birth_date: p_birth_date.as_deref(),
                    birth_place: new_place,
                    death_date: p_death_date.as_deref(),
                    death_place: p_death_place.as_deref(),
                };
                match familybook::db::open_connection(&self.db_path).and_then(|conn| {
                    familybook::db::people::update_person_profile(&conn, &person_id, profile)
                }) {
                    Ok(()) => {
                        self.mark_project_dirty();
                        self.load_map_people(cx);
                        self.load_person_detail_for_id(person_id, cx);
                    }
                    Err(e) => {
                        self.set_error(format!("set birth place: {e:#}"));
                        cx.notify();
                    }
                }
            }
            AppMessage::Explorer(ExplorerMsg::QuickSetDeathPlace(person_id, place))
            | AppMessage::QuickSetDeathPlace(person_id, place) => {
                let (p_name, p_gender, p_birth_date, p_birth_place, p_death_date) = {
                    let Some(d) = self.explorer.person_detail.as_ref() else {
                        return;
                    };
                    if d.person.person_id != person_id {
                        return;
                    }
                    (
                        d.person.name.clone(),
                        d.person.gender.clone(),
                        d.person.birth_date.clone(),
                        d.person.birth_place.clone(),
                        d.person.death_date.clone(),
                    )
                };
                let new_place = if place.trim().is_empty() {
                    None
                } else {
                    Some(place.as_str())
                };
                let profile = familybook::db::people::PersonProfileUpdate {
                    name: p_name.as_deref(),
                    gender: p_gender.as_deref(),
                    birth_date: p_birth_date.as_deref(),
                    birth_place: p_birth_place.as_deref(),
                    death_date: p_death_date.as_deref(),
                    death_place: new_place,
                };
                match familybook::db::open_connection(&self.db_path).and_then(|conn| {
                    familybook::db::people::update_person_profile(&conn, &person_id, profile)
                }) {
                    Ok(()) => {
                        self.mark_project_dirty();
                        self.load_map_people(cx);
                        self.load_person_detail_for_id(person_id, cx);
                    }
                    Err(e) => {
                        self.set_error(format!("set death place: {e:#}"));
                        cx.notify();
                    }
                }
            }

            // ─── Places autocomplete (Fase 24) ──────────────────────────────────
            AppMessage::Explorer(ExplorerMsg::PlacesSearchBirth(query))
            | AppMessage::PlacesSearchBirth(query) => {
                if query.trim().len() >= 2 {
                    if let Ok(conn) = familybook::db::open_connection(&self.db_path) {
                        self.explorer.places_birth_suggestions =
                            familybook::db::places::search_places(&conn, &query)
                                .unwrap_or_default();
                    }
                } else {
                    self.explorer.places_birth_suggestions.clear();
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::PlacesSearchDeath(query))
            | AppMessage::PlacesSearchDeath(query) => {
                if query.trim().len() >= 2 {
                    if let Ok(conn) = familybook::db::open_connection(&self.db_path) {
                        self.explorer.places_death_suggestions =
                            familybook::db::places::search_places(&conn, &query)
                                .unwrap_or_default();
                    }
                } else {
                    self.explorer.places_death_suggestions.clear();
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::PlacesSelectBirth(text))
            | AppMessage::PlacesSelectBirth(text) => {
                self.explorer
                    .person_edit
                    .input_birth_place
                    .update(cx, |i, _| i.set_content(text));
                self.explorer.places_birth_suggestions.clear();
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::PlacesSelectDeath(text))
            | AppMessage::PlacesSelectDeath(text) => {
                self.explorer
                    .person_edit
                    .input_death_place
                    .update(cx, |i, _| i.set_content(text));
                self.explorer.places_death_suggestions.clear();
                cx.notify();
            }
            AppMessage::PlacesDismiss => {
                self.explorer.places_birth_suggestions.clear();
                self.explorer.places_death_suggestions.clear();
                cx.notify();
            }

            // ── Explorer Advanced Filters (F29) ───────────────────────────
            AppMessage::Explorer(ExplorerMsg::ToggleExplorerFilterPanel)
            | AppMessage::ToggleExplorerFilterPanel => {
                self.explorer.filter_panel_open = !self.explorer.filter_panel_open;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::SetFilterDeceased(val))
            | AppMessage::SetFilterDeceased(val) => {
                self.explorer.filter_deceased = val;
                self.explorer.people_page = 0;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::SetFilterGender(val))
            | AppMessage::SetFilterGender(val) => {
                self.explorer.filter_gender = val;
                self.explorer.people_page = 0;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ClearExplorerFilters)
            | AppMessage::ClearExplorerFilters => {
                self.explorer.filter_deceased = 0;
                self.explorer.filter_gender = None;
                self.explorer.people_page = 0;
                cx.notify();
            }

            AppMessage::Explorer(ExplorerMsg::ToggleHistoricalGroup)
            | AppMessage::ToggleHistoricalGroup => {
                if self.explorer.hist_events_loading {
                    return; // already in-flight
                }
                if self.explorer.hist_events_loaded {
                    // Just toggle expand/collapse
                    self.explorer.hist_events_expanded = !self.explorer.hist_events_expanded;
                    cx.notify();
                    return;
                }
                // First expand: load historical events then expand
                let person_id = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                    .or_else(|| self.explorer.selected_person_id.clone());
                let Some(person_id) = person_id else {
                    return;
                };
                self.explorer.hist_events_loading = true;
                self.explorer.hist_events_expanded = true; // optimistic
                cx.notify();
                let db_path = self.db_path.clone();
                let wiki_lang = self.historical.wiki_lang.clone();
                cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let pid = person_id.clone();
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let conn = familybook::db::open_connection(&db_path)?;
                                familybook::db::timeline::get_person_historical_events(&conn, &pid, &wiki_lang)
                            })
                            .await;
                        this.update(&mut cx, |this, cx| {
                            this.explorer.hist_events_loading = false;
                            match result {
                                Ok(entries) => {
                                    this.handle_message(
                                        AppMessage::HistoricalEventsLoaded(entries),
                                        cx,
                                    );
                                }
                                Err(err) => {
                                    this.explorer.hist_events_expanded = false;
                                    this.set_error(format!("load historical events: {err:#}"));
                                    cx.notify();
                                }
                            }
                        })
                        .ok();
                    }
                })
                .detach();
            }

            _ => {}
        }
    }
}
