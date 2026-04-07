use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::{ExplorerMsg, FactsMsg},
};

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
            .child(person_confirm_dialog)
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
        let person_id_for_facts = person_id.clone();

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
                            .child(
                                div()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(birth.clone()),
                            )
                            .child(quick_birth_input.clone())
                            .child(
                                div()
                                    .id("quick_birth_apply")
                                    .px_1()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .child(t.apply)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let val = this
                                            .explorer
                                            .quick_birth_place_input
                                            .read(cx)
                                            .content()
                                            .to_string();
                                        this.handle_message(
                                            ExplorerMsg::QuickSetBirthPlace(person_id.clone(), val),
                                            cx,
                                        );
                                    })),
                            ),
                    )
            } else {
                let birth_val = if birth_place.is_empty() {
                    birth.clone()
                } else {
                    format!("{birth} · {birth_place}")
                };
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .child(t.fact_birth),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(birth_val),
                    )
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
                            .child(
                                div()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(death.clone()),
                            )
                            .child(quick_death_input.clone())
                            .child(
                                div()
                                    .id("quick_death_apply")
                                    .px_1()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .child(t.apply)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let val = this
                                            .explorer
                                            .quick_death_place_input
                                            .read(cx)
                                            .content()
                                            .to_string();
                                        this.handle_message(
                                            ExplorerMsg::QuickSetDeathPlace(
                                                person_id2.clone(),
                                                val,
                                            ),
                                            cx,
                                        );
                                    })),
                            ),
                    )
            } else {
                let death_val = if death_place.is_empty() {
                    death.clone()
                } else {
                    format!("{death} · {death_place}")
                };
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .child(t.fact_death),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(death_val),
                    )
            });
        }

        // ── FamilySearch standard fields: christening, burial, occupation, religion ──
        // These are shown prominently when present, with a quick-add link for local persons.
        let standard_extra = &[
            ("christening", "Bautismo"),
            ("burial", "Entierro"),
            ("occupation", "Ocupación"),
            ("religion", "Religión"),
            ("nationality", "Nacionalidad"),
        ];
        let mut shown_standard: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for &(fact_type_key, label) in standard_extra.iter() {
            // Find the first fact matching this type
            let found = detail.facts.iter().find(|f| {
                let ft = f.fact_type.to_ascii_lowercase();
                ft == fact_type_key || ft.ends_with(&format!("/{fact_type_key}"))
            });
            if let Some(f) = found {
                shown_standard.insert(fact_type_key);
                let date = f.date_original.clone().unwrap_or_default();
                let place = f.place_original.clone().unwrap_or_default();
                let value = f.fact_value.clone().unwrap_or_default();
                let val = if !value.is_empty() {
                    value.clone()
                } else if !date.is_empty() && !place.is_empty() {
                    format!("{date} · {place}")
                } else if !date.is_empty() {
                    date.clone()
                } else {
                    place.clone()
                };
                let fid = f.fact_id;
                let pid_std = person_id_for_facts.clone();
                let row = div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .items_center()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .flex_shrink_0()
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(val),
                    );
                let row = if is_local {
                    if let Some(fid) = fid {
                        let confirm_pending = self
                            .explorer
                            .fact_delete_confirm
                            .as_ref()
                            .is_some_and(|(_, id)| *id == fid);
                        if confirm_pending {
                            row.child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        div()
                                            .id(("std_del_confirm", fid as usize))
                                            .text_xs()
                                            .text_color(theme.tokens.colors.status.error)
                                            .cursor_pointer()
                                            .px_1()
                                            .child("✓ Eliminar")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    FactsMsg::DeleteFact(pid_std.clone(), fid),
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(("std_del_cancel", fid as usize))
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .cursor_pointer()
                                            .px_1()
                                            .child("✕")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.handle_message(FactsMsg::CancelDeleteFact, cx);
                                            })),
                                    ),
                            )
                        } else {
                            row.child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        div()
                                            .id(("std_edit", fid as usize))
                                            .text_xs()
                                            .text_color(theme.tokens.colors.accent.default)
                                            .cursor_pointer()
                                            .px_1()
                                            .child("✎")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    FactsMsg::OpenFactEditor(Some(fid)),
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(("std_del", fid as usize))
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .cursor_pointer()
                                            .px_1()
                                            .child("✕")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    FactsMsg::ConfirmDeleteFact(
                                                        pid_std.clone(),
                                                        fid,
                                                    ),
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                        }
                    } else {
                        row
                    }
                } else {
                    row
                };
                facts_col = facts_col.child(row);
            } else if is_local {
                // Show greyed-out label with quick-add link
                let type_key_s: &'static str = fact_type_key;
                facts_col = facts_col.child(
                    div()
                        .flex()
                        .gap_2()
                        .text_xs()
                        .items_center()
                        .child(
                            div()
                                .text_color(theme.tokens.colors.text.disabled)
                                .w(px(80.0))
                                .flex_shrink_0()
                                .child(label),
                        )
                        .child(
                            div()
                                .text_color(theme.tokens.colors.text.disabled)
                                .flex_1()
                                .child("—"),
                        )
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!("qadd_{fact_type_key}")))
                                .text_xs()
                                .text_color(theme.tokens.colors.accent.default)
                                .cursor_pointer()
                                .px_1()
                                .child("+ Añadir")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.explorer.fact_editor.fact_type = type_key_s.to_string();
                                    this.handle_message(FactsMsg::OpenFactEditor(None), cx);
                                })),
                        ),
                );
            }
        }

        // Divider between standard fields and additional facts
        if is_local {
            facts_col = facts_col.child(
                div().mt_1().mb_0p5().h(px(1.0)).bg(theme
                    .tokens
                    .colors
                    .border
                    .default
                    .opacity(0.4)),
            );
        }

        for (idx, fact) in detail.facts.iter().take(12).enumerate() {
            // Skip Birth, Death, and the standard extra facts already shown above
            let ft_lower = fact.fact_type.to_ascii_lowercase();
            let is_standard = standard_extra
                .iter()
                .any(|(k, _)| ft_lower == *k || ft_lower.ends_with(&format!("/{k}")));
            if fact.fact_label == "Birth"
                || fact.fact_label == "Death"
                || is_standard
                || !fact.has_visible_value
            {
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
            let fact_id_opt = fact.fact_id;
            let pid_for_del = person_id_for_facts.clone();

            // Check if a media blob is attached to this fact
            let attached_thumb = fact_id_opt.and_then(|fid| {
                self.explorer
                    .person_media_blobs
                    .iter()
                    .find(|b| b.fact_id == Some(fid) && b.is_image())
                    .and_then(|b| self.explorer.media_blob_cache.get(&b.id).cloned())
            });

            let mut row = div()
                .flex()
                .gap_2()
                .text_xs()
                .items_center()
                .child(
                    div()
                        .text_color(theme.tokens.colors.text.muted)
                        .w(px(80.0))
                        .flex_shrink_0()
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(val),
                );

            // Attached image thumbnail
            if let Some(thumb_path) = attached_thumb {
                row = row.child(
                    gpui::img(std::sync::Arc::<std::path::Path>::from(
                        thumb_path.as_path(),
                    ))
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_sm()
                    .object_fit(gpui::ObjectFit::Cover),
                );
            }

            let row = row;

            // For local v2 facts, show ✎ and ✕ buttons
            let row = if is_local {
                if let Some(fid) = fact_id_opt {
                    let confirm_pending = self
                        .explorer
                        .fact_delete_confirm
                        .as_ref()
                        .is_some_and(|(_, id)| *id == fid);
                    if confirm_pending {
                        row.child(
                            div()
                                .flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    div()
                                        .id(("fdel_confirm", idx))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.status.error)
                                        .cursor_pointer()
                                        .px_1()
                                        .child("✓ Eliminar")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                FactsMsg::DeleteFact(pid_for_del.clone(), fid),
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("fdel_cancel", idx))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .cursor_pointer()
                                        .px_1()
                                        .child("✕")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.handle_message(FactsMsg::CancelDeleteFact, cx);
                                        })),
                                ),
                        )
                    } else {
                        row.child(
                            div()
                                .flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    div()
                                        .id(("fact_edit", idx))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.accent.default)
                                        .cursor_pointer()
                                        .px_1()
                                        .child("✎")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                FactsMsg::OpenFactEditor(Some(fid)),
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("fact_del", idx))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .cursor_pointer()
                                        .px_1()
                                        .child("✕")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                FactsMsg::ConfirmDeleteFact(
                                                    pid_for_del.clone(),
                                                    fid,
                                                ),
                                                cx,
                                            );
                                        })),
                                ),
                        )
                    }
                } else {
                    row
                }
            } else {
                row
            };

            facts_col = facts_col.child(row);
        }

        if !has_birth_or_death && detail.facts.iter().all(|f| !f.has_visible_value) {
            facts_col = facts_col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.border.default)
                    .child(t.no_facts),
            );
        }

        // Add event button (local persons only)
        if is_local {
            facts_col = facts_col.child(
                div()
                    .id("add_fact_btn")
                    .mt_1()
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .text_color(theme.tokens.colors.accent.default)
                    .cursor_pointer()
                    .child("+ Agregar evento")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(FactsMsg::OpenFactEditor(None), cx);
                    })),
            );
        }

        facts_col
    }

    pub(crate) fn render_fact_editor_modal(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        if !self.explorer.fact_editor.open {
            return div().into_any_element();
        }

        let theme = &self.theme;
        let is_edit = self.explorer.fact_editor.editing_id.is_some();
        let title = if is_edit {
            "Editar evento"
        } else {
            "Nuevo evento"
        };
        let fact_type = self.explorer.fact_editor.fact_type.clone();
        let date_input = self.explorer.fact_editor.date_input.clone();
        let place_input = self.explorer.fact_editor.place_input.clone();
        let value_input = self.explorer.fact_editor.value_input.clone();
        let error = self.explorer.fact_editor.error.clone();

        let fact_types = &[
            ("baptism", "Bautismo"),
            ("burial", "Entierro"),
            ("residence", "Residencia"),
            ("occupation", "Ocupación"),
            ("education", "Educación"),
            ("religion", "Religión"),
            ("military", "Servicio militar"),
            ("immigration", "Inmigración"),
            ("emigration", "Emigración"),
            ("naturalization", "Naturalización"),
            ("custom", "Personalizado"),
        ];

        let type_pills =
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .mb_2()
                .children(fact_types.iter().enumerate().map(|(i, (key, label))| {
                    let key_s: &'static str = key;
                    let active = fact_type == *key;
                    div()
                        .id(("ft_pill", i))
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .rounded_md()
                        .cursor_pointer()
                        .border_1()
                        .border_color(if active {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.border.default
                        })
                        .text_color(if active {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.text.secondary
                        })
                        .child(*label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(FactsMsg::SetFactEditorType(key_s.to_string()), cx);
                        }))
                }));

        let modal = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.5,
            })
            .child(
                div()
                    .bg(theme.tokens.colors.bg.elevated)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded_lg()
                    .p_4()
                    .w(px(420.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.primary)
                            .child(title),
                    )
                    .child(type_pills)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child("Fecha"),
                            )
                            .child(date_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child("Lugar"),
                            )
                            .child(place_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child("Valor / descripción (opcional)"),
                            )
                            .child(value_input.clone()),
                    )
                    // Media attachment section (only when editing an existing fact)
                    .when_some(self.explorer.fact_editor.editing_id, |d, fact_id| {
                        let image_blobs: Vec<_> = self
                            .explorer
                            .person_media_blobs
                            .iter()
                            .filter(|b| b.is_image())
                            .collect();
                        if image_blobs.is_empty() {
                            return d;
                        }

                        let mut media_row = div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child("Adjuntar imagen"),
                            )
                            .child(div().flex().flex_row().gap_1().flex_wrap().children(
                                image_blobs.into_iter().enumerate().map(|(i, blob)| {
                                    let bid = blob.id;
                                    let already = blob.fact_id == Some(fact_id);
                                    let path = self.explorer.media_blob_cache.get(&bid).cloned();
                                    let frame = div()
                                        .id(("attach_blob", i))
                                        .w(px(48.0))
                                        .h(px(48.0))
                                        .rounded_md()
                                        .border_2()
                                        .border_color(if already {
                                            theme.tokens.colors.accent.default
                                        } else {
                                            theme.tokens.colors.border.default
                                        })
                                        .overflow_hidden()
                                        .cursor_pointer();
                                    let frame = if let Some(p) = path {
                                        frame.child(
                                            gpui::img(std::sync::Arc::<std::path::Path>::from(
                                                p.as_path(),
                                            ))
                                            .w_full()
                                            .h_full()
                                            .object_fit(gpui::ObjectFit::Cover),
                                        )
                                    } else {
                                        frame.child(
                                            div()
                                                .w_full()
                                                .h_full()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(8.0))
                                                .text_color(theme.tokens.colors.text.disabled)
                                                .child(blob.ext_hint()),
                                        )
                                    };
                                    if already {
                                        frame.on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                FactsMsg::DetachBlobFromFact(bid),
                                                cx,
                                            );
                                        }))
                                    } else {
                                        frame.on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                FactsMsg::AttachBlobToFact(bid, fact_id),
                                                cx,
                                            );
                                        }))
                                    }
                                }),
                            ));
                        d.child(media_row)
                    })
                    .when_some(error, |d, err| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.error)
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .justify_end()
                            .mt_1()
                            .child(
                                div()
                                    .id("fact_editor_cancel")
                                    .px_3()
                                    .py_1()
                                    .text_xs()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("Cancelar")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(FactsMsg::CloseFactEditor, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("fact_editor_save")
                                    .px_3()
                                    .py_1()
                                    .text_xs()
                                    .bg(theme.tokens.colors.accent.default)
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(gpui::white())
                                    .child("Guardar")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(FactsMsg::SaveFact, cx);
                                    })),
                            ),
                    ),
            );

        modal.into_any_element()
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
