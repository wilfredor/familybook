use gpui::{IntoElement, MouseButton, MouseMoveEvent, SharedString, div, prelude::*, px};

use crate::gui::messages::{ExplorerMsg, FactsMsg};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_rels_spouses_section(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&current_pid);
        let fs_connected = self.fs.fs_connected;
        let _is_stub = !is_local_person
            && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let _name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| current_pid.clone());
        let spinner_frame = crate::gui::SPINNER_FRAMES
            [(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
        let syncing_ids = &self.sync.syncing_person_ids;
        let rel_link_mode_clone = self.rel_link.mode.clone();
        let link_search = self.rel_link.input.read(cx).content().to_lowercase();
        let rel_link_input_entity = self.rel_link.input.clone();
        let link_candidates = self.link_candidates_for(&current_pid, detail, &link_search);
        let pid_add = current_pid.clone();
        let pid_link = current_pid.clone();
        let spouses = detail
            .grouped_relationships
            .get("spouses")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        let spouse_link_active = rel_link_mode_clone
            .as_ref()
            .is_some_and(|m| m.link_type == "spouse");

        let mut group_col = div().flex().flex_col().gap_1().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.spouse_section),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            button(
                                theme,
                                "+ Vincular",
                                ButtonVariant::Subtle,
                                ControlSize::Xs,
                                false,
                            )
                            .id("link_spouse_btn")
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_rel_link_mode(pid_link.clone(), "spouse", window, cx);
                                },
                            )),
                        )
                        .child(
                            button(
                                theme,
                                "+ New",
                                ButtonVariant::Primary,
                                ControlSize::Xs,
                                false,
                            )
                            .id("add_spouse_btn")
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.open_person_form(
                                        FormContext::AsSpouseOf(pid_add.clone()),
                                        cx,
                                    );
                                },
                            )),
                        ),
                ),
        );

        // Autocomplete panel to link an existing spouse
        if spouse_link_active {
            let mut cand_col = div()
                .mt_1()
                .p_2()
                .bg(theme.tokens.colors.bg.panel_muted)
                .rounded(theme.corner(3.0))
                .flex()
                .flex_col()
                .gap_1()
                .child(rel_link_input_entity.clone());

            if link_candidates.is_empty() && !link_search.is_empty() {
                cand_col = cand_col.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.no_results),
                );
            }
            for (ci, cand) in link_candidates.iter().enumerate() {
                let cand_pid = cand.person_id.clone();
                let cand_name = cand.name.clone().unwrap_or_else(|| cand.person_id.clone());
                let cand_year: Option<String> = cand.birth_date.as_deref().and_then(|d| {
                    let mut buf = String::new();
                    for c in d.chars() {
                        if c.is_ascii_digit() {
                            buf.push(c);
                            if buf.len() == 4 {
                                return Some(format!("n.{buf}"));
                            }
                        } else {
                            buf.clear();
                        }
                    }
                    None
                });
                let cand_row_id = format!("sc_row_{ci}");
                let cand_btn_id = format!("sc_btn_{ci}");
                cand_col = cand_col.child(
                    div()
                        .id(SharedString::from(cand_row_id))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_0p5()
                        .rounded(theme.corner(3.0))
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.primary)
                                        .child(cand_name),
                                )
                                .when_some(cand_year, |d, yr| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.disabled)
                                            .child(yr),
                                    )
                                }),
                        )
                        .child(
                            button(
                                theme,
                                "Vincular",
                                ButtonVariant::Secondary,
                                ControlSize::Xs,
                                false,
                            )
                            .id(SharedString::from(cand_btn_id))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.handle_message(
                                        ExplorerMsg::DoLinkExistingPerson(cand_pid.clone()),
                                        cx,
                                    );
                                },
                            )),
                        ),
                );
            }
            cand_col = cand_col.child(
                div()
                    .id("cancel_spouse_link")
                    .mt_1()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .cursor_pointer()
                    .hover(|h| h.text_color(theme.tokens.colors.status.error))
                    .child(t.cancel)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(ExplorerMsg::CloseRelLinkMode, cx);
                    })),
            );
            group_col = group_col.child(cand_col);
        }

        if spouses.is_empty() {
            group_col = group_col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.border.default)
                    .child(t.no_spouse),
            );
        }
        for r in spouses.iter().take(4) {
            let rel_summary = detail.related_people.get(&r.related_person_id);
            let maybe_name = rel_summary
                .and_then(|p| p.name.as_deref())
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_string);
            let nav_pid = r.related_person_id.clone();
            let sync_pid = r.related_person_id.clone();
            let unlink_pid = current_pid.clone();
            let unlink_rt = r.relation_type.clone();
            let unlink_rid = r.related_person_id.clone();
            let row_id = format!("spouse_row_{}", r.related_person_id);
            let name_id = format!("spouse_name_{}", r.related_person_id);
            let btn_id = format!("spouse_unlink_{}", r.related_person_id);
            let sync_btn_id = format!("spouse_sync_{}", r.related_person_id);
            let hover_pid_enter = r.related_person_id.clone();
            let hover_pid_leave = r.related_person_id.clone();
            let is_row_hovered =
                self.explorer.hovered_relative.as_deref() == Some(r.related_person_id.as_str());
            let is_fs_stub = maybe_name.is_none()
                && !crate::gui::is_local_person(&r.related_person_id)
                && rel_summary.map_or(true, |p| p.is_stub != 0);
            let is_syncing = syncing_ids.contains(&r.related_person_id);

            // Hover-reveal bio for spouse rows.
            let bio_hint: Option<String> = if is_row_hovered {
                rel_summary.and_then(|s| {
                    if let Some(ls) = s.lifespan.as_deref().filter(|v| !v.is_empty()) {
                        return Some(ls.to_string());
                    }
                    let b = s.birth_date.as_deref().unwrap_or("").trim();
                    let d = s.death_date.as_deref().unwrap_or("").trim();
                    match (!b.is_empty(), !d.is_empty()) {
                        (true, true) => Some(format!("{b} – {d}")),
                        (true, false) => Some(format!("n. {b}")),
                        (false, true) => Some(format!("† {d}")),
                        _ => None,
                    }
                })
            } else {
                None
            };

            let name_el: gpui::AnyElement = if let Some(pname) = maybe_name {
                let pid_for_hover = r.related_person_id.clone();
                div()
                    .id(SharedString::from(name_id))
                    .flex_1()
                    .relative()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "spouse-name-hover-hitbox-{}",
                                r.related_person_id
                            )))
                            .on_hover(cx.listener({
                                let pid_for_hover = pid_for_hover.clone();
                                move |this, hovered, _, cx| {
                                    if *hovered {
                                        if this.layout.person_id_overlay_pid.is_some()
                                            && this.layout.person_id_overlay_pid.as_deref()
                                                != Some(pid_for_hover.as_str())
                                        {
                                            return;
                                        }
                                        let entering = this.layout.person_id_overlay_pid.as_deref()
                                            != Some(pid_for_hover.as_str());
                                        this.layout.person_id_overlay_trigger_hovered = true;
                                        this.layout.person_id_overlay_hovered = false;
                                        if entering {
                                            this.layout.person_id_overlay_anchor = None;
                                            if this.layout.person_id_overlay_pid.as_deref()
                                                != Some(pid_for_hover.as_str())
                                            {
                                                this.layout.person_id_overlay_copied_pid = None;
                                            }
                                        }
                                        this.layout.person_id_overlay_pid = Some(pid_for_hover.clone());
                                        cx.notify();
                                    } else {
                                        this.layout.person_id_overlay_trigger_hovered = false;
                                        if this.layout.person_id_overlay_pid.as_deref()
                                            == Some(pid_for_hover.as_str())
                                        {
                                            this.schedule_person_id_overlay_hide(
                                                pid_for_hover.clone(),
                                                cx,
                                            );
                                        }
                                        cx.notify();
                                    }
                                }
                            }))
                            .on_mouse_move(cx.listener({
                                let pid_for_hover = pid_for_hover.clone();
                                move |this, ev: &MouseMoveEvent, _, cx| {
                                    if this.layout.person_id_overlay_pid.as_deref()
                                        == Some(pid_for_hover.as_str())
                                        && this.layout.person_id_overlay_anchor.is_none()
                                    {
                                        this.layout.person_id_overlay_anchor = Some((
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        ));
                                        cx.notify();
                                    }
                                }
                            }))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.text_color(theme.tokens.colors.accent.hover))
                            .truncate()
                            .child(pname)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.load_person_detail_for_id(nav_pid.clone(), cx);
                                }),
                            ),
                    )
                    .into_any_element()
            } else {
                div()
                    .id(SharedString::from(name_id))
                    .flex_1()
                    .text_xs()
                    .text_color(if is_syncing {
                        theme.tokens.colors.status.warning
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child(if is_syncing {
                        "Syncing...".to_string()
                    } else {
                        r.related_person_id.clone()
                    })
                    .into_any_element()
            };
            // Marriage date/place for this spouse
            let marriage_fact = self
                .explorer
                .marriage_facts
                .iter()
                .find(|f| f.related_person_id == r.related_person_id && f.fact_type == "marriage")
                .cloned();
            let marriage_line: Option<String> = marriage_fact
                .as_ref()
                .map(|f| {
                    let d = f.date_original.clone().unwrap_or_default();
                    let p = f.place_original.clone().unwrap_or_default();
                    match (!d.is_empty(), !p.is_empty()) {
                        (true, true) => format!("♥ {d} · {p}"),
                        (true, false) => format!("♥ {d}"),
                        (false, true) => format!("♥ {p}"),
                        _ => String::new(),
                    }
                })
                .filter(|s| !s.is_empty());
            let spouse_id_for_edit = r.related_person_id.clone();
            let is_local_for_edit = is_local_person;

            let hover_row_id = format!("spouse_inner_row_{}", r.related_person_id);
            let mut row = div()
                .id(SharedString::from(row_id))
                .flex()
                .flex_col()
                .gap_0p5()
                .px_2()
                .py_0p5()
                .bg(theme.tokens.colors.bg.app)
                .rounded(theme.corner(4.0))
                .child(
                    div()
                        .id(SharedString::from(hover_row_id))
                        .flex()
                        .items_center()
                        .gap_2()
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if *hovered {
                                this.explorer.hovered_relative = Some(hover_pid_enter.clone());
                                cx.notify();
                            } else if this.explorer.hovered_relative.as_deref()
                                == Some(hover_pid_leave.as_str())
                            {
                                this.explorer.hovered_relative = None;
                                cx.notify();
                            }
                        }))
                        .child(name_el)
                        // Sync/stub controls inline in the name row
                        .when(is_fs_stub, |d: gpui::Stateful<gpui::Div>| {
                            if is_syncing {
                                d.child(
                                    div()
                                        .id(SharedString::from(sync_btn_id.clone()))
                                        .px_1()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.status.warning)
                                        .child(spinner_frame),
                                )
                            } else if fs_connected {
                                d.child(
                                    button(
                                        theme,
                                        "⬇",
                                        ButtonVariant::Subtle,
                                        ControlSize::Xs,
                                        false,
                                    )
                                    .id(SharedString::from(sync_btn_id.clone()))
                                    .text_color(theme.tokens.colors.status.warning)
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.sync_single_person(sync_pid.clone(), cx);
                                        },
                                    )),
                                )
                            } else {
                                d.child(
                                    div()
                                        .id(SharedString::from(sync_btn_id.clone()))
                                        .px_1()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("·"),
                                )
                            }
                        })
                        // Hover-reveal bio chip
                        .when_some(bio_hint, |d: gpui::Stateful<gpui::Div>, bio| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .flex_shrink_0()
                                    .child(bio),
                            )
                        })
                        // Hover-reveal marriage edit + delete buttons
                        .when(
                            is_row_hovered && is_local_for_edit,
                            |d: gpui::Stateful<gpui::Div>| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "marriage_edit_{}",
                                            spouse_id_for_edit.clone()
                                        )))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.accent.default)
                                        .cursor_pointer()
                                        .px_1()
                                        .child("♥ Editar")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                FactsMsg::OpenMarriageEditor(
                                                    spouse_id_for_edit.clone(),
                                                ),
                                                cx,
                                            );
                                        })),
                                )
                            },
                        )
                        .when(is_row_hovered, |d: gpui::Stateful<gpui::Div>| {
                            d.child(
                                button(theme, "✕", ButtonVariant::Danger, ControlSize::Xs, false)
                                    .id(SharedString::from(btn_id))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.handle_message(
                                            ExplorerMsg::ConfirmDeleteRel {
                                                person_id: unlink_pid.clone(),
                                                relation_type: unlink_rt.clone(),
                                                related_person_id: unlink_rid.clone(),
                                            },
                                            cx,
                                        );
                                    })),
                            )
                        })
                        .when(!is_row_hovered, |d: gpui::Stateful<gpui::Div>| {
                            d.child(div().w(px(24.0)))
                        }),
                );

            // Marriage date/place line (always visible if data exists)
            if let Some(line) = marriage_line {
                row = row.child(
                    div()
                        .pl_1()
                        .text_size(gpui::px(9.0))
                        .text_color(theme.tokens.colors.text.muted)
                        .child(line),
                );
            }

            group_col = group_col.child(row);
        }

        // Marriage editor modal
        if self.explorer.marriage_editor.open {
            let theme = &self.theme;
            let date_ent = self.explorer.marriage_editor.date_input.clone();
            let place_ent = self.explorer.marriage_editor.place_input.clone();
            let err = self.explorer.marriage_editor.error.clone();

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
                        .w(px(340.0))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.tokens.colors.text.primary)
                                .child("Datos del matrimonio"),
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
                                        .child("Fecha"),
                                )
                                .child(date_ent),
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
                                .child(place_ent),
                        )
                        .when_some(err, |d, e| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.error)
                                    .child(e),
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
                                        .id("marriage_cancel")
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
                                            this.handle_message(FactsMsg::CloseMarriageEditor, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("marriage_save")
                                        .px_3()
                                        .py_1()
                                        .text_xs()
                                        .bg(theme.tokens.colors.accent.default)
                                        .rounded_md()
                                        .cursor_pointer()
                                        .text_color(gpui::white())
                                        .child("Guardar")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.handle_message(FactsMsg::SaveMarriageFact, cx);
                                        })),
                                ),
                        ),
                );
            group_col = group_col.child(modal);
        }

        group_col.into_any_element()
    }
}
