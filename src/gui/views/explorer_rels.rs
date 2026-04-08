use gpui::{IntoElement, MouseButton, MouseMoveEvent, SharedString, div, prelude::*, px};

use crate::gui::GpuiRoot;
use crate::gui::messages::{ExplorerMsg, SyncMsg};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};

impl GpuiRoot {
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

    // ─── Shared helpers ───────────────────────────────────────────────────────

    /// Render a single relationship person row (parent or child), with name link,
    /// optional sync button, and unlink button.
    ///
    /// `rel_kind` is a short string used to build stable widget IDs (e.g. "parent", "child").
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_rel_person_row(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        r: &familybook::db::person_detail::GroupedRelationship,
        current_pid: &str,
        rel_kind: &str,
        fs_connected: bool,
        spinner_frame: &'static str,
        syncing_ids: &std::collections::HashSet<String>,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let rel_summary = detail.related_people.get(&r.related_person_id);
        let maybe_name = rel_summary
            .and_then(|p| p.name.as_deref())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string);
        let nav_pid = r.related_person_id.clone();
        let sync_pid = r.related_person_id.clone();
        let unlink_pid = current_pid.to_string();
        let unlink_rt = r.relation_type.clone();
        let unlink_rid = r.related_person_id.clone();
        let row_id = format!("{rel_kind}_row_{}", r.related_person_id);
        let name_id = format!("{rel_kind}_name_{}", r.related_person_id);
        let btn_id = format!("{rel_kind}_unlink_{}", r.related_person_id);
        let hover_pid = r.related_person_id.clone();
        let hover_pid_leave = r.related_person_id.clone();
        let is_row_hovered =
            self.explorer.hovered_relative.as_deref() == Some(r.related_person_id.as_str());
        let sync_btn_id = format!("{rel_kind}_sync_{}", r.related_person_id);
        let is_fs_stub = maybe_name.is_none()
            && !crate::gui::is_local_person(&r.related_person_id)
            && rel_summary.map_or(true, |p| p.is_stub != 0);
        let is_syncing = syncing_ids.contains(&r.related_person_id);

        // Compute bio summary string for hover-reveal (lifespan or raw dates).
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
                            "{rel_kind}-name-hover-hitbox-{}",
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
                                    this.layout.person_id_overlay_anchor =
                                        Some((f32::from(ev.position.x), f32::from(ev.position.y)));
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
        let mut row = div()
            .id(SharedString::from(row_id))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_0p5()
            .bg(theme.tokens.colors.bg.app)
            .rounded(px(4.0))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let new_hover = if *hovered {
                    Some(hover_pid.clone())
                } else {
                    None
                };
                // Only clear if this row was the one hovered (avoid clearing sibling rows)
                if !*hovered {
                    if this.explorer.hovered_relative.as_deref() == Some(hover_pid_leave.as_str()) {
                        this.explorer.hovered_relative = None;
                        cx.notify();
                    }
                } else {
                    this.explorer.hovered_relative = new_hover;
                    cx.notify();
                }
            }))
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
                            this.handle_message(SyncMsg::SyncSinglePerson(sync_pid.clone()), cx);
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
        // Hover-reveal bio: show lifespan/dates between name and unlink button.
        if let Some(bio) = bio_hint {
            row = row.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .flex_shrink_0()
                    .child(bio),
            );
        }

        if is_row_hovered {
            row = row.child(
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
            );
        } else {
            // Reserve space so layout doesn't shift on hover
            row = row.child(div().w(px(24.0)));
        }
        row.into_any_element()
    }

    /// Render the "link existing person" autocomplete panel for a given link type.
    ///
    /// `link_type` is one of "parent", "child", "spouse".
    /// `id_prefix` is a short string used to make widget IDs unique per section (e.g. "pc", "cc").
    /// `cancel_btn_id` is the id used for the cancel button.
    pub(crate) fn render_rel_link_panel(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        link_type: &str,
        id_prefix: &str,
        cancel_btn_id: &str,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let rel_link_mode_clone = self.rel_link.mode.clone();
        let link_search = self.rel_link.input.read(cx).content().to_lowercase();
        let rel_link_input_entity = self.rel_link.input.clone();
        let link_candidates = self.link_candidates_for(&current_pid, detail, &link_search);
        let panel_active = rel_link_mode_clone
            .as_ref()
            .is_some_and(|m| m.link_type == link_type);

        if !panel_active {
            return div().into_any_element();
        }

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
            let cand_row_id = format!("{id_prefix}_row_{ci}");
            let cand_btn_id = format!("{id_prefix}_btn_{ci}");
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
                        crate::gui::ui::primitives::button(
                            theme,
                            "Vincular",
                            crate::gui::ui::primitives::ButtonVariant::Secondary,
                            crate::gui::ui::primitives::ControlSize::Xs,
                            false,
                        )
                        .id(SharedString::from(cand_btn_id))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                ExplorerMsg::DoLinkExistingPerson(cand_pid.clone()),
                                cx,
                            );
                        })),
                    ),
            );
        }
        let cancel_id = cancel_btn_id.to_string();
        cand_col = cand_col.child(
            div()
                .id(SharedString::from(cancel_id))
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
        cand_col.into_any_element()
    }
}
