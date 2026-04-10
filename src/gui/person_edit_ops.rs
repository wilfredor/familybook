use super::*;
use crate::gui::views::tree::extract_year_from_text;

impl GpuiRoot {
    pub(crate) fn begin_person_edit(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.explorer.person_detail.as_ref() else {
            return;
        };
        self.explorer.person_edit.input_name.update(cx, |input, _| {
            input.set_content(detail.person.name.clone().unwrap_or_default());
        });
        // Load given_name / surname from person_names preferred row
        if let Ok(conn) = db::open_connection(&self.db_path) {
            if let Ok(Some(name_row)) =
                db::person_names::get_preferred_name(&conn, &detail.person.person_id)
            {
                let gn = name_row.given_name.clone().unwrap_or_default();
                let sn = name_row.surname.clone().unwrap_or_default();
                self.explorer
                    .person_edit
                    .input_given_name
                    .update(cx, |i, _| i.set_content(gn));
                self.explorer
                    .person_edit
                    .input_surname
                    .update(cx, |i, _| i.set_content(sn));
            } else {
                // Clear if no structured name row
                self.explorer
                    .person_edit
                    .input_given_name
                    .update(cx, |i, _| i.set_content(String::new()));
                self.explorer
                    .person_edit
                    .input_surname
                    .update(cx, |i, _| i.set_content(String::new()));
            }
        }
        self.explorer.person_edit.gender = detail
            .person
            .gender
            .clone()
            .unwrap_or_else(|| "U".to_string());
        self.explorer
            .person_edit
            .input_birth_date
            .update(cx, |input, _| {
                input.set_content(detail.person.birth_date.clone().unwrap_or_default());
            });
        self.explorer
            .person_edit
            .input_birth_place
            .update(cx, |input, _| {
                input.set_content(detail.person.birth_place.clone().unwrap_or_default());
            });
        self.explorer
            .person_edit
            .input_death_date
            .update(cx, |input, _| {
                input.set_content(detail.person.death_date.clone().unwrap_or_default());
            });
        self.explorer
            .person_edit
            .input_death_place
            .update(cx, |input, _| {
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

        // Capture the BEFORE state for undo before applying changes.
        let before_snapshot = crate::gui::PersonEditUndoEntry {
            person_id: person_id.clone(),
            name: detail.person.name.clone(),
            gender: detail.person.gender.clone(),
            birth_date: detail.person.birth_date.clone(),
            birth_place: detail.person.birth_place.clone(),
            death_date: detail.person.death_date.clone(),
            death_place: detail.person.death_place.clone(),
        };

        let normalize = |value: String| -> Option<String> {
            let trimmed = value.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        };

        let name = normalize(
            self.explorer
                .person_edit
                .input_name
                .read(cx)
                .content()
                .to_string(),
        );
        let given_name = normalize(
            self.explorer
                .person_edit
                .input_given_name
                .read(cx)
                .content()
                .to_string(),
        );
        let surname_val = normalize(
            self.explorer
                .person_edit
                .input_surname
                .read(cx)
                .content()
                .to_string(),
        );
        let gender = {
            let g = self.explorer.person_edit.gender.trim().to_string();
            if g.is_empty() || g == "U" {
                None
            } else {
                Some(g)
            }
        };
        let birth_date = normalize(
            self.explorer
                .person_edit
                .input_birth_date
                .read(cx)
                .content()
                .to_string(),
        );
        let birth_place = normalize(
            self.explorer
                .person_edit
                .input_birth_place
                .read(cx)
                .content()
                .to_string(),
        );
        let death_date = normalize(
            self.explorer
                .person_edit
                .input_death_date
                .read(cx)
                .content()
                .to_string(),
        );
        let death_place = normalize(
            self.explorer
                .person_edit
                .input_death_place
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

        // Persist given_name / surname to person_names preferred row.
        if given_name.is_some() || surname_val.is_some() {
            if let Err(err) = db::person_names::upsert_preferred_name_parts(
                &conn,
                &person_id,
                given_name.as_deref(),
                surname_val.as_deref(),
            ) {
                // Non-fatal — log but continue
                eprintln!("upsert_preferred_name_parts: {err:#}");
            }
        }

        self.explorer.person_edit.mode = false;
        // Push to undo stack (cap at 50), clear redo stack.
        const MAX_UNDO: usize = 50;
        self.person_edit_undo_stack.push(before_snapshot);
        if self.person_edit_undo_stack.len() > MAX_UNDO {
            self.person_edit_undo_stack.remove(0);
        }
        self.person_edit_redo_stack.clear();
        self.load_people_lookup_async(false, cx);
        self.mark_project_dirty();
        self.load_map_people(cx);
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
                    .explorer
                    .person_detail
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
                self.explorer.selected_person_id = self
                    .explorer
                    .selected_person_id
                    .take()
                    .filter(|id| id != &person_id);
                self.load_people_lookup_async(true, cx);
                self.mark_project_dirty();
                self.load_map_people(cx);
                self.set_info(format!("Person {person_id} deleted"));
            }
            Err(err) => {
                self.set_error(format!("Error deleting {person_id}: {err:#}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn do_delete_relationship(&mut self, cx: &mut Context<Self>) {
        let Some((person_id, rel_type, related_id)) = self.explorer.rel_delete_confirm.take()
        else {
            return;
        };

        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::delete_relationship_pair(&conn, &person_id, &rel_type, &related_id)
        })();

        match result {
            Ok(()) => {
                self.mark_project_dirty();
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

    pub(crate) fn validate_person_edit_form(&mut self, cx: &mut Context<Self>) {
        let name = self
            .explorer
            .person_edit
            .input_name
            .read(cx)
            .content()
            .trim()
            .to_string();
        let birth_date = self
            .explorer
            .person_edit
            .input_birth_date
            .read(cx)
            .content()
            .trim()
            .to_string();
        let death_date = self
            .explorer
            .person_edit
            .input_death_date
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

    /// Apply a snapshot to the DB and reload the person detail.
    fn apply_person_edit_snapshot(
        &mut self,
        snap: crate::gui::PersonEditUndoEntry,
        cx: &mut Context<Self>,
    ) {
        let conn = match db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))
        {
            Ok(c) => c,
            Err(err) => {
                self.set_error(format!("undo/redo: {err:#}"));
                cx.notify();
                return;
            }
        };
        let profile = db::people::PersonProfileUpdate {
            name: snap.name.as_deref(),
            gender: snap.gender.as_deref(),
            birth_date: snap.birth_date.as_deref(),
            birth_place: snap.birth_place.as_deref(),
            death_date: snap.death_date.as_deref(),
            death_place: snap.death_place.as_deref(),
        };
        if let Err(err) = db::people::update_person_profile(&conn, &snap.person_id, profile) {
            self.set_error(format!("undo/redo apply: {err:#}"));
            cx.notify();
            return;
        }
        let pid = snap.person_id.clone();
        self.load_people_lookup_async(false, cx);
        self.mark_project_dirty();
        self.load_map_people(cx);
        self.load_person_detail_for_id(pid, cx);
        cx.notify();
    }

    pub(crate) fn undo_person_edit(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.person_edit_undo_stack.pop() else {
            return;
        };
        // Capture current state for redo.
        if let Some(detail) = self
            .explorer
            .person_detail
            .as_ref()
            .filter(|d| d.person.person_id == snap.person_id)
        {
            let redo_snap = crate::gui::PersonEditUndoEntry {
                person_id: snap.person_id.clone(),
                name: detail.person.name.clone(),
                gender: detail.person.gender.clone(),
                birth_date: detail.person.birth_date.clone(),
                birth_place: detail.person.birth_place.clone(),
                death_date: detail.person.death_date.clone(),
                death_place: detail.person.death_place.clone(),
            };
            self.person_edit_redo_stack.push(redo_snap);
        }
        self.apply_person_edit_snapshot(snap, cx);
    }

    pub(crate) fn redo_person_edit(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.person_edit_redo_stack.pop() else {
            return;
        };
        // Capture current state for undo.
        if let Some(detail) = self
            .explorer
            .person_detail
            .as_ref()
            .filter(|d| d.person.person_id == snap.person_id)
        {
            let undo_snap = crate::gui::PersonEditUndoEntry {
                person_id: snap.person_id.clone(),
                name: detail.person.name.clone(),
                gender: detail.person.gender.clone(),
                birth_date: detail.person.birth_date.clone(),
                birth_place: detail.person.birth_place.clone(),
                death_date: detail.person.death_date.clone(),
                death_place: detail.person.death_place.clone(),
            };
            self.person_edit_undo_stack.push(undo_snap);
        }
        self.apply_person_edit_snapshot(snap, cx);
    }
}
