use super::*;
use crate::gui::views::tree::extract_year_from_text;

impl GpuiRoot {
    pub(crate) fn load_person_detail_snapshot(
        db_path: &Path,
        person_id: &str,
    ) -> Result<PersonDetailSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let detail = db::person_detail::get_person_detail(&conn, person_id)
            .context("get person detail")?
            .map(Arc::new);
        let media = match familybook::db::media::list_person_media(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_media failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let notes = match familybook::db::media::list_person_notes(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_notes failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let sources = match familybook::db::media::list_person_sources(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_sources failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let memories = match familybook::db::media::list_person_memories(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_memories failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let timeline = match familybook::db::timeline::get_person_timeline(&conn, person_id) {
            Ok(Some(items)) => items,
            Ok(None) => Vec::new(),
            Err(err) => {
                eprintln!("get_person_timeline failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        Ok(PersonDetailSnapshot {
            detail,
            media,
            notes,
            sources,
            memories,
            timeline,
        })
    }

    pub(crate) fn apply_person_detail_snapshot(&mut self, snapshot: PersonDetailSnapshot) {
        self.explorer.person_detail = snapshot.detail;
        self.explorer.person_media = snapshot.media;
        self.explorer.person_notes = snapshot.notes;
        self.explorer.person_sources = snapshot.sources;
        self.explorer.person_memories = snapshot.memories;
        self.explorer.person_timeline = snapshot.timeline;
    }

    pub(crate) fn load_person_detail_for_id(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Push the currently viewed person onto the back-navigation stack
        if let Some(current) = self
            .explorer.person_detail
            .as_ref()
            .map(|d| d.person.person_id.clone())
        {
            if current != person_id {
                self.explorer.person_nav_history.push(current);
                // Cap history depth at 20 to avoid unbounded growth
                if self.explorer.person_nav_history.len() > 20 {
                    self.explorer.person_nav_history.remove(0);
                }
            }
        }
        self.load_person_detail_internal(person_id, cx);
    }

    pub(crate) fn select_person_from_list(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.explorer.person_nav_history.clear();
        self.load_person_detail_internal(person_id, cx);
    }

    pub(crate) fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev_id) = self.explorer.person_nav_history.pop() {
            self.load_person_detail_internal(prev_id, cx);
        }
    }

    pub(crate) fn load_person_detail_internal(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Clear stale data and show loading indicator immediately
        self.explorer.person_edit.mode = false;
        self.explorer.person_detail = None;
        self.explorer.person_detail_loading = true;
        self.explorer.person_media.clear();
        self.explorer.person_media_page = 0;
        self.explorer.person_media_filter = 0;
        self.explorer.person_media_selected_key = None;
        self.explorer.person_notes.clear();
        self.explorer.person_sources.clear();
        self.explorer.person_memories.clear();
        self.explorer.person_timeline.clear();
        // Dismiss any open relationship link panel and its state
        self.rel_link.mode = None;
        self.explorer.rel_delete_confirm = None;
        self.explorer.person_delete_confirm = None;
        self.explorer.person_edit.validation = PersonEditValidation::default();
        self.rel_link.input.update(cx, |i, _| i.clear());
        cx.notify();

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();
        // Read token now (before spawn) — None if not authenticated
        let maybe_token = Self::load_fs_session_snapshot(&db_path)
            .ok()
            .and_then(|s| s.token)
            .filter(|t| !t.trim().is_empty());
        let maybe_api_base = self.load_fs_api_base_url_for_worker().ok();

        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let pid = person_id.clone();
                let db_path2 = db_path.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_person_detail_snapshot(&db_path2, &pid) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.explorer.person_detail_loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.apply_person_detail_snapshot(snapshot);
                            if this.explorer.person_edit.auto_edit_after_load {
                                this.explorer.person_edit.auto_edit_after_load = false;
                                this.begin_person_edit(cx);
                            }
                        }
                        Err(err) => {
                            this.set_error(format!("load details {person_id}: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();

                // After detail loads, trigger download of any pending media (portrait + images)
                // only if we have an authenticated token
                if let (Some(token), Some(api_base)) = (maybe_token, maybe_api_base) {
                    let rt = shared_worker_runtime();
                    if let Ok(rt) = rt {
                        let person_id2 = person_id.clone();
                        let db_path3 = db_path.clone();
                        let assets3 = assets_path.clone();
                        let cancel = CancellationToken::new();
                        rt.spawn(async move {
                            let client = familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                                token, api_base,
                            );
                            let dummy_tx = {
                                let (tx, _rx) =
                                    tokio::sync::mpsc::unbounded_channel::<familybook::sync::queue::SyncProgressEvent>();
                                tx
                            };
                            familybook::sync::tree_import_media::download_pending_portraits(
                                &client,
                                &db_path3,
                                &assets3,
                                &[person_id2.clone()],
                                &dummy_tx,
                                &cancel,
                            )
                            .await;
                        });

                        // After download completes, reload the person detail to show new images
                        cx.background_executor()
                            .timer(std::time::Duration::from_secs(3))
                            .await;
                        this.update(&mut cx, |this, cx| {
                            this.do_load_person_detail(&person_id).ok();
                            cx.notify();
                        })
                        .ok();
                    }
                }
            }
        })
        .detach();
    }

    pub(crate) fn do_load_person_detail(&mut self, person_id: &str) -> Result<()> {
        self.explorer.person_edit.mode = false;
        let snapshot = Self::load_person_detail_snapshot(&self.db_path, person_id)?;
        self.apply_person_detail_snapshot(snapshot);
        Ok(())
    }

    pub(crate) fn begin_person_edit(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.explorer.person_detail.as_ref() else {
            return;
        };
        self.explorer.person_edit.input_name.update(cx, |input, _| {
            input.set_content(detail.person.name.clone().unwrap_or_default());
        });
        self.explorer.person_edit.gender = detail
            .person
            .gender
            .clone()
            .unwrap_or_else(|| "U".to_string());
        self.explorer.person_edit.input_birth_date.update(cx, |input, _| {
            input.set_content(detail.person.birth_date.clone().unwrap_or_default());
        });
        self.explorer.person_edit.input_birth_place.update(cx, |input, _| {
            input.set_content(detail.person.birth_place.clone().unwrap_or_default());
        });
        self.explorer.person_edit.input_death_date.update(cx, |input, _| {
            input.set_content(detail.person.death_date.clone().unwrap_or_default());
        });
        self.explorer.person_edit.input_death_place.update(cx, |input, _| {
            input.set_content(detail.person.death_place.clone().unwrap_or_default());
        });
        self.explorer.person_edit.mode = true;
        // Clear previous validation when entering edit mode
        self.explorer.person_edit.validation = PersonEditValidation::default();
        cx.notify();
    }

    pub(crate) fn cancel_person_edit(&mut self, cx: &mut Context<Self>) {
        self.explorer.person_edit.mode = false;
        self.explorer.person_edit.validation = PersonEditValidation::default();
        cx.notify();
    }

    pub(crate) fn save_person_edits(&mut self, cx: &mut Context<Self>) {
        // Validate first; abort if there are blocking errors
        self.validate_person_edit_form(cx);
        if !self.explorer.person_edit.validation.blocking.is_empty() {
            return;
        }

        let Some(detail) = self.explorer.person_detail.as_ref() else {
            return;
        };
        let person_id = detail.person.person_id.clone();

        let normalize = |value: String| -> Option<String> {
            let trimmed = value.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        };

        let name = normalize(self.explorer.person_edit.input_name.read(cx).content().to_string());
        let gender = {
            let g = self.explorer.person_edit.gender.trim().to_string();
            if g.is_empty() || g == "U" {
                None
            } else {
                Some(g)
            }
        };
        let birth_date = normalize(
            self.explorer.person_edit.input_birth_date
                .read(cx)
                .content()
                .to_string(),
        );
        let birth_place = normalize(
            self.explorer.person_edit.input_birth_place
                .read(cx)
                .content()
                .to_string(),
        );
        let death_date = normalize(
            self.explorer.person_edit.input_death_date
                .read(cx)
                .content()
                .to_string(),
        );
        let death_place = normalize(
            self.explorer.person_edit.input_death_place
                .read(cx)
                .content()
                .to_string(),
        );

        let conn = match db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))
        {
            Ok(conn) => conn,
            Err(err) => {
                self.set_error(format!("save person {person_id}: {err:#}"));
                cx.notify();
                return;
            }
        };

        let profile = db::people::PersonProfileUpdate {
            name: name.as_deref(),
            gender: gender.as_deref(),
            birth_date: birth_date.as_deref(),
            birth_place: birth_place.as_deref(),
            death_date: death_date.as_deref(),
            death_place: death_place.as_deref(),
        };
        if let Err(err) = db::people::update_person_profile(&conn, &person_id, profile) {
            self.set_error(format!("save person {person_id}: {err:#}"));
            cx.notify();
            return;
        }

        self.explorer.person_edit.mode = false;
        self.load_people_lookup_async(false, cx);
        self.set_info(format!("Person updated: {person_id}"));
        self.load_person_detail_for_id(person_id, cx);
        cx.notify();
    }

    pub(crate) fn do_delete_person(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.explorer.person_delete_confirm.take() else {
            return;
        };

        let result = (|| -> anyhow::Result<usize> {
            let conn = db::open_connection(&self.db_path)?;
            db::people::delete_person_cascade(&conn, &person_id)
        })();

        match result {
            Ok(0) => {
                self.set_error(format!("Person {person_id} not found"));
            }
            Ok(_) => {
                // Clear details if it was the active person
                if self
                    .explorer.person_detail
                    .as_ref()
                    .is_some_and(|d| d.person.person_id == person_id)
                {
                    self.explorer.person_detail = None;
                    self.explorer.person_edit.mode = false;
                }
                // Clear tree if it was the root
                if self.explorer.root_person_id == person_id {
                    self.explorer.root_person_id = String::new();
                    self.tree.pedigree = None;
                    self.tree.layout = None;
                }
                self.explorer.selected_person_id =
                    self.explorer.selected_person_id.take().filter(|id| id != &person_id);
                self.load_people_lookup_async(true, cx);
                self.set_info(format!("Person {person_id} deleted"));
            }
            Err(err) => {
                self.set_error(format!("Error deleting {person_id}: {err:#}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn do_delete_relationship(&mut self, cx: &mut Context<Self>) {
        let Some((person_id, rel_type, related_id)) = self.explorer.rel_delete_confirm.take() else {
            return;
        };

        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::delete_relationship_pair(&conn, &person_id, &rel_type, &related_id)
        })();

        match result {
            Ok(()) => {
                self.set_info(format!("Link removed: {rel_type} → {related_id}"));
                // Reload details to reflect the change
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(err) => {
                self.set_error(format!("Error removing link: {err:#}"));
                cx.notify();
            }
        }
    }

    pub(crate) fn do_link_existing_person(&mut self, related_pid: String, cx: &mut Context<Self>) {
        let Some(mode) = self.rel_link.mode.take() else {
            return;
        };

        let draft = match mode.link_type.as_str() {
            "parent" => RelationshipDraft {
                // parent → child: person1=parent, person2=child actual
                relationship_type: RelationshipType::ParentChild,
                person1_id: related_pid.clone(),
                person2_id: mode.current_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            "child" => RelationshipDraft {
                // parent → child: person1=actual, person2=child
                relationship_type: RelationshipType::ParentChild,
                person1_id: mode.current_pid.clone(),
                person2_id: related_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            _ => RelationshipDraft {
                // spouse (bidireccional)
                relationship_type: RelationshipType::Couple,
                person1_id: mode.current_pid.clone(),
                person2_id: related_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
        };

        let current_pid = mode.current_pid.clone();
        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::create_relationship_typed(&conn, &draft)
        })();

        self.rel_link.input.update(cx, |i, _| i.clear());

        match result {
            Ok(()) => {
                self.set_info(format!(
                    "Link from {} created with {}",
                    mode.link_type_label, related_pid
                ));
                self.load_person_detail_for_id(current_pid, cx);
            }
            Err(err) => {
                self.set_error(format!("Error linking: {err:#}"));
                cx.notify();
            }
        }
    }

    pub(crate) fn validate_person_edit_form(&mut self, cx: &mut Context<Self>) {
        let name = self
            .explorer.person_edit.input_name
            .read(cx)
            .content()
            .trim()
            .to_string();
        let birth_date = self
            .explorer.person_edit.input_birth_date
            .read(cx)
            .content()
            .trim()
            .to_string();
        let death_date = self
            .explorer.person_edit.input_death_date
            .read(cx)
            .content()
            .trim()
            .to_string();

        let mut blocking = vec![];
        let mut warnings = vec![];

        if name.is_empty() {
            blocking.push("Name cannot be empty".to_string());
        }

        // Detect living/deceased inconsistency: if the person is marked
        // as living (without death date) but a death date was entered,
        // o si la fecha de nacimiento es posterior a la de muerte
        if !birth_date.is_empty() && !death_date.is_empty() {
            let birth_yr = extract_year_from_text(&birth_date);
            let death_yr = extract_year_from_text(&death_date);
            if let (Some(b), Some(d)) = (birth_yr, death_yr) {
                if b > d {
                    blocking.push(format!(
                        "Birth date ({b}) cannot be later than death date ({d})"
                    ));
                }
                if d - b > 130 {
                    warnings.push(format!("Unusually high age at death: {} years", d - b));
                }
            }
        }

        if birth_date.is_empty() {
            warnings.push("Sin fecha de nacimiento registrada".to_string());
        }

        self.explorer.person_edit.validation = PersonEditValidation { blocking, warnings };
        cx.notify();
    }

    pub(crate) fn open_rel_link_mode(
        &mut self,
        current_pid: String,
        link_type: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rel_link.mode = Some(crate::gui::RelLinkMode {
            current_pid,
            link_type: link_type.to_string(),
            link_type_label: link_type.to_string(),
        });
        let fh = self.rel_link.input.read(cx).focus_handle.clone();
        window.focus(&fh);
        cx.notify();
    }

    /// Returns the filtered list of link candidates for relationship linking.
    ///
    /// Excludes the current person, already-linked relatives, and applies a
    /// case-insensitive text search over name and person_id.
    pub(crate) fn link_candidates_for(
        &self,
        current_pid: &str,
        detail: &familybook::db::person_detail::PersonDetail,
        search: &str,
    ) -> Vec<familybook::db::people::PersonLookupRow> {
        if search.is_empty() {
            return vec![];
        }
        let already_linked_ids: std::collections::HashSet<String> = detail
            .grouped_relationships
            .values()
            .flat_map(|v| v.iter().map(|r| r.related_person_id.clone()))
            .collect();
        self.explorer.person_lookup
            .iter()
            .filter(|p| p.person_id != current_pid)
            .filter(|p| !already_linked_ids.contains(&p.person_id))
            .filter(|p| {
                p.name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(search)
                    || p.person_id.to_lowercase().contains(search)
            })
            .take(8)
            .cloned()
            .collect()
    }

}
