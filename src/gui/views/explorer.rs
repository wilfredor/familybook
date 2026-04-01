use gpui::{
    ClipboardItem, Context, IntoElement, MouseButton, SharedString, div,
    prelude::*, px,
};

use crate::gui::messages::AppMessage;
use crate::gui::ui::primitives::{
    ButtonVariant, ControlSize, PanelVariant, app_panel, button, list_row,
};
use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};

impl GpuiRoot {
    pub(crate) fn person_id_hover_chip(
        &self,
        person_id: impl Into<String>,
        tooltip_key: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let pid = person_id.into();
        let key = tooltip_key.into();
        if self.person_id_tooltip.as_deref() != Some(key.as_str()) {
            return div();
        }

        // Look up the FamilySearch external ID for this person, if any.
        let fs_id: Option<String> = self
            .explorer.person_lookup
            .iter()
            .find(|p| p.person_id == pid)
            .and_then(|p| p.fs_id.clone());

        // If the FS ID equals the internal person_id, the person was imported directly
        // from FamilySearch — no need to show it twice.
        let fs_id_differs = fs_id.as_deref().is_some_and(|f| f != pid.as_str());

        let copied = self.person_id_tooltip_copied.as_deref() == Some(key.as_str());
        let copy_symbol = if copied { "✓" } else { "⧉" };
        let copy_color = if copied {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.accent.default
        };

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let chip_bg = if is_win95 {
            theme.tokens.colors.bg.elevated
        } else {
            theme.tokens.colors.bg.selected
        };
        let mut chip = div()
            .px_2()
            .py_1()
            .rounded(px(theme.tokens.density.radius.md))
            .border_2()
            .border_color(theme.tokens.colors.accent.default)
            .bg(chip_bg)
            .shadow_md()
            .flex()
            .flex_col()
            .gap_0p5()
            .text_xs()
            .line_height(theme.line_height_tight());
        if is_win95 {
            chip = chip.rounded(px(0.0));
        }

        // ── FamilySearch row (shown when FS ID exists) ──────────────────────
        let show_fs_row = fs_id.is_some();
        let fs_display = fs_id.clone().unwrap_or_else(|| pid.clone());
        let fs_label = "FS";
        if show_fs_row {
            let fs_val = fs_display.clone();
            let key_fs = key.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(fs_label),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(fs_val.clone()),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .text_color(copy_color)
                            .child(copy_symbol)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(fs_val.clone()));
                                    this.person_id_tooltip_copied = Some(key_fs.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        // ── Internal ID row ─────────────────────────────────────────────────
        // Always shown when FS ID differs or there's no FS ID.
        // Label: "ID" in muted color so users can tell it's the internal/GEDCOM id.
        if !show_fs_row || fs_id_differs {
            let pid_row = pid.clone();
            let key_id = key.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("ID"),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pid_row.clone()),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(copy_symbol)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(pid_row.clone()));
                                    this.person_id_tooltip_copied = Some(key_id.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        chip
    }

    pub(crate) fn render_explorer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let filter = self.search_input.read(cx).content().to_lowercase();
        // Reset page to 0 whenever the search filter changes
        if filter != self.explorer.people_last_filter {
            self.explorer.people_last_filter = filter.clone();
            self.explorer.people_page = 0;
        }
        let filtered: Vec<_> = if filter.is_empty() {
            self.explorer.person_lookup.iter().collect()
        } else {
            self.explorer.person_lookup
                .iter()
                .filter(|p| {
                    p.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&filter)
                        || p.person_id.to_lowercase().contains(&filter)
                })
                .collect()
        };
        let total = filtered.len();
        let start = self.explorer.people_page * ITEMS_PER_PAGE;
        // Clamp to valid range in case the current page is beyond the filtered total
        let page_items: Vec<_> = if start < total {
            let end = (start + ITEMS_PER_PAGE).min(total);
            filtered[start..end].iter().map(|p| (*p).clone()).collect()
        } else {
            filtered[0..ITEMS_PER_PAGE.min(total)]
                .iter()
                .map(|p| (*p).clone())
                .collect()
        };
        let total_pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        let current_page = self.explorer.people_page.min(total_pages.saturating_sub(1));
        let has_detail = self.explorer.person_detail.is_some();
        let search_entity = self.search_input.clone();
        let people_loading = self.explorer.people_lookup_loading;

        let mut list_col = app_panel(theme, PanelVariant::Muted)
            .w(px(260.0))
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(0.0))
            .border_l_0()
            .border_t_0()
            .border_b_0()
            .overflow_hidden();

        list_col = list_col.child(
            div()
                .px_3()
                .py_2()
                .bg(theme.tokens.colors.bg.app)
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.primary)
                                .child(if people_loading {
                                    format!("{} ({})", t.menu_people, t.loading)
                                } else {
                                    format!("{} ({total})", t.menu_people)
                                }),
                        )
                        .child(
                            button(
                                theme,
                                t.people_new,
                                ButtonVariant::Primary,
                                ControlSize::Xs,
                                false,
                            )
                            .id("new_person_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_person_form(FormContext::Standalone, cx);
                            })),
                        ),
                )
                .child(search_entity.clone()),
        );

        let mut rows = div()
            .id("explorer-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .h_full();

        for (idx, person) in page_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = self
                .explorer.person_detail
                .as_ref()
                .is_some_and(|d| d.person.person_id == pid);
            // Extract birth year for disambiguation
            let birth_year: Option<String> = person.birth_date.as_deref().and_then(|d| {
                let mut buf = String::new();
                for c in d.chars() {
                    if c.is_ascii_digit() {
                        buf.push(c);
                        if buf.len() == 4 {
                            return Some(buf);
                        }
                    } else {
                        buf.clear();
                    }
                }
                None
            });
            let row = list_row(theme, is_selected, false, false)
                .id(("prow", start + idx))
                .px_3()
                .py_1()
                .items_start()
                .rounded(px(0.0))
                .border_l_0()
                .border_r_0()
                .border_t_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .min_w(px(0.0))
                        .child({
                            let hover_key = format!("person-row-id-{}", start + idx);
                            div()
                                .relative()
                                .min_w(px(0.0))
                                .id(SharedString::from(format!(
                                    "person-row-hover-trigger-{}",
                                    start + idx
                                )))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .min_w(px(0.0))
                                        .id(SharedString::from(format!(
                                            "person-row-name-hitbox-{}",
                                            start + idx
                                        )))
                                        .on_hover(cx.listener({
                                            let hover_key = hover_key.clone();
                                            move |this, hovered, _, cx| {
                                                if *hovered {
                                                    if this.person_id_tooltip.as_deref()
                                                        != Some(hover_key.as_str())
                                                    {
                                                        this.person_id_tooltip =
                                                            Some(hover_key.clone());
                                                        this.person_id_tooltip_copied = None;
                                                        cx.notify();
                                                    }
                                                } else if this.person_id_tooltip.as_deref()
                                                    == Some(hover_key.as_str())
                                                {
                                                    this.person_id_tooltip = None;
                                                    this.person_id_tooltip_copied = None;
                                                    cx.notify();
                                                }
                                            }
                                        }))
                                        .child(
                                            div()
                                                .text_sm()
                                                .line_height(theme.line_height_tight())
                                                .truncate()
                                                .child(name),
                                        )
                                        .when_some(birth_year, |d, yr| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .line_height(theme.line_height_tight())
                                                    .text_color(theme.tokens.colors.text.muted)
                                                    .child(yr),
                                            )
                                        }),
                                )
                                .child(
                                    self.person_id_hover_chip(pid.clone(), hover_key.clone(), cx)
                                        .absolute()
                                        .right(px(0.0))
                                        .top(px(-1.0)),
                                )
                        }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(AppMessage::SelectPerson(pid.clone()), cx);
                }));
            rows = rows.child(row);
        }
        if people_loading && page_items.is_empty() {
            rows = rows.child(
                list_row(theme, false, false, true).child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.people_loading),
                ),
            );
        }
        list_col = list_col.child(rows);
        if total_pages > 1 {
            list_col = list_col.child(
                div()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(theme.tokens.colors.border.muted)
                    .bg(theme.tokens.colors.bg.panel_muted)
                    .flex()
                    .gap_1()
                    .items_center()
                    .justify_between()
                    .child(
                        button(theme, "<", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("people_prev")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.explorer.people_page > 0 {
                                    let prev = this.explorer.people_page - 1;
                                    this.handle_message(AppMessage::SetPeoplePage(prev), cx);
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{}/{}", current_page + 1, total_pages)),
                    )
                    .child(
                        button(theme, ">", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("people_next")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.explorer.people_page + 1 < total_pages {
                                    let next = this.explorer.people_page + 1;
                                    this.handle_message(AppMessage::SetPeoplePage(next), cx);
                                }
                            })),
                    ),
            );
        }

        let detail_panel = if self.explorer.person_detail_loading {
            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .bg(theme.tokens.colors.bg.app)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.loading),
                )
                .into_any_element()
        } else if !has_detail {
            let is_empty_list = self.explorer.person_lookup.is_empty() && !self.explorer.people_lookup_loading;
            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .bg(theme.tokens.colors.bg.app)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(if is_empty_list {
                            t.tree_empty
                        } else {
                            t.select_person
                        }),
                )
                .when(is_empty_list, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Click \"+ New\" to add the first person"),
                    )
                    .child(
                        div().flex().mt_2().child(
                            button(
                                theme,
                                t.add_first_person,
                                ButtonVariant::Primary,
                                ControlSize::Sm,
                                false,
                            )
                            .id("empty_new_person_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_person_form(FormContext::Standalone, cx);
                            })),
                        ),
                    )
                })
                .into_any_element()
        } else {
            self.render_person_detail(cx).into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme.tokens.colors.bg.app)
            .child(list_col)
            .child(
                div()
                    .w(px(1.0))
                    .h_full()
                    .bg(theme.tokens.colors.border.default),
            )
            .child(
                div()
                    .id("explorer-detail-scroll")
                    .flex_grow()
                    .h_full()
                    .overflow_scroll()
                    .scrollbar_width(gpui::px(8.0))
                    .child(detail_panel),
            )
    }

    pub(crate) fn render_person_detail(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let _theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(detail) = self.explorer.person_detail.as_ref() else {
            return div().child(t.no_data).into_any_element();
        };

        // Spinner frame cycles through 4 states driven by the sync poller notify ticks.
        let _spinner_frame =
            crate::gui::SPINNER_FRAMES[(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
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
            &self.explorer.person_edit.input_birth_date.read(cx).content(),
        );
        let _edit_death_date_validity = crate::gui::views::person_form::validate_date(
            &self.explorer.person_edit.input_death_date.read(cx).content(),
        );
        let _edit_blocking = self.explorer.person_edit.validation.blocking.clone();
        let _edit_warnings = self.explorer.person_edit.validation.warnings.clone();
        let header = self.render_person_header(detail, cx);

        let edit_section = self.render_person_edit_section(cx);

        let facts_col = self.render_person_facts_col(detail);

        let person_confirm_dialog = self.render_person_confirm_dialog(cx);
        let rel_confirm_dialog = self.render_rel_delete_confirm_dialog(detail, cx);

        let rels_col = self.render_person_rels_col(detail, cx);

        let bio_section = self.render_bio_section(detail);

        let timeline_section = self.render_timeline_section();

        let notes_section = self.render_notes_section();

        let sources_section = self.render_sources_section();

        let memories_section = self.render_memories_section();

        let media_section = self.render_media_gallery(detail, cx);

        div()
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
            .into_any_element()
    }



    fn render_person_rels_col(&self, detail: &familybook::db::person_detail::PersonDetail, cx: &mut gpui::Context<Self>) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let _fs_connected = self.fs.fs_connected;
        let _is_stub = !is_local_person && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let _name = detail.person.name.clone().unwrap_or_else(|| fs_person_id.clone());
        let _spinner_frame = crate::gui::SPINNER_FRAMES[(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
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
            self.explorer.person_lookup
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
    rels_col = rels_col.child(self.render_rels_spouses_section(detail, cx));
    rels_col = rels_col.child(self.render_rels_children_section(detail, cx));
    rels_col
    }

    fn render_person_facts_col(&self, detail: &familybook::db::person_detail::PersonDetail) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let birth = detail.person.birth_date.clone().unwrap_or_default();
        let birth_place = detail.person.birth_place.clone().unwrap_or_default();
        let death = detail.person.death_date.clone().unwrap_or_default();
        let death_place = detail.person.death_place.clone().unwrap_or_default();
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
    if !birth.is_empty() {
        let birth_val = if birth_place.is_empty() {
            birth.clone()
        } else {
            format!("{birth} · {birth_place}")
        };
        facts_col = facts_col.child(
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
                ),
        );
    }
    if !death.is_empty() {
        let death_val = if death_place.is_empty() {
            death.clone()
        } else {
            format!("{death} · {death_place}")
        };
        facts_col = facts_col.child(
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
                ),
        );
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

