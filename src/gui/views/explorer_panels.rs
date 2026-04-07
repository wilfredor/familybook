use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::{ExplorerMsg, NotesMsg, SourcesMsg, TreeMsg},
};

impl GpuiRoot {
    pub(crate) fn render_bio_section(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if let Some(bio) = &detail.biography {
            div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(t.biography_tab),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(bio.text.chars().take(800).collect::<String>()),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        }
    }

    pub(crate) fn render_timeline_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        if self.explorer.person_detail.is_none() {
            return div().into_any_element();
        }

        let c_bg = theme.tokens.colors.bg.panel;
        let c_border = theme.tokens.colors.border.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_accent = theme.tokens.colors.accent.default;
        let c_success = theme.tokens.colors.status.success;
        let c_warn = theme.tokens.colors.status.warning;

        let entries = &self.explorer.person_timeline;
        let hist_entries = &self.explorer.person_hist_events;
        let hist_loaded = self.explorer.hist_events_loaded;
        let hist_loading = self.explorer.hist_events_loading;
        let hist_expanded = self.explorer.hist_events_expanded;

        let mut col = div()
            .p_3()
            .bg(c_bg)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_0p5();

        // Section header
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .mb_1()
                .child(div().text_sm().text_color(c_muted).child(t.timeline_tab))
                .child(
                    div()
                        .text_size(gpui::px(9.0))
                        .text_color(c_dim)
                        .child(format!("{} {}", entries.len(), t.timeline_event_label)),
                ),
        );

        // ── Personal / family events (always shown) ──────────────────────────
        for entry in entries.iter() {
            let (dot_color, type_label): (gpui::Hsla, &str) = match entry.entry_type.as_str() {
                "person_life" => (c_success, t.event_type_life),
                "person_fact" => (c_accent, t.event_type_fact),
                "family_event" => (c_warn, t.event_type_family),
                _ => (c_dim, "—"),
            };

            let mut content = div().flex().flex_col().gap_0p5().flex_1();
            content = content.child(
                div()
                    .text_xs()
                    .text_color(c_primary)
                    .child(entry.title.clone()),
            );
            if let Some(desc) = &entry.description {
                if !desc.trim().is_empty() {
                    content = content.child(
                        div()
                            .text_size(gpui::px(9.0))
                            .text_color(c_secondary)
                            .child(desc.chars().take(120).collect::<String>()),
                    );
                }
            }
            if let Some(place) = &entry.place {
                if !place.trim().is_empty() {
                    content = content.child(
                        div()
                            .text_size(gpui::px(9.0))
                            .text_color(c_dim)
                            .child(format!("📍 {place}")),
                    );
                }
            }

            col = col.child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .py_0p5()
                    .border_l_2()
                    .border_color(dot_color)
                    .child(div().ml_1().w(gpui::px(12.0))) // indent spacer
                    .child(
                        div()
                            .w(gpui::px(34.0))
                            .text_size(gpui::px(9.0))
                            .text_color(c_dim)
                            .flex_shrink_0()
                            .child(entry.year_label.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::px(46.0))
                            .text_size(gpui::px(9.0))
                            .text_color(dot_color)
                            .flex_shrink_0()
                            .child(type_label),
                    )
                    .child(content),
            );
        }

        // ── Historical events group (on-demand toggle) ────────────────────────
        let toggle_icon = if hist_expanded { "−" } else { "+" };
        let hist_label = if hist_loading {
            "Eventos históricos (cargando…)".to_string()
        } else if hist_loaded {
            if hist_entries.is_empty() {
                "Eventos históricos (sin datos para este periodo)".to_string()
            } else {
                format!("Eventos históricos ({})", hist_entries.len())
            }
        } else {
            "Eventos históricos".to_string()
        };

        col = col.child(
            div()
                .id(gpui::SharedString::from("hist_group_toggle"))
                .flex()
                .items_center()
                .gap_2()
                .py_0p5()
                .pl_1()
                .mt_1()
                .border_l_2()
                .border_color(c_dim)
                .cursor_pointer()
                .hover(|h| h.bg(c_dim.opacity(0.05)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.handle_message(ExplorerMsg::ToggleHistoricalGroup, cx);
                    }),
                )
                .child(
                    div()
                        .w(gpui::px(12.0))
                        .text_size(gpui::px(10.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c_muted)
                        .child(toggle_icon),
                )
                .child(
                    div()
                        .text_size(gpui::px(10.0))
                        .text_color(c_muted)
                        .child(hist_label),
                ),
        );

        // Expanded historical events
        if hist_expanded && hist_loaded && hist_entries.is_empty() {
            col = col.child(
                div()
                    .pl_5()
                    .py_0p5()
                    .text_size(gpui::px(9.0))
                    .text_color(c_dim)
                    .child("Sin eventos históricos registrados para este periodo."),
            );
        } else if hist_expanded && hist_loaded {
            for (g_idx, evt) in hist_entries.iter().enumerate() {
                let mut content = div().flex().flex_col().gap_0p5().flex_1();
                content = content.child(
                    div()
                        .text_xs()
                        .text_color(c_secondary)
                        .child(evt.title.clone()),
                );
                if let Some(desc) = &evt.description {
                    if !desc.trim().is_empty() {
                        content = content.child(
                            div()
                                .text_size(gpui::px(9.0))
                                .text_color(c_muted)
                                .child(desc.chars().take(200).collect::<String>()),
                        );
                    }
                }
                if let Some(scope) = &evt.historical_scope {
                    if !scope.trim().is_empty() {
                        content = content.child(
                            div()
                                .text_size(gpui::px(9.0))
                                .text_color(c_muted)
                                .child(format!("🌍 {scope}")),
                        );
                    }
                }
                col = col.child(
                    div()
                        .id(gpui::SharedString::from(format!("hist_evt_{g_idx}")))
                        .flex()
                        .items_start()
                        .gap_2()
                        .py_0p5()
                        .pl_4()
                        .border_l_2()
                        .border_color(c_muted.opacity(0.3))
                        .child(
                            div()
                                .w(gpui::px(34.0))
                                .text_size(gpui::px(9.0))
                                .text_color(c_muted)
                                .flex_shrink_0()
                                .child(evt.year_label.clone()),
                        )
                        .child(content),
                );
            }
        }

        col.into_any_element()
    }

    pub(crate) fn render_notes_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_error = theme.tokens.colors.status.error;

        let person_id = self.explorer.selected_person_id.clone().unwrap_or_default();

        // ── Note type badge color ──────────────────────────────────────────────
        fn type_color(note_type: &str) -> u32 {
            match note_type {
                "research" => 0x3B82F6,
                "biography" => 0x10B981,
                "life_sketch" => 0x8B5CF6,
                "obituary" => 0xF59E0B,
                "source_note" => 0xEC4899,
                _ => 0x6B7280, // general
            }
        }

        fn type_label(note_type: &str, t: &'static crate::gui::i18n::Translations) -> &'static str {
            match note_type {
                "research" => t.note_type_research,
                "biography" => t.note_type_biography,
                "life_sketch" => t.note_type_life_sketch,
                "obituary" => t.note_type_obituary,
                "source_note" => t.note_type_source_note,
                _ => t.note_type_general,
            }
        }

        let note_count = self.explorer.person_notes.len();
        let pid_add = person_id.clone();

        let mut ncol = div()
            .p_3()
            .bg(c_panel)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

        // Section header: label + count badge + add button
        ncol = ncol.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_1()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(c_muted)
                        .child(t.notes_tab),
                )
                .when(note_count > 0, |d| {
                    d.child(
                        div()
                            .px_1()
                            .rounded(px(3.0))
                            .bg(c_border)
                            .text_size(px(9.0))
                            .text_color(c_dis)
                            .child(format!("{note_count}")),
                    )
                })
                .child(
                    div()
                        .id("note_add_btn_header")
                        .px_2()
                        .py_0p5()
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(c_accent.opacity(0.4))
                        .text_size(px(10.0))
                        .text_color(c_accent)
                        .cursor_pointer()
                        .hover(|h| h.bg(c_accent.opacity(0.08)))
                        .child(t.note_add)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.handle_message(NotesMsg::AddPersonNote(pid_add.clone()), cx);
                            }),
                        ),
                ),
        );

        if self.explorer.person_notes.is_empty() {
            ncol = ncol.child(div().py_2().text_xs().text_color(c_dis).child(t.note_empty));
        } else {
            for note in self.explorer.person_notes.iter() {
                let title = note
                    .subject
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| t.untitled.to_string());
                let body = note.text_value.clone().unwrap_or_default();
                let preview: String = body.chars().take(160).collect();
                let ellipsis = if body.chars().count() > 160 {
                    "…"
                } else {
                    ""
                };
                let note_type = note.note_type.clone();
                let nk_edit = note.note_key.clone();
                let nk_del = note.note_key.clone();
                let pid_edit = person_id.clone();
                let pid_del = person_id.clone();
                let tc = gpui::Hsla::from(gpui::rgb(type_color(&note_type)));
                let tl = type_label(&note_type, t);

                let confirm_del = self
                    .explorer
                    .note_delete_confirm
                    .as_ref()
                    .map(|(_, k)| k == &nk_del)
                    .unwrap_or(false);

                let nk_confirm_yes = nk_del.clone();
                let pid_confirm_yes = pid_del.clone();
                let nk_confirm_no = nk_del.clone();

                let note_row = if confirm_del {
                    div()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(c_error.opacity(0.5))
                        .bg(c_error.opacity(0.06))
                        .p_2()
                        .mb_0p5()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_error)
                                .child(t.note_delete_confirm),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg(c_error)
                                        .text_xs()
                                        .text_color(c_primary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    NotesMsg::DeletePersonNote {
                                                        person_id: pid_confirm_yes.clone(),
                                                        note_key: nk_confirm_yes.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(t.yes_delete),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .border_1()
                                        .border_color(c_border)
                                        .text_xs()
                                        .text_color(c_muted)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.explorer.note_delete_confirm = None;
                                                let _ = nk_confirm_no.clone();
                                                cx.notify();
                                            }),
                                        )
                                        .child(t.cancel),
                                ),
                        )
                } else {
                    // Note card with colored left border
                    div()
                        .pl_2()
                        .pr_1()
                        .py_1()
                        .mb_0p5()
                        .rounded(px(3.0))
                        .border_l_2()
                        .border_color(tc)
                        .bg(c_panel)
                        .hover(|h| h.bg(c_border.opacity(0.3)))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .flex_1()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_secondary)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .px_1()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg(tc.opacity(0.12))
                                        .text_size(px(9.0))
                                        .text_color(tc)
                                        .child(tl),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "note-edit-{}",
                                            &nk_edit
                                        )))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(3.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .cursor_pointer()
                                        .hover(|h| {
                                            h.text_color(c_accent).bg(c_accent.opacity(0.08))
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    NotesMsg::EditPersonNote {
                                                        person_id: pid_edit.clone(),
                                                        note_key: nk_edit.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("✎"),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "note-del-{}",
                                            &nk_del
                                        )))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(3.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .cursor_pointer()
                                        .hover(|h| h.text_color(c_error).bg(c_error.opacity(0.08)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    NotesMsg::ConfirmDeletePersonNote {
                                                        person_id: pid_del.clone(),
                                                        note_key: nk_del.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("✕"),
                                ),
                        )
                        .when(!preview.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(c_muted)
                                    .child(format!("{preview}{ellipsis}")),
                            )
                        })
                };

                ncol = ncol.child(note_row);
            }
        }

        ncol.into_any_element()
    }

    /// Inline note editor modal — rendered above the explorer panel when open.
    pub(crate) fn render_note_editor(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.explorer.note_editor.open {
            return div().into_any_element();
        }
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_accent = theme.tokens.colors.accent.default;
        let c_error = theme.tokens.colors.status.error;

        let person_id = self.explorer.selected_person_id.clone().unwrap_or_default();
        let note_key = self
            .explorer
            .note_editor
            .editing_key
            .clone()
            .unwrap_or_else(|| {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                format!("local-{}-{}", &person_id, ts)
            });
        let note_type = self.explorer.note_editor.note_type.clone();
        let subject_input = self.explorer.note_editor.subject_input.clone();
        let body_input = self.explorer.note_editor.body_input.clone();
        let pid_save = person_id.clone();
        let nk_save = note_key.clone();
        let nt_save = note_type.clone();

        let type_options: &[(&str, &str)] = &[
            ("general", t.note_type_general),
            ("research", t.note_type_research),
            ("biography", t.note_type_biography),
            ("life_sketch", t.note_type_life_sketch),
            ("obituary", t.note_type_obituary),
            ("source_note", t.note_type_source_note),
        ];

        let mut type_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(div().text_xs().text_color(c_muted).child(t.note_type_label));

        for (val, label) in type_options {
            let val_s = val.to_string();
            let is_sel = note_type == val_s;
            let val_click = val_s.clone();
            type_row = type_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_sel { c_accent } else { c_border })
                    .text_color(if is_sel { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(NotesMsg::SetNoteType(val_click.clone()), cx);
                        }),
                    )
                    .child(*label),
            );
        }

        div()
            .absolute()
            .inset_0()
            .bg(gpui::Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.5,
            })
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(480.0))
                    .bg(c_panel)
                    .border_1()
                    .border_color(c_border)
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c_muted)
                            .child(if self.explorer.note_editor.editing_key.is_some() {
                                t.note_edit
                            } else {
                                t.note_add
                            }),
                    )
                    // Subject
                    .child(subject_input.clone())
                    // Type selector
                    .child(type_row)
                    // Body
                    .child(div().h(px(140.0)).child(body_input.clone()))
                    // Error
                    .when_some(self.explorer.note_editor.error.clone(), |d, err| {
                        d.child(div().text_xs().text_color(c_error).child(err))
                    })
                    // Buttons
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .justify_end()
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(c_border)
                                    .text_xs()
                                    .text_color(c_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.handle_message(NotesMsg::CancelPersonNote, cx);
                                        }),
                                    )
                                    .child(t.note_cancel),
                            )
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .bg(c_accent)
                                    .text_xs()
                                    .text_color(gpui::Hsla {
                                        h: 0.0,
                                        s: 0.0,
                                        l: 1.0,
                                        a: 1.0,
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            let subject = this
                                                .explorer
                                                .note_editor
                                                .subject_input
                                                .read(cx)
                                                .content()
                                                .to_string();
                                            let body = this
                                                .explorer
                                                .note_editor
                                                .body_input
                                                .read(cx)
                                                .content()
                                                .to_string();
                                            this.handle_message(
                                                NotesMsg::SavePersonNote {
                                                    person_id: pid_save.clone(),
                                                    note_key: nk_save.clone(),
                                                    subject,
                                                    body,
                                                    note_type: nt_save.clone(),
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(t.note_save),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_sources_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_error = theme.tokens.colors.status.error;

        let person_id = self.explorer.selected_person_id.clone().unwrap_or_default();

        fn confidence_color(conf: &str) -> u32 {
            match conf {
                "high" | "primary" => 0x10B981,
                "low" => 0xEF4444,
                _ => 0xF59E0B,
            }
        }

        fn type_icon(source_type: &str) -> &'static str {
            match source_type {
                "book" => "📖",
                "website" => "🌐",
                "certificate" => "📜",
                "census" => "📋",
                "newspaper" => "📰",
                "oral" => "🗣",
                "photograph" => "🖼",
                "archive" => "🗄",
                _ => "📄",
            }
        }

        let source_count = self.explorer.person_sources.len();
        let pid_add = person_id.clone();

        let mut scol = div()
            .p_3()
            .bg(c_panel)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

        // Section header: label + count + add button
        scol = scol.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_1()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(c_muted)
                        .child(t.sources_tab),
                )
                .when(source_count > 0, |d| {
                    d.child(
                        div()
                            .px_1()
                            .rounded(px(3.0))
                            .bg(c_border)
                            .text_size(px(9.0))
                            .text_color(c_dis)
                            .child(format!("{source_count}")),
                    )
                })
                .child(
                    div()
                        .id("source_add_btn_header")
                        .px_2()
                        .py_0p5()
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(c_accent.opacity(0.4))
                        .text_size(px(10.0))
                        .text_color(c_accent)
                        .cursor_pointer()
                        .hover(|h| h.bg(c_accent.opacity(0.08)))
                        .child(t.source_add)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    SourcesMsg::AddPersonSource(pid_add.clone()),
                                    cx,
                                );
                            }),
                        ),
                ),
        );

        if self.explorer.person_sources.is_empty() {
            scol = scol.child(
                div()
                    .py_2()
                    .text_xs()
                    .text_color(c_dis)
                    .child(t.source_empty),
            );
        } else {
            for source in self.explorer.person_sources.iter() {
                let title = source.title.clone();
                let sk_edit = source.source_key.clone();
                let sk_del = source.source_key.clone();
                let pid_edit = person_id.clone();
                let pid_del = person_id.clone();
                let conf = source.confidence.clone();
                let cc = gpui::Hsla::from(gpui::rgb(confidence_color(&conf)));
                let icon = type_icon(&source.source_type);
                let meta = {
                    let mut parts = Vec::new();
                    if let Some(a) = &source.author {
                        parts.push(a.clone());
                    }
                    if let Some(y) = source.year_published {
                        parts.push(y.to_string());
                    }
                    parts.join(" · ")
                };
                let linked = source.linked_fact_count;

                let confirm_del = self
                    .explorer
                    .source_delete_confirm
                    .as_ref()
                    .map(|(_, k)| k == &sk_del)
                    .unwrap_or(false);

                let nk_yes = sk_del.clone();
                let pid_yes = pid_del.clone();
                let nk_confirm_no = sk_del.clone();

                let source_row = if confirm_del {
                    div()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(c_error.opacity(0.5))
                        .bg(c_error.opacity(0.06))
                        .p_2()
                        .mb_0p5()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_error)
                                .child(t.source_delete_confirm),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg(c_error)
                                        .text_xs()
                                        .text_color(gpui::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 1.0,
                                            a: 1.0,
                                        })
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::DeletePersonSource {
                                                        person_id: pid_yes.clone(),
                                                        source_key: nk_yes.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(t.yes_delete),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .border_1()
                                        .border_color(c_border)
                                        .text_xs()
                                        .text_color(c_muted)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.explorer.source_delete_confirm = None;
                                                let _ = nk_confirm_no.clone();
                                                cx.notify();
                                            }),
                                        )
                                        .child(t.cancel),
                                ),
                        )
                } else {
                    // Source card
                    div()
                        .pl_2()
                        .pr_1()
                        .py_1()
                        .mb_0p5()
                        .rounded(px(3.0))
                        .border_l_2()
                        .border_color(cc)
                        .hover(|h| h.bg(c_border.opacity(0.3)))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(div().text_xs().text_color(c_dis).child(icon))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_secondary)
                                        .child(title),
                                )
                                .when(linked > 0, |d| {
                                    d.child(
                                        div()
                                            .px_1()
                                            .py_0p5()
                                            .rounded(px(3.0))
                                            .bg(c_accent.opacity(0.1))
                                            .text_size(px(9.0))
                                            .text_color(c_accent)
                                            .child(format!("{linked} facts")),
                                    )
                                })
                                .child(
                                    // Confidence pill
                                    div()
                                        .px_1()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg(cc.opacity(0.12))
                                        .text_size(px(9.0))
                                        .text_color(cc)
                                        .child(match conf.as_str() {
                                            "high" => t.source_confidence_high,
                                            "primary" => t.source_confidence_primary,
                                            "low" => t.source_confidence_low,
                                            _ => t.source_confidence_medium,
                                        }),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "src-edit-{}",
                                            &sk_edit
                                        )))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(3.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .cursor_pointer()
                                        .hover(|h| {
                                            h.text_color(c_accent).bg(c_accent.opacity(0.08))
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::EditPersonSource {
                                                        person_id: pid_edit.clone(),
                                                        source_key: sk_edit.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("✎"),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "src-del-{}",
                                            &sk_del
                                        )))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(3.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .cursor_pointer()
                                        .hover(|h| h.text_color(c_error).bg(c_error.opacity(0.08)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::ConfirmDeletePersonSource {
                                                        person_id: pid_del.clone(),
                                                        source_key: sk_del.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("✕"),
                                ),
                        )
                        .when(!meta.is_empty(), |d| {
                            d.child(div().text_size(px(10.0)).text_color(c_dis).child(meta))
                        })
                };
                scol = scol.child(source_row);
            }
        }

        scol.into_any_element()
    }

    /// Source editor modal.
    pub(crate) fn render_source_editor(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.explorer.source_editor.open {
            return div().into_any_element();
        }
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_accent = theme.tokens.colors.accent.default;
        let c_error = theme.tokens.colors.status.error;

        let person_id = self.explorer.selected_person_id.clone().unwrap_or_default();
        let source_key = self
            .explorer
            .source_editor
            .editing_key
            .clone()
            .unwrap_or_else(|| {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                format!("local-src-{}-{}", &person_id, ts)
            });

        let source_type = self.explorer.source_editor.source_type.clone();
        let confidence = self.explorer.source_editor.confidence.clone();
        let is_editing = self.explorer.source_editor.editing_key.is_some();
        let sk_save = source_key.clone();
        let pid_save = person_id.clone();
        let _st_save = source_type.clone();
        let _co_save = confidence.clone();

        // Type options
        let type_opts: &[(&str, &str)] = &[
            ("unknown", t.source_type_unknown),
            ("book", t.source_type_book),
            ("website", t.source_type_website),
            ("certificate", t.source_type_certificate),
            ("census", t.source_type_census),
            ("newspaper", t.source_type_newspaper),
            ("oral", t.source_type_oral),
            ("photograph", t.source_type_photograph),
            ("archive", t.source_type_archive),
            ("other", t.source_type_other),
        ];

        let conf_opts: &[(&str, &str)] = &[
            ("low", t.source_confidence_low),
            ("medium", t.source_confidence_medium),
            ("high", t.source_confidence_high),
            ("primary", t.source_confidence_primary),
        ];

        let mut type_row = div().flex().flex_row().flex_wrap().gap_1();
        for (val, label) in type_opts {
            let v = val.to_string();
            let sel = source_type == v;
            let vc = v.clone();
            type_row = type_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if sel { c_accent } else { c_border })
                    .text_color(if sel { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(SourcesMsg::SetSourceType(vc.clone()), cx);
                        }),
                    )
                    .child(*label),
            );
        }

        let mut conf_row = div().flex().flex_row().gap_1();
        for (val, label) in conf_opts {
            let v = val.to_string();
            let sel = confidence == v;
            let vc = v.clone();
            conf_row = conf_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if sel { c_accent } else { c_border })
                    .text_color(if sel { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(SourcesMsg::SetSourceConfidence(vc.clone()), cx);
                        }),
                    )
                    .child(*label),
            );
        }

        // Fact links section
        let fact_types = [
            "birth",
            "death",
            "marriage",
            "residence",
            "occupation",
            "immigration",
            "naturalization",
            "other",
        ];
        let linked_types: std::collections::HashSet<String> = self
            .explorer
            .source_editor
            .fact_links
            .iter()
            .filter_map(|fl| fl.fact_type.clone())
            .collect();
        let mut fact_link_row = div().flex().flex_row().flex_wrap().gap_1();
        for ft in &fact_types {
            let ft_s = ft.to_string();
            let is_linked = linked_types.contains(ft_s.as_str());
            let ft_c = ft_s.clone();
            fact_link_row = fact_link_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_size(px(10.0))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_linked { c_accent } else { c_border })
                    .text_color(if is_linked { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                SourcesMsg::ToggleFactLink {
                                    fact_type: ft_c.clone(),
                                },
                                cx,
                            );
                        }),
                    )
                    .child(ft_s.clone()),
            );
        }

        // Library search
        let lib_query_input = self.explorer.source_editor.library_query_input.clone();
        let lib_query = lib_query_input.read(cx).content().to_string();
        let lib_query_run = lib_query.clone();

        div()
            .absolute()
            .inset_0()
            .bg(gpui::Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.5,
            })
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("source-editor-modal")
                    .w(px(540.0))
                    .max_h(px(720.0))
                    .overflow_scroll()
                    .bg(c_panel)
                    .border_1()
                    .border_color(c_border)
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c_muted)
                            .child(if is_editing {
                                t.source_edit
                            } else {
                                t.source_add
                            }),
                    )
                    // Title
                    .child(self.explorer.source_editor.title_input.clone())
                    // Type
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.source_type_label),
                    )
                    .child(type_row)
                    // Author / Publisher / Year
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(self.explorer.source_editor.author_input.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(self.explorer.source_editor.publisher_input.clone()),
                            )
                            .child(
                                div()
                                    .w(px(80.0))
                                    .child(self.explorer.source_editor.year_input.clone()),
                            ),
                    )
                    // URL / Page
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(self.explorer.source_editor.url_input.clone()),
                            )
                            .child(
                                div()
                                    .w(px(130.0))
                                    .child(self.explorer.source_editor.page_input.clone()),
                            ),
                    )
                    // Repository / Date accessed
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(self.explorer.source_editor.repository_input.clone()),
                            )
                            .child(
                                div()
                                    .w(px(140.0))
                                    .child(self.explorer.source_editor.date_accessed_input.clone()),
                            ),
                    )
                    // Confidence
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.source_confidence_label),
                    )
                    .child(conf_row)
                    // Linked facts
                    .when(is_editing, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(t.source_linked_facts),
                        )
                        .child(fact_link_row)
                    })
                    // Notes
                    .child(
                        div()
                            .h(px(60.0))
                            .child(self.explorer.source_editor.notes_input.clone()),
                    )
                    // Library search
                    .child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(c_border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(c_muted).child(t.source_library))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .child(div().flex_1().child(lib_query_input.clone()))
                                    .child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .border_1()
                                            .border_color(c_border)
                                            .text_xs()
                                            .text_color(c_accent)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.handle_message(
                                                        SourcesMsg::SearchSourceLibrary(
                                                            lib_query_run.clone(),
                                                        ),
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child("🔍"),
                                    ),
                            )
                            .children(self.explorer.source_editor.library_results.iter().map(
                                |lr| {
                                    let lk = lr.library_key.clone();
                                    let lt = lr.title.clone();
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .py_0p5()
                                        .child(
                                            div().flex_1().text_xs().text_color(c_muted).child(lt),
                                        )
                                        .child(
                                            div()
                                                .px_1()
                                                .text_size(px(10.0))
                                                .text_color(c_accent)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.handle_message(
                                                            SourcesMsg::ImportFromLibrary(
                                                                lk.clone(),
                                                            ),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(t.source_import_from_library),
                                        )
                                },
                            )),
                    )
                    // Error
                    .when_some(self.explorer.source_editor.error.clone(), |d, err| {
                        d.child(div().text_xs().text_color(c_error).child(err))
                    })
                    // Buttons
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .justify_end()
                            .pt_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .text_xs()
                                    .text_color(c_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.handle_message(
                                                SourcesMsg::SaveSourceToLibrary,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(t.source_save_to_library),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .text_xs()
                                    .text_color(c_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.handle_message(SourcesMsg::CancelPersonSource, cx);
                                        }),
                                    )
                                    .child(t.source_cancel),
                            )
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .bg(c_accent)
                                    .text_xs()
                                    .text_color(gpui::Hsla {
                                        h: 0.0,
                                        s: 0.0,
                                        l: 1.0,
                                        a: 1.0,
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            let form = this.collect_source_form(cx);
                                            this.handle_message(
                                                SourcesMsg::SavePersonSource {
                                                    person_id: pid_save.clone(),
                                                    source_key: sk_save.clone(),
                                                    form,
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(t.source_save),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_memories_section(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if !self.explorer.person_memories.is_empty() {
            let mut mcol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            mcol = mcol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.memories_tab),
            );
            for memory in self.explorer.person_memories.iter().take(10) {
                // Build a meaningful title: prefer explicit title, then description,
                // then text_value. Never fall back to the raw numeric memory_key.
                let title = memory
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.chars().take(80).collect::<String>())
                    .or_else(|| {
                        memory
                            .description
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && !s.starts_with("http"))
                            .map(|s| s.chars().take(80).collect::<String>())
                    })
                    .or_else(|| {
                        memory
                            .text_value
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && !s.starts_with("http"))
                            .map(|s| s.chars().take(80).collect::<String>())
                    })
                    .unwrap_or_else(|| {
                        memory
                            .memory_type
                            .as_deref()
                            .map(|t| format!("({t})"))
                            .unwrap_or_else(|| "(Untitled)".to_string())
                    });
                // Secondary line: only show description/text if not already used as title
                let used_desc_as_title = memory
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_none();
                let desc = if used_desc_as_title {
                    None
                } else {
                    memory
                        .description
                        .clone()
                        .filter(|s| !s.trim().is_empty() && !s.starts_with("http"))
                        .or_else(|| memory.text_value.clone().filter(|s| !s.starts_with("http")))
                };
                mcol = mcol.child(
                    div()
                        .py_0p5()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(title),
                        )
                        .when_some(desc, |d, desc| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(desc),
                            )
                        }),
                );
            }
            mcol.into_any_element()
        } else {
            div().into_any_element()
        }
    }

    pub(crate) fn render_descendants_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let c_bg = theme.tokens.colors.bg.panel;
        let c_border = theme.tokens.colors.border.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_accent = theme.tokens.colors.accent.default;
        let c_success = theme.tokens.colors.status.success;
        let c_warn = theme.tokens.colors.status.warning;

        // Only show if the current person has children
        let has_children = self
            .explorer
            .person_detail
            .as_ref()
            .map(|d| d.stats.children > 0)
            .unwrap_or(false);

        if !has_children {
            return div().into_any_element();
        }

        let loading = self.explorer.descendants_loading;
        let expanded = self.explorer.descendants_expanded;
        let desc_tree = self.explorer.person_descendants.clone();

        let toggle_icon = if expanded { "−" } else { "+" };
        let header_label = if loading {
            "Descendientes (cargando…)".to_string()
        } else if let Some(ref tree) = desc_tree {
            let total = tree.nodes.len().saturating_sub(1); // exclude root
            let gens = tree.nodes.iter().map(|n| n.generation).max().unwrap_or(0);
            format!("Descendientes — {total} personas · {gens} generaciones")
        } else {
            "Descendientes".to_string()
        };

        let mut col = div()
            .p_3()
            .bg(c_bg)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

        // Toggle header
        col = col.child(
            div()
                .id(gpui::SharedString::from("desc_section_toggle"))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|h| h.bg(c_dim.opacity(0.05)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.handle_message(TreeMsg::ToggleDescendantsSection, cx);
                    }),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .text_size(px(10.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c_muted)
                        .child(toggle_icon),
                )
                .child(div().text_sm().text_color(c_muted).child(header_label)),
        );

        if !expanded {
            return col.into_any_element();
        }

        let Some(tree) = desc_tree else {
            return col.into_any_element();
        };

        // Group nodes by generation (skip gen 0 = root)
        let max_generation = tree.nodes.iter().map(|n| n.generation).max().unwrap_or(0);

        for depth in 1..=max_generation {
            let depth_nodes: Vec<&familybook::db::tree::DescendantNode> = tree
                .nodes
                .iter()
                .filter(|n| n.generation == depth)
                .collect();

            if depth_nodes.is_empty() {
                continue;
            }

            let depth_label = match depth {
                1 => "Hijos".to_string(),
                2 => "Nietos".to_string(),
                3 => "Bisnietos".to_string(),
                4 => "Tataranietos".to_string(),
                5 => "Choznos".to_string(),
                n => format!("Generación {n}"),
            };

            col = col.child(
                div()
                    .mt_1()
                    .mb_0p5()
                    .text_size(px(9.0))
                    .text_color(c_dim)
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(format!("── {} ({})", depth_label, depth_nodes.len())),
            );

            for (i, node) in depth_nodes.iter().enumerate() {
                let person = &node.person;
                let display_name = person
                    .name
                    .clone()
                    .unwrap_or_else(|| person.person_id.clone());
                let lifespan = person.lifespan.clone().unwrap_or_default();
                let (gender_char, gender_color) = match person.gender.as_deref() {
                    Some("M") => ("♂", c_accent),
                    Some("F") => ("♀", c_warn),
                    _ => ("·", c_dim),
                };
                let has_children_marker = person.has_children;
                let pid = person.person_id.clone();
                let indent = px((depth as f32 - 1.0) * 12.0 + 4.0);

                col = col.child(
                    div()
                        .id(gpui::SharedString::from(format!("desc_node_{depth}_{i}")))
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_0p5()
                        .pl(indent)
                        .rounded(px(3.0))
                        .cursor_pointer()
                        .hover(|h| h.bg(c_dim.opacity(0.06)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.handle_message(ExplorerMsg::NavigateToPerson(pid.clone()), cx);
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(gender_color)
                                .child(gender_char),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(c_primary)
                                .child(display_name),
                        )
                        .when(!lifespan.is_empty(), |d| {
                            d.child(div().text_size(px(9.0)).text_color(c_dim).child(lifespan))
                        })
                        .when(has_children_marker, |d| {
                            d.child(div().text_size(px(9.0)).text_color(c_secondary).child("▸"))
                        }),
                );
            }
        }

        col.into_any_element()
    }
}
