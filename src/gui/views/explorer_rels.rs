use gpui::{IntoElement, MouseButton, SharedString, div, prelude::*, px};

use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_rels_mini_graph(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let g_fathers = detail
            .grouped_relationships
            .get("father")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_mothers = detail
            .grouped_relationships
            .get("mother")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_gparents = detail
            .grouped_relationships
            .get("parent")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_spouses = detail
            .grouped_relationships
            .get("spouses")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_children = detail
            .grouped_relationships
            .get("children")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
    
        let g_all_parents: Vec<_> = g_fathers
            .iter()
            .chain(g_mothers.iter())
            .chain(g_gparents.iter())
            .collect();
    
        let current_name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| current_pid.clone());
    
        // vertical connector (built inline where needed)
        let mk_connector_v = || {
            div().flex().justify_center().child(
                div()
                    .w(px(1.0))
                    .h(px(10.0))
                    .bg(theme.tokens.colors.border.default),
            )
        };
    
        // ── Parents row ──
        let parents_row: gpui::AnyElement = if g_all_parents.is_empty() {
            div().into_any_element()
        } else {
            let mut row = div().flex().flex_wrap().gap_1().justify_center();
            for (i, r) in g_all_parents.iter().take(4).enumerate() {
                let pid_nav = r.related_person_id.clone();
                let maybe_name = detail
                    .related_people
                    .get(&r.related_person_id)
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let chip_id = format!("gp_chip_{i}");
                if let Some(pname) = maybe_name {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                            .child(pname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_person_detail_for_id(pid_nav.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(r.related_person_id.clone()),
                    );
                }
            }
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(row)
                .child(mk_connector_v())
                .into_any_element()
        };
    
        // ── Center row: [person] — [spouse(s)] ──
        let person_chip = div()
            .px_3()
            .py_1()
            .bg(theme.tokens.colors.bg.hover)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(px(6.0))
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.tokens.colors.text.primary)
            .child(current_name.chars().take(22).collect::<String>());
    
        let center_row: gpui::AnyElement = if g_spouses.is_empty() {
            div()
                .flex()
                .justify_center()
                .child(person_chip)
                .into_any_element()
        } else {
            let mut row = div()
                .flex()
                .items_center()
                .justify_center()
                .child(person_chip)
                .child(
                    div()
                        .w(px(10.0))
                        .h(px(1.0))
                        .bg(theme.tokens.colors.border.default),
                );
            for (i, r) in g_spouses.iter().take(2).enumerate() {
                let pid_nav = r.related_person_id.clone();
                let maybe_name = detail
                    .related_people
                    .get(&r.related_person_id)
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let chip_id = format!("gs_chip_{i}");
                if let Some(pname) = maybe_name {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                            .child(pname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_person_detail_for_id(pid_nav.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(r.related_person_id.clone()),
                    );
                }
            }
            row.into_any_element()
        };
    
        // ── Children row ──
        let children_row: gpui::AnyElement = if g_children.is_empty() {
            div().into_any_element()
        } else {
            let mut row = div().flex().flex_wrap().gap_1().justify_center();
            for (i, r) in g_children.iter().take(6).enumerate() {
                let pid_nav = r.related_person_id.clone();
                let maybe_name = detail
                    .related_people
                    .get(&r.related_person_id)
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let chip_id = format!("gc_chip_{i}");
                if let Some(pname) = maybe_name {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                            .child(pname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_person_detail_for_id(pid_nav.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(r.related_person_id.clone()),
                    );
                }
            }
            let extra = g_children.len().saturating_sub(6);
            if extra > 0 {
                row = row.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(px(4.0))
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(format!("+{extra} more")),
                );
            }
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(mk_connector_v())
                .child(row)
                .into_any_element()
        };
    
        let graph_box = div()
            .mb_1()
            .p_2()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(4.0))
            .flex()
            .flex_col()
            .items_center()
            .child(parents_row)
            .child(center_row)
            .child(children_row);
    
        graph_box.into_any_element()
    }

    pub(crate) fn render_rels_parents_section(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let header = self.render_rels_parents_header(detail, cx);
        let link_panel = self.render_rels_parents_link_panel(detail, cx);
        let rows = self.render_rels_parents_rows(detail, cx);

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(header)
            .child(link_panel)
            .child(rows)
            .into_any_element()
    }

    pub(crate) fn render_rels_spouses_section(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let is_local_person = current_pid.starts_with("GED-");
        let fs_connected = self.fs_connected;
        let is_stub = !is_local_person && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let name = detail.person.name.clone().unwrap_or_else(|| current_pid.clone());
        let spinner_frames = ["\u{27F3}", "\u{21BB}", "\u{27F2}", "\u{21BA}"];
        let spinner_frame = spinner_frames[(self.sync_progress_completed as usize) % spinner_frames.len()];
        let syncing_ids = &self.syncing_person_ids;
        let rel_link_mode_clone = self.rel_link_mode.clone();
        let link_search = self.rel_link_input.read(cx).content().to_lowercase();
        let rel_link_input_entity = self.rel_link_input.clone();
        let already_linked_ids: std::collections::HashSet<String> = detail
            .grouped_relationships
            .values()
            .flat_map(|v| v.iter().map(|r| r.related_person_id.clone()))
            .collect();
        let link_candidates: Vec<familybook::db::people::PersonLookupRow> =
            if link_search.is_empty() {
                vec![]
            } else {
                self.person_lookup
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
                                    this.rel_link_mode = Some(crate::gui::RelLinkMode {
                                        current_pid: pid_link.clone(),
                                        link_type: "spouse".to_string(),
                                        link_type_label: "spouse".to_string(),
                                    });
                                    let fh = this.rel_link_input.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                    cx.notify();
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
                .rounded(px(3.0))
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
                        .rounded(px(3.0))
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
                                    this.do_link_existing_person(cand_pid.clone(), cx);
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
                    .child("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.rel_link_mode = None;
                        this.rel_link_input.update(cx, |i, _| i.clear());
                        cx.notify();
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
            let is_fs_stub = maybe_name.is_none()
                && !r.related_person_id.starts_with("GED-")
                && rel_summary.map_or(true, |p| p.is_stub != 0);
            let is_syncing = syncing_ids.contains(&r.related_person_id);
            let name_el: gpui::AnyElement = if let Some(pname) = maybe_name {
                let pid_for_hover = r.related_person_id.clone();
                let hover_key = format!("spouse-id-{}", r.related_person_id);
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
                                let hover_key = hover_key.clone();
                                move |this, hovered, _, cx| {
                                    if *hovered {
                                        if this.person_id_tooltip.as_deref()
                                            != Some(hover_key.as_str())
                                        {
                                            this.person_id_tooltip = Some(hover_key.clone());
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
                    .child(
                        self.person_id_hover_chip(pid_for_hover, hover_key.clone(), cx)
                            .absolute()
                            .left(px(0.0))
                            .top(px(16.0)),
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
            let mut row = div()
                .id(SharedString::from(row_id))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_0p5()
                .bg(theme.tokens.colors.bg.app)
                .rounded(px(4.0))
                .child(name_el);
            if is_fs_stub {
                if is_syncing {
                    row = row.child(
                        div()
                            .id(SharedString::from(sync_btn_id))
                            .px_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.status.warning)
                            .child(spinner_frame),
                    );
                } else if fs_connected {
                    row = row.child(
                        button(theme, "⬇", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id(SharedString::from(sync_btn_id))
                            .text_color(theme.tokens.colors.status.warning)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.sync_single_person(sync_pid.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(sync_btn_id))
                            .px_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("·"),
                    );
                }
            }
            row = row.child(
                button(theme, "✕", ButtonVariant::Danger, ControlSize::Xs, false)
                    .id(SharedString::from(btn_id))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rel_delete_confirm =
                            Some((unlink_pid.clone(), unlink_rt.clone(), unlink_rid.clone()));
                        cx.notify();
                    })),
            );
            group_col = group_col.child(row);
        }
    
        group_col.into_any_element()
    }

    pub(crate) fn render_rels_children_section(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let header = self.render_rels_children_header(detail, cx);
        let link_panel = self.render_rels_children_link_panel(detail, cx);
        let rows = self.render_rels_children_rows(detail, cx);

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(header)
            .child(link_panel)
            .child(rows)
            .into_any_element()
    }
}
