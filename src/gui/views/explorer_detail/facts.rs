use super::*;

impl GpuiRoot {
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
        let _person_id_for_facts = person_id.clone();

        let quick_birth_input = self.explorer.quick_birth_place_input.clone();
        let quick_death_input = self.explorer.quick_death_place_input.clone();

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let bevel = &theme.tokens.colors.bevel;
        let mut facts_col = {
            use crate::gui::theme::apply_raised_bevel_w95;
            let base = div()
                .p_3()
                .bg(if is_win95 { bevel.face } else { theme.tokens.colors.bg.panel })
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            if is_win95 { apply_raised_bevel_w95(base, bevel) } else { base }
        };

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
                                            ExplorerMsg::QuickSetDeathPlace(person_id2.clone(), val),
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
                            .text_color(theme.tokens.colors.text.primary)
                            .child(death_val),
                    )
            });
        }

        // Facts from GEDCOM (read-only)
        if !detail.facts.is_empty() {
            facts_col = facts_col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child({
                        let mut col = div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_xs();

                        for (i, fact) in detail.facts.iter().enumerate() {
                            let fact_id = fact.fact_id;
                            let fact_type_label = translate_fact_label(&fact.fact_type);
                            let date = fact.date_original.as_deref().unwrap_or("");
                            let place = fact.place_original.as_deref().unwrap_or("");
                            let fact_txt = if place.is_empty() {
                                date.to_string()
                            } else if date.is_empty() {
                                place.to_string()
                            } else {
                                format!("{} · {}", date, place)
                            };

                            col = col.child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .items_start()
                                    .child(
                                        div()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .w(px(80.0))
                                            .flex_shrink_0()
                                            .child(fact_type_label.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_1()
                                            .gap_1()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_color(theme.tokens.colors.text.primary)
                                                    .child(fact_txt),
                                            )
                                            .when(is_local, |d| {
                                                d.child(
                                                    div()
                                                        .id(gpui::ElementId::named_usize("fact_edit", i))
                                                        .px_1()
                                                        .text_color(theme.tokens.colors.accent.default)
                                                        .cursor_pointer()
                                                        .child("✎ Editar")
                                                        .on_click(
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.handle_message(
                                                                    FactsMsg::OpenFactEditor(
                                                                        fact_id,
                                                                    ),
                                                                    cx,
                                                                );
                                                            }),
                                                        ),
                                                )
                                            }),
                                    ),
                            );
                        }

                        col
                    }),
            );
        } else if has_birth_or_death {
            // Show blank state only if there are no facts and no birth/death
        } else {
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
        let reduce_fx = theme.reduce_effects;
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
            .bg(gpui::rgba(0x00000088))
            .child(
                div()
                    .w_96()
                    .p_6()
                    .rounded_lg()
                    .bg(theme.tokens.colors.bg.panel)
                    .when(!reduce_fx, |d| d.shadow_lg())
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(type_pills)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(theme.tokens.colors.text.secondary)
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
                                                    .text_sm()
                                                    .text_color(theme.tokens.colors.text.secondary)
                                                    .child("Lugar"),
                                            )
                                            .child(place_input.clone()),
                                    )
                                    .when(fact_type == "custom", |v| {
                                        v.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(theme.tokens.colors.text.secondary)
                                                        .child("Descripción"),
                                                )
                                                .child(value_input.clone()),
                                        )
                                    }),
                            )
                            .when(error.as_deref().unwrap_or("").len() > 0, |v| {
                                v.child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.tokens.colors.status.error)
                                        .child(error.clone().unwrap_or_default()),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .justify_end()
                                    .child(
                                        div()
                                            .id("fact_editor_cancel")
                                            .px_4()
                                            .py_2()
                                            .text_sm()
                                            .text_color(theme.tokens.colors.accent.default)
                                            .cursor_pointer()
                                            .child("Cancelar")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.handle_message(FactsMsg::CloseFactEditor, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("fact_editor_save")
                                            .px_4()
                                            .py_2()
                                            .text_sm()
                                            .bg(theme.tokens.colors.accent.default)
                                            .text_color(theme.tokens.colors.text.primary)
                                            .cursor_pointer()
                                            .rounded_md()
                                            .child("Guardar")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.handle_message(FactsMsg::SaveFact, cx);
                                            })),
                                    ),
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
