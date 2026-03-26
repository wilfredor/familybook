use super::*;

impl GpuiRoot {
    pub(super) fn load_person_detail_snapshot(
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

    pub(super) fn apply_person_detail_snapshot(&mut self, snapshot: PersonDetailSnapshot) {
        self.person_detail = snapshot.detail;
        self.person_media = snapshot.media;
        self.person_notes = snapshot.notes;
        self.person_sources = snapshot.sources;
        self.person_memories = snapshot.memories;
        self.person_timeline = snapshot.timeline;
    }

    /// Navigate to a person detail, pushing the current person onto the back-stack.
    pub(super) fn load_person_detail_for_id(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Push the currently viewed person onto the back-navigation stack
        if let Some(current) = self
            .person_detail
            .as_ref()
            .map(|d| d.person.person_id.clone())
        {
            if current != person_id {
                self.person_nav_history.push(current);
                // Cap history depth at 20 to avoid unbounded growth
                if self.person_nav_history.len() > 20 {
                    self.person_nav_history.remove(0);
                }
            }
        }
        self.load_person_detail_internal(person_id, cx);
    }

    /// Navigate to a person from the list panel — clears the back-stack.
    pub(crate) fn select_person_from_list(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.person_nav_history.clear();
        self.load_person_detail_internal(person_id, cx);
    }

    /// Navigate back to the previous person in history.
    pub(crate) fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev_id) = self.person_nav_history.pop() {
            self.load_person_detail_internal(prev_id, cx);
        }
    }

    pub(super) fn load_person_detail_internal(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Clear stale data and show loading indicator immediately
        self.person_edit_mode = false;
        self.person_detail = None;
        self.person_detail_loading = true;
        self.person_media.clear();
        self.person_media_page = 0;
        self.person_media_filter = 0;
        self.person_media_selected_key = None;
        self.person_notes.clear();
        self.person_sources.clear();
        self.person_memories.clear();
        self.person_timeline.clear();
        // Dismiss any open relationship link panel and its state
        self.rel_link_mode = None;
        self.rel_delete_confirm = None;
        self.person_delete_confirm = None;
        self.person_edit_validation = PersonEditValidation::default();
        self.rel_link_input.update(cx, |i, _| i.clear());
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
                    this.person_detail_loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.apply_person_detail_snapshot(snapshot);
                            if this.auto_edit_after_load {
                                this.auto_edit_after_load = false;
                                this.begin_person_edit(cx);
                            }
                        }
                        Err(err) => {
                            this.set_error(format!("cargar detalle {person_id}: {err:#}"));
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
                            familybook::sync::tree_import::download_pending_portraits(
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

    pub(super) fn do_load_person_detail(&mut self, person_id: &str) -> Result<()> {
        self.person_edit_mode = false;
        let snapshot = Self::load_person_detail_snapshot(&self.db_path, person_id)?;
        self.apply_person_detail_snapshot(snapshot);
        Ok(())
    }

    pub(super) fn begin_person_edit(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.person_detail.as_ref() else {
            return;
        };
        self.person_edit_input_name.update(cx, |input, _| {
            input.set_content(detail.person.name.clone().unwrap_or_default());
        });
        self.person_edit_gender = detail
            .person
            .gender
            .clone()
            .unwrap_or_else(|| "U".to_string());
        self.person_edit_input_birth_date.update(cx, |input, _| {
            input.set_content(detail.person.birth_date.clone().unwrap_or_default());
        });
        self.person_edit_input_birth_place.update(cx, |input, _| {
            input.set_content(detail.person.birth_place.clone().unwrap_or_default());
        });
        self.person_edit_input_death_date.update(cx, |input, _| {
            input.set_content(detail.person.death_date.clone().unwrap_or_default());
        });
        self.person_edit_input_death_place.update(cx, |input, _| {
            input.set_content(detail.person.death_place.clone().unwrap_or_default());
        });
        self.person_edit_mode = true;
        // Clear previous validation when entering edit mode
        self.person_edit_validation = PersonEditValidation::default();
        cx.notify();
    }

    pub(super) fn cancel_person_edit(&mut self, cx: &mut Context<Self>) {
        self.person_edit_mode = false;
        self.person_edit_validation = PersonEditValidation::default();
        cx.notify();
    }

    pub(super) fn save_person_edits(&mut self, cx: &mut Context<Self>) {
        // Validate first; abort if there are blocking errors
        self.validate_person_edit_form(cx);
        if !self.person_edit_validation.blocking.is_empty() {
            return;
        }

        let Some(detail) = self.person_detail.as_ref() else {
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

        let name = normalize(self.person_edit_input_name.read(cx).content().to_string());
        let gender = {
            let g = self.person_edit_gender.trim().to_string();
            if g.is_empty() || g == "U" {
                None
            } else {
                Some(g)
            }
        };
        let birth_date = normalize(
            self.person_edit_input_birth_date
                .read(cx)
                .content()
                .to_string(),
        );
        let birth_place = normalize(
            self.person_edit_input_birth_place
                .read(cx)
                .content()
                .to_string(),
        );
        let death_date = normalize(
            self.person_edit_input_death_date
                .read(cx)
                .content()
                .to_string(),
        );
        let death_place = normalize(
            self.person_edit_input_death_place
                .read(cx)
                .content()
                .to_string(),
        );

        let conn = match db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))
        {
            Ok(conn) => conn,
            Err(err) => {
                self.set_error(format!("guardar persona {person_id}: {err:#}"));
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
            self.set_error(format!("guardar persona {person_id}: {err:#}"));
            cx.notify();
            return;
        }

        self.person_edit_mode = false;
        self.load_people_lookup_async(false, cx);
        self.set_info(format!("Persona actualizada: {person_id}"));
        self.load_person_detail_for_id(person_id, cx);
        cx.notify();
    }

    /// Ejecuta validación rápida del formulario de edición de persona
    /// (sin persistir) y actualiza `person_edit_validation`.
    pub(crate) fn validate_person_edit_form(&mut self, cx: &mut Context<Self>) {
        let name = self
            .person_edit_input_name
            .read(cx)
            .content()
            .trim()
            .to_string();
        let birth_date = self
            .person_edit_input_birth_date
            .read(cx)
            .content()
            .trim()
            .to_string();
        let death_date = self
            .person_edit_input_death_date
            .read(cx)
            .content()
            .trim()
            .to_string();

        let mut blocking = vec![];
        let mut warnings = vec![];

        if name.is_empty() {
            blocking.push("El nombre no puede estar vacío".to_string());
        }

        // Detectar inconsistencia vivo/fallecido: si la persona está marcada
        // como viva (sin fecha de muerte) pero se ingresó una fecha de muerte,
        // o si la fecha de nacimiento es posterior a la de muerte
        if !birth_date.is_empty() && !death_date.is_empty() {
            let birth_yr = extract_year_from_text(&birth_date);
            let death_yr = extract_year_from_text(&death_date);
            if let (Some(b), Some(d)) = (birth_yr, death_yr) {
                if b > d {
                    blocking.push(format!(
                        "La fecha de nacimiento ({b}) no puede ser posterior a la de defunción ({d})"
                    ));
                }
                if d - b > 130 {
                    warnings.push(format!("Edad al morir inusualmente alta: {} años", d - b));
                }
            }
        }

        if birth_date.is_empty() {
            warnings.push("Sin fecha de nacimiento registrada".to_string());
        }

        self.person_edit_validation = PersonEditValidation { blocking, warnings };
        cx.notify();
    }

    /// Elimina definitivamente la persona cuyo ID está en `person_delete_confirm`.
    pub(crate) fn do_delete_person(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.person_delete_confirm.take() else {
            return;
        };

        let result = (|| -> anyhow::Result<usize> {
            let conn = db::open_connection(&self.db_path)?;
            db::people::delete_person_cascade(&conn, &person_id)
        })();

        match result {
            Ok(0) => {
                self.set_error(format!("Persona {person_id} no encontrada"));
            }
            Ok(_) => {
                // Limpiar detalle si era la persona activa
                if self
                    .person_detail
                    .as_ref()
                    .is_some_and(|d| d.person.person_id == person_id)
                {
                    self.person_detail = None;
                    self.person_edit_mode = false;
                }
                // Limpiar árbol si era la raíz
                if self.root_person_id == person_id {
                    self.root_person_id = String::new();
                    self.pedigree = None;
                    self.layout = None;
                }
                self.selected_person_id =
                    self.selected_person_id.take().filter(|id| id != &person_id);
                self.load_people_lookup_async(true, cx);
                self.set_info(format!("Persona {person_id} eliminada"));
            }
            Err(err) => {
                self.set_error(format!("Error al eliminar {person_id}: {err:#}"));
            }
        }
        cx.notify();
    }

    /// Elimina el vínculo guardado en `rel_delete_confirm` y recarga el detalle.
    pub(crate) fn do_delete_relationship(&mut self, cx: &mut Context<Self>) {
        let Some((person_id, rel_type, related_id)) = self.rel_delete_confirm.take() else {
            return;
        };

        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::delete_relationship_pair(&conn, &person_id, &rel_type, &related_id)
        })();

        match result {
            Ok(()) => {
                self.set_info(format!("Vínculo eliminado: {rel_type} → {related_id}"));
                // Recargar detalle para reflejar el cambio
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(err) => {
                self.set_error(format!("Error al eliminar vínculo: {err:#}"));
                cx.notify();
            }
        }
    }

    /// Vincula una persona existente (`related_pid`) a la persona actual
    /// con el tipo de relación especificado en `rel_link_mode`.
    pub(crate) fn do_link_existing_person(&mut self, related_pid: String, cx: &mut Context<Self>) {
        let Some(mode) = self.rel_link_mode.take() else {
            return;
        };

        let draft = match mode.link_type.as_str() {
            "parent" => RelationshipDraft {
                // parent → child: person1=padre/madre, person2=hijo/a actual
                relationship_type: RelationshipType::ParentChild,
                person1_id: related_pid.clone(),
                person2_id: mode.current_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            "child" => RelationshipDraft {
                // parent → child: person1=actual, person2=hijo/a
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

        self.rel_link_input.update(cx, |i, _| i.clear());

        match result {
            Ok(()) => {
                self.set_info(format!(
                    "Vínculo de {} creado con {}",
                    mode.link_type_label, related_pid
                ));
                self.load_person_detail_for_id(current_pid, cx);
            }
            Err(err) => {
                self.set_error(format!("Error al vincular: {err:#}"));
                cx.notify();
            }
        }
    }
}
