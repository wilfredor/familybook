use super::*;

impl GpuiRoot {
    pub(crate) fn render_person_detail(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let _theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(detail) = self.explorer.person_detail.as_ref() else {
            return div().child(t.no_data).into_any_element();
        };

        // Spinner frame cycles through 4 states driven by the sync poller notify ticks.
        let _spinner_frame = crate::gui::SPINNER_FRAMES
            [(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
        let _syncing_ids = &self.sync.syncing_person_ids;

        let _name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| detail.person.person_id.clone());
        let _lifespan = detail.person.lifespan.clone().unwrap_or_default();
        let gender_raw = detail.person.gender.clone().unwrap_or_default();
        let _gender = match gender_raw.to_uppercase().as_str() {
            "M" => "♂ Male".to_string(),
            "F" => "♀ Female".to_string(),
            other if !other.is_empty() => other.to_string(),
            _ => String::new(),
        };
        let _birth = detail.person.birth_date.clone().unwrap_or_default();
        let _birth_place = detail.person.birth_place.clone().unwrap_or_default();
        let _death = detail.person.death_date.clone().unwrap_or_default();
        let _death_place = detail.person.death_place.clone().unwrap_or_default();
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let _fs_connected = self.fs.fs_connected;
        let _is_stub = !is_local_person
            && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let _fs_url = format!(
            "https://familysearch.org/tree/person/{}/details",
            fs_person_id
        );
        let _edit_mode = self.explorer.person_edit.mode;
        let _edit_name_input = self.explorer.person_edit.input_name.clone();
        let _edit_gender = self.explorer.person_edit.gender.clone();
        let _edit_birth_date_input = self.explorer.person_edit.input_birth_date.clone();
        let _edit_birth_place_input = self.explorer.person_edit.input_birth_place.clone();
        let _edit_death_date_input = self.explorer.person_edit.input_death_date.clone();
        let _edit_death_place_input = self.explorer.person_edit.input_death_place.clone();
        let _edit_birth_date_validity = crate::gui::views::person_form::validate_date(
            &self
                .explorer
                .person_edit
                .input_birth_date
                .read(cx)
                .content(),
        );
        let _edit_death_date_validity = crate::gui::views::person_form::validate_date(
            &self
                .explorer
                .person_edit
                .input_death_date
                .read(cx)
                .content(),
        );
        let _edit_blocking = self.explorer.person_edit.validation.blocking.clone();
        let _edit_warnings = self.explorer.person_edit.validation.warnings.clone();
        let header = self.render_person_header(detail, cx);

        let edit_section = self.render_person_edit_section(cx);

        let facts_col = self.render_person_facts_col(detail, cx);
        let fact_editor_overlay = self.render_fact_editor_modal(cx);

        let person_confirm_dialog = self.render_person_confirm_dialog(cx);
        let rel_confirm_dialog = self.render_rel_delete_confirm_dialog(detail, cx);
        let note_del_confirm_overlay = self.render_note_delete_confirm_overlay(cx);
        let source_del_confirm_overlay = self.render_source_delete_confirm_overlay(cx);
        let media_del_confirm_overlay = self.render_media_blob_delete_confirm_overlay(cx);
        let profile_picker_overlay = self.render_profile_picker_overlay(cx);

        let rels_col = self.render_person_rels_col(detail, cx);

        let bio_section = self.render_bio_section(detail);

        let descendants_section = self.render_descendants_section(cx);
        let timeline_section = self.render_timeline_section(cx);

        let notes_section = self.render_notes_section(cx);
        let note_editor_overlay = self.render_note_editor(cx);

        let sources_section = self.render_sources_section(cx);
        let source_editor_overlay = self.render_source_editor(cx);

        let memories_section = self.render_memories_section();

        let media_section = self.render_media_gallery(detail, cx);

        div()
            .relative()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(header)
            .child(edit_section)
            .child(facts_col)
            .child(rels_col)
            .child(descendants_section)
            .child(timeline_section)
            .child(notes_section)
            .child(sources_section)
            .child(memories_section)
            .child(media_section)
            .child(bio_section)
            .child(note_editor_overlay)
            .child(source_editor_overlay)
            .child(fact_editor_overlay)
            .child(rel_confirm_dialog)
            .child(person_confirm_dialog)
            .child(note_del_confirm_overlay)
            .child(source_del_confirm_overlay)
            .child(media_del_confirm_overlay)
            .child(profile_picker_overlay)
            .into_any_element()
    }
}
