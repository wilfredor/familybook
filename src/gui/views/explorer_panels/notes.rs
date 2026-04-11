use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::NotesMsg,
};
use crate::gui::ui::buttons::{button, ButtonVariant, ControlSize};

impl GpuiRoot {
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

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let bevel = &theme.tokens.colors.bevel;
        let mut ncol = {
            use crate::gui::theme::apply_raised_bevel_w95;
            let base = div()
                .p_3()
                .bg(if is_win95 { bevel.face } else { c_panel })
                .border_color(c_border)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            if is_win95 { apply_raised_bevel_w95(base, bevel) } else { base }
        };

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
                            .rounded(theme.corner(3.0))
                            .bg(c_border)
                            .text_size(px(9.0))
                            .text_color(c_dis)
                            .child(format!("{note_count}")),
                    )
                })
                .child(
                    button(theme, t.note_add, ButtonVariant::Subtle, ControlSize::Xs, false)
                        .id("note_add_btn_header")
                        .cursor_pointer()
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

                let note_row =
                    // Note card with colored left border
                    div()
                        .pl_2()
                        .pr_1()
                        .py_1()
                        .mb_0p5()
                        .rounded(theme.corner(3.0))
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
                                        .rounded(theme.corner(3.0))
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
                                        .rounded(theme.corner(3.0))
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
                                        .rounded(theme.corner(3.0))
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
                        });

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
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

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
            let pill = if is_win95 {
                button(
                    theme,
                    *label,
                    if is_sel { ButtonVariant::Subtle } else { ButtonVariant::Ghost },
                    ControlSize::Xs,
                    false,
                )
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.handle_message(NotesMsg::SetNoteType(val_click.clone()), cx);
                    }),
                )
            } else {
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
                    .child(*label)
            };
            type_row = type_row.child(pill);
        }

        let title_text = if self.explorer.note_editor.editing_key.is_some() {
            t.note_edit
        } else {
            t.note_add
        };
        let save_btn = button(theme, t.note_save, ButtonVariant::Default, ControlSize::Sm, false)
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
            );
        let cancel_btn = button(theme, t.note_cancel, ButtonVariant::Secondary, ControlSize::Sm, false)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.handle_message(NotesMsg::CancelPersonNote, cx);
                }),
            );
        let btn_row = div()
            .flex()
            .flex_row()
            .gap_2()
            .justify_end()
            .child(cancel_btn)
            .child(save_btn);
        let body_area = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(subject_input.clone())
            .child(type_row)
            .child(div().h(px(140.0)).child(body_input.clone()))
            .when_some(self.explorer.note_editor.error.clone(), |d, err| {
                d.child(div().text_xs().text_color(c_error).child(err))
            });

        let inner_dialog: gpui::Div = if is_win95 {
            use crate::gui::theme::apply_raised_bevel_w95;
            use crate::gui::views::explorer_dialogs::w95_titlebar_close_btn;
            let bevel = &theme.tokens.colors.bevel;
            apply_raised_bevel_w95(
                div()
                    .w(px(480.0))
                    .flex()
                    .flex_col()
                    .bg(bevel.face),
                bevel,
            )
            .child(
                div()
                    .w_full()
                    .h(px(18.0))
                    .bg(theme.tokens.colors.accent.default)
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(3.0))
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.0))
                            .text_color(theme.tokens.colors.bevel.white)
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(title_text),
                    )
                    .child(
                        w95_titlebar_close_btn(theme)
                            .id("note_editor_close_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(NotesMsg::CancelPersonNote, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(body_area),
            )
            .child(
                div()
                    .px(px(8.0))
                    .pb(px(8.0))
                    .flex()
                    .flex_row()
                    .gap_1()
                    .justify_end()
                    .child(btn_row),
            )
        } else {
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
                        .child(title_text),
                )
                .child(body_area)
                .child(btn_row)
        };

        div()
            .absolute()
            .inset_0()
            .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: if is_win95 { 0.15 } else { 0.5 } })
            .flex()
            .items_center()
            .justify_center()
            .child(inner_dialog)
            .into_any_element()
    }

    pub(crate) fn render_note_delete_confirm_overlay(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        use crate::gui::views::explorer_dialogs::w95_titlebar_close_btn;
        let Some((ref pid, ref nk)) = self.explorer.note_delete_confirm else {
            return div().into_any_element();
        };
        let pid_yes = pid.clone();
        let nk_yes = nk.clone();
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        let panel = if is_win95 {
            use crate::gui::theme::{w95_raised_bevel_wrap, apply_raised_bevel_w95};
            let bevel = &theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(18.0))
                            .bg(theme.tokens.colors.accent.default)
                            .flex()
                            .flex_row()
                            .items_center()
                            .px(px(3.0))
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.tokens.colors.bevel.white)
                                    .child(t.note_delete_confirm),
                            )
                            .child(
                                w95_titlebar_close_btn(theme)
                                    .id("note_del_confirm_x")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.note_delete_confirm = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .justify_end()
                                    .child(
                                        crate::gui::views::explorer_dialogs::w95_dialog_button_danger(theme, t.yes_delete)
                                            .id("note_del_confirm_yes")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    NotesMsg::DeletePersonNote {
                                                        person_id: pid_yes.clone(),
                                                        note_key: nk_yes.clone(),
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        crate::gui::views::explorer_dialogs::w95_dialog_button(theme, t.cancel)
                                            .id("note_del_confirm_no")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.explorer.note_delete_confirm = None;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    ),
                bevel,
            )
            .w(px(260.0))
            .id("note_del_confirm_panel")
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        } else {
            div()
                .id("note_del_confirm_panel")
                .w(px(280.0))
                .p_3()
                .bg(theme.tokens.colors.status.error.opacity(0.15))
                .border_1()
                .border_color(theme.tokens.colors.status.error.opacity(0.4))
                .rounded(theme.corner(6.0))
                .flex()
                .flex_col()
                .gap_2()
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.status.error)
                        .child(t.note_delete_confirm),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            div()
                                .id("note_del_confirm_yes")
                                .px_3().py_1()
                                .bg(theme.tokens.colors.status.error)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .rounded(theme.corner(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        NotesMsg::DeletePersonNote {
                                            person_id: pid_yes.clone(),
                                            note_key: nk_yes.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child(t.yes_delete),
                        )
                        .child(
                            div()
                                .id("note_del_confirm_no")
                                .px_3().py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .rounded(theme.corner(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explorer.note_delete_confirm = None;
                                    cx.notify();
                                }))
                                .child(t.cancel),
                        ),
                )
        };

        let backdrop_alpha = if is_win95 { 0.15 } else { 0.5 };
        div()
            .id("note_del_overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("note_del_backdrop")
                    .absolute()
                    .inset_0()
                    .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: backdrop_alpha })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.explorer.note_delete_confirm = None;
                        cx.notify();
                    })),
            )
            .child(div().relative().child(panel))
            .into_any_element()
    }
}
