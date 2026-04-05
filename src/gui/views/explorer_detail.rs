use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::{GpuiRoot, i18n, messages::AppMessage};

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

        let person_confirm_dialog = self.render_person_confirm_dialog(cx);
        let rel_confirm_dialog = self.render_rel_delete_confirm_dialog(detail, cx);

        let rels_col = self.render_person_rels_col(detail, cx);

        let bio_section = self.render_bio_section(detail);

        let timeline_section = self.render_timeline_section();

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
            .child(person_confirm_dialog)
            .child(rel_confirm_dialog)
            .child(header)
            .child(edit_section)
            .child(facts_col)
            .child(rels_col)
            .child(timeline_section)
            .child(notes_section)
            .child(sources_section)
            .child(memories_section)
            .child(media_section)
            .child(bio_section)
            .child(note_editor_overlay)
            .child(source_editor_overlay)
            .into_any_element()
    }

    pub(crate) fn render_person_rels_col(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let _fs_connected = self.fs.fs_connected;
        let _is_stub = !is_local_person
            && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let _name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| fs_person_id.clone());
        let _spinner_frame = crate::gui::SPINNER_FRAMES
            [(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
        let _syncing_ids = &self.sync.syncing_person_ids;
        // ── Relationship ──────────────────────────────────────────────────────
        let current_pid = fs_person_id.clone();

        // Estado de autocomplete "Vincular existente"
        let _rel_link_mode_clone = self.rel_link.mode.clone();
        let link_search = self.rel_link.input.read(cx).content().to_lowercase();
        let _rel_link_input_entity = self.rel_link.input.clone();
        // IDs ya vinculados (excluidos de candidatos)
        let already_linked_ids: std::collections::HashSet<String> = detail
            .grouped_relationships
            .values()
            .flat_map(|v| v.iter().map(|r| r.related_person_id.clone()))
            .collect();
        // Candidatos filtrados del lookup (solo si hay texto buscado)
        let _link_candidates: Vec<familybook::db::people::PersonLookupRow> =
            if link_search.is_empty() {
                vec![]
            } else {
                self.explorer
                    .person_lookup
                    .iter()
                    .filter(|p| p.person_id != current_pid)
                    .filter(|p| !already_linked_ids.contains(&p.person_id))
                    .filter(|p| {
                        p.name
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&link_search)
                            || p.person_id.to_lowercase().contains(&link_search)
                    })
                    .take(8)
                    .cloned()
                    .collect()
            };

        let mut rels_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_2();

        // Section header
        rels_col = rels_col.child(
            div().flex().items_center().justify_between().child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.relationship_label),
            ),
        );

        rels_col = rels_col.child(self.render_rels_mini_graph(detail, cx));
        rels_col = rels_col.child(self.render_rels_parents_section(detail, cx));
        rels_col = rels_col.child(self.render_rels_siblings_section(cx));
        rels_col = rels_col.child(self.render_rels_spouses_section(detail, cx));
        rels_col = rels_col.child(self.render_rels_children_section(detail, cx));
        rels_col
    }

    pub(crate) fn render_person_facts_col(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_local = crate::gui::is_local_person(&detail.person.person_id);
        let birth = detail.person.birth_date.clone().unwrap_or_default();
        let birth_place = detail.person.birth_place.clone().unwrap_or_default();
        let death = detail.person.death_date.clone().unwrap_or_default();
        let death_place = detail.person.death_place.clone().unwrap_or_default();
        let person_id = detail.person.person_id.clone();
        let person_id2 = person_id.clone();

        let quick_birth_input = self.explorer.quick_birth_place_input.clone();
        let quick_death_input = self.explorer.quick_death_place_input.clone();

        let mut facts_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

        facts_col = facts_col.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.facts_title),
        );

        let has_birth_or_death = !birth.is_empty() || !death.is_empty();

        // Birth row: always shown if there's a date; for local people show editable place
        if !birth.is_empty() {
            facts_col = facts_col.child(if is_local {
                // Show date + editable place input + apply button
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .items_start()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .flex_shrink_0()
                            .child(t.fact_birth),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .child(div().text_color(theme.tokens.colors.text.primary).child(birth.clone()))
                            .child(quick_birth_input.clone())
                            .child(
                                div()
                                    .id("quick_birth_apply")
                                    .px_1()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .child(t.apply)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let val = this.explorer.quick_birth_place_input.read(cx).content().to_string();
                                        this.handle_message(AppMessage::QuickSetBirthPlace(person_id.clone(), val), cx);
                                    })),
                            ),
                    )
            } else {
                let birth_val = if birth_place.is_empty() { birth.clone() } else { format!("{birth} · {birth_place}") };
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(theme.tokens.colors.text.muted).w(px(80.0)).child(t.fact_birth))
                    .child(div().text_color(theme.tokens.colors.text.primary).child(birth_val))
            });
        }

        // Death row: always shown if there's a date; for local people show editable place
        if !death.is_empty() {
            facts_col = facts_col.child(if is_local {
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .items_start()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .flex_shrink_0()
                            .child(t.fact_death),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .child(div().text_color(theme.tokens.colors.text.primary).child(death.clone()))
                            .child(quick_death_input.clone())
                            .child(
                                div()
                                    .id("quick_death_apply")
                                    .px_1()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .child(t.apply)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let val = this.explorer.quick_death_place_input.read(cx).content().to_string();
                                        this.handle_message(AppMessage::QuickSetDeathPlace(person_id2.clone(), val), cx);
                                    })),
                            ),
                    )
            } else {
                let death_val = if death_place.is_empty() { death.clone() } else { format!("{death} · {death_place}") };
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(theme.tokens.colors.text.muted).w(px(80.0)).child(t.fact_death))
                    .child(div().text_color(theme.tokens.colors.text.primary).child(death_val))
            });
        }

        for fact in detail.facts.iter().take(12) {
            if fact.fact_label == "Birth" || fact.fact_label == "Death" || !fact.has_visible_value {
                continue;
            }
            let date = fact.date_original.clone().unwrap_or_default();
            let place = fact.place_original.clone().unwrap_or_default();
            let val = if place.is_empty() {
                date.clone()
            } else if date.is_empty() {
                place.clone()
            } else {
                format!("{date} · {place}")
            };
            if val.is_empty() {
                continue;
            }
            let label = translate_fact_label(&fact.fact_label);
            facts_col = facts_col.child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(val),
                    ),
            );
        }
        if !has_birth_or_death && detail.facts.iter().all(|f| !f.has_visible_value) {
            facts_col = facts_col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.border.default)
                    .child(t.no_facts),
            );
        }
        facts_col
    }
}

fn translate_fact_label(label: &str) -> String {
    match label {
        "Birth" => "Birth",
        "Death" => "Death",
        "Marriage" => "Marriage",
        "Divorce" => "Divorce",
        "Baptism" | "Christening" => "Bautismo",
        "Burial" => "Burial",
        "Residence" => "Residence",
        "Occupation" => "Occupation",
        "Education" => "Education",
        "Emigration" => "Emigration",
        "Immigration" => "Immigration",
        "Naturalization" => "Naturalization",
        "Military" => "Servicio militar",
        "Will" => "Testamento",
        "Probate" => "Probate",
        "Census" => "Censo",
        other => return other.to_string(),
    }
    .to_string()
}
