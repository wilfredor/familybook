use gpui::{
    ClipboardItem, Context, CursorStyle, IntoElement, MouseButton, SharedString, div, img,
    prelude::*, px, rgb,
};

use crate::gui::ui::primitives::{
    ButtonVariant, ControlSize, PanelVariant, app_panel, button, list_row,
};
use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};

impl GpuiRoot {
    pub(crate) fn render_person_edit_section(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let edit_mode = self.person_edit_mode;
        let edit_name_input = self.person_edit_input_name.clone();
        let edit_gender = self.person_edit_gender.clone();
        let edit_birth_date_input = self.person_edit_input_birth_date.clone();
        let edit_birth_place_input = self.person_edit_input_birth_place.clone();
        let edit_death_date_input = self.person_edit_input_death_date.clone();
        let edit_death_place_input = self.person_edit_input_death_place.clone();
        let edit_birth_date_validity = crate::gui::views::person_form::validate_date(self.person_edit_input_birth_date.read(cx).content());
        let edit_death_date_validity = crate::gui::views::person_form::validate_date(self.person_edit_input_death_date.read(cx).content());
        let edit_blocking = self.person_edit_validation.blocking.clone();
        let edit_warnings = self.person_edit_validation.warnings.clone();
    if edit_mode {        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.edit_person),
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
                            .child(t.name_label),
                    )
                    .child(edit_name_input),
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
                            .child(t.gender_label),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                div()
                                    .id("edit-gender-m")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .border_color(if edit_gender == "M" {
                                        theme.tokens.colors.accent.default
                                    } else {
                                        theme.tokens.colors.border.default
                                    })
                                    .bg(if edit_gender == "M" {
                                        theme.tokens.colors.bg.selected
                                    } else {
                                        theme.tokens.colors.bg.panel
                                    })
                                    .text_color(if edit_gender == "M" {
                                        theme.tokens.colors.accent.default
                                    } else {
                                        theme.tokens.colors.text.muted
                                    })
                                    .child(t.male)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.person_edit_gender = "M".to_string();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("edit-gender-f")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .border_color(if edit_gender == "F" {
                                        theme.tokens.colors.tech.code_inline
                                    } else {
                                        theme.tokens.colors.border.default
                                    })
                                    .bg(if edit_gender == "F" {
                                        theme.tokens.colors.bg.selected
                                    } else {
                                        theme.tokens.colors.bg.panel
                                    })
                                    .text_color(if edit_gender == "F" {
                                        theme.tokens.colors.tech.code_inline
                                    } else {
                                        theme.tokens.colors.text.muted
                                    })
                                    .child(t.female)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.person_edit_gender = "F".to_string();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("edit-gender-u")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .border_color(
                                        if edit_gender == "U" || edit_gender.is_empty() {
                                            theme.tokens.colors.status.success
                                        } else {
                                            theme.tokens.colors.border.default
                                        },
                                    )
                                    .bg(if edit_gender == "U" || edit_gender.is_empty() {
                                        theme.tokens.colors.status.success.opacity(0.1)
                                    } else {
                                        theme.tokens.colors.bg.panel
                                    })
                                    .text_color(
                                        if edit_gender == "U" || edit_gender.is_empty() {
                                            theme.tokens.colors.status.success
                                        } else {
                                            theme.tokens.colors.text.muted
                                        },
                                    )
                                    .child(t.desc_label)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.person_edit_gender = "U".to_string();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(t.birth_date),
                            )
                            .child(edit_birth_date_input)
                            .child(date_hint_inline(edit_birth_date_validity)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(t.birth_place),
                            )
                            .child(edit_birth_place_input),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(t.death_date),
                            )
                            .child(edit_death_date_input)
                            .child(date_hint_inline(edit_death_date_validity)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(t.death_place),
                            )
                            .child(edit_death_place_input),
                    ),
            )
            // Inline validation messages
            .when(!edit_blocking.is_empty(), |d| {
                edit_blocking.iter().fold(d, |d, msg| {
                    d.child(
                        div()
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.status.error.opacity(0.15))
                            .border_1()
                            .border_color(theme.tokens.colors.status.error.opacity(0.4))
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.error)
                            .child(format!("✗ {msg}")),
                    )
                })
            })
            .when(!edit_warnings.is_empty(), |d| {
                edit_warnings.iter().fold(d, |d, msg| {
                    d.child(
                        div()
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.status.warning.opacity(0.1))
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.warning)
                            .child(format!("⚠ {msg}")),
                    )
                })
            })
            .into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_person_header(&self, detail: &familybook::db::person_detail::PersonDetail, cx: &mut gpui::Context<Self>) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = fs_person_id.starts_with("GED-");
        let fs_connected = self.fs_connected;
        let is_stub = !is_local_person && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let edit_mode = self.person_edit_mode;
        let name = detail.person.name.clone().unwrap_or_else(|| fs_person_id.clone());
        let gender_raw = detail.person.gender.clone().unwrap_or_default();
        let gender = match gender_raw.to_uppercase().as_str() { "M" => "♂ Male".to_string(), "F" => "♀ Female".to_string(), other if !other.is_empty() => other.to_string(), _ => String::new() };
        let lifespan = detail.person.lifespan.clone().unwrap_or_default();
        let fs_url = format!("https://familysearch.org/tree/person/{}/details", fs_person_id);
        let spinner_frames = ["⟳", "↻", "⟲", "↺"];
        let spinner_frame = spinner_frames[(self.sync_progress_completed as usize) % spinner_frames.len()];
        let syncing_ids = &self.syncing_person_ids;
    let has_nav_history = !self.person_nav_history.is_empty();

    // Portrait: try to render local image if path exists
    let portrait_element: gpui::AnyElement = detail
        .person
        .portrait_local_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
        .map(|path| {
            let arc_path: std::sync::Arc<std::path::Path> =
                std::sync::Arc::from(std::path::Path::new(path));
            img(arc_path)
                .w(px(80.0))
                .h(px(80.0))
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element()
        })
        .unwrap_or_else(|| {
            div()
                .w(px(80.0))
                .h(px(80.0))
                .bg(theme.tokens.colors.border.default)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.no_photo)
                .into_any_element()
        });

    let header = div()
        .p_3()
        .bg(theme.tokens.colors.bg.panel)
        .border_color(theme.tokens.colors.border.default)
        .mb_2()
        .flex()
        .flex_col()
        .gap_2()
        // Back-navigation bar (shown only when there's history)
        .when(has_nav_history, |d| {
            d.child(
                div()
                    .id("nav_back_btn")
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .hover(|h| h.text_color(theme.tokens.colors.accent.default))
                    .child(t.back)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate_back(cx);
                    })),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .items_start()
                .child(portrait_element)
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child({
                            let name_copy = name.clone();
                            div()
                                .id("detail-name-hover-trigger")
                                .on_hover(cx.listener(|this, hovered, _, cx| {
                                    if *hovered
                                        && this.person_id_tooltip.as_deref()
                                            != Some("detail-id")
                                    {
                                        this.person_id_tooltip =
                                            Some("detail-id".to_string());
                                        this.person_id_tooltip_copied = None;
                                        cx.notify();
                                    }
                                }))
                                .text_lg()
                                .text_color(theme.tokens.colors.text.primary)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            name_copy.clone(),
                                        ));
                                    }),
                                )
                                .child(name)
                        })
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(lifespan),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .mt_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .when(!gender.is_empty(), |d| d.child(format!(" · {gender}")))
                                .when(is_local_person, |d| {
                                    d.child(
                                        div()
                                            .px_1()
                                            .rounded(px(3.0))
                                            .bg(theme.tokens.colors.status.success.opacity(0.1))
                                            .text_color(theme.tokens.colors.status.success)
                                            .child(t.local_label),
                                    )
                                })
                                .when(!is_local_person && !is_stub, |d| {
                                    d.child(
                                        div()
                                            .px_1()
                                            .rounded(px(3.0))
                                            .bg(theme.tokens.colors.bg.selected)
                                            .text_color(theme.tokens.colors.accent.default)
                                            .child("FamilySearch"),
                                    )
                                })
                                .when(is_stub, |d| {
                                    d.child(
                                        div()
                                            .px_1()
                                            .rounded(px(3.0))
                                            .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                            .text_color(theme.tokens.colors.status.warning)
                                            .child(t.not_synced),
                                    )
                                }),
                        )
                        .when(!is_local_person, |d| {
                            d.child(
                                div()
                                    .id("fs_open_btn")
                                    .mt_1()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.app)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child(t.open_in_fs)
                                    .on_click(cx.listener(move |_, _, _, _| {
                                        let _ = open::that_detached(&fs_url);
                                    })),
                            )
                        })
                        .child(
                            div()
                                .mt_1()
                                .flex()
                                .gap_1()
                                .child(
                                    div()
                                        .id("person_edit_btn")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .border_color(theme.tokens.colors.border.default)
                                        .bg(theme.tokens.colors.bg.panel)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        .child(t.edit)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.begin_person_edit(cx);
                                        })),
                                )
                                .when(edit_mode, |d| {
                                    d.child(
                                        div()
                                            .id("person_edit_save_btn")
                                            .px_2()
                                            .py_0p5()
                                            .bg(theme.tokens.colors.accent.default)
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.inverse)
                                            .cursor_pointer()
                                            .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                            .child(t.save)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.save_person_edits(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("person_edit_cancel_btn")
                                            .px_2()
                                            .py_0p5()
                                            .border_1()
                                            .border_color(theme.tokens.colors.border.default)
                                            .bg(theme.tokens.colors.bg.panel)
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.secondary)
                                            .cursor_pointer()
                                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            .child(t.cancel)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cancel_person_edit(cx);
                                            })),
                                    )
                                })
                                // Delete Person button (local people only)
                                .when(is_local_person, |d| {
                                    let pid_for_del = fs_person_id.clone();
                                    d.child(
                                        div()
                                            .id("person_delete_btn")
                                            .px_2()
                                            .py_0p5()
                                            .border_1()
                                            .border_color(
                                                theme.tokens.colors.status.error.opacity(0.4),
                                            )
                                            .bg(theme.tokens.colors.bg.panel)
                                            .text_xs()
                                            .text_color(theme.tokens.colors.status.error)
                                            .cursor_pointer()
                                            .hover(|h| {
                                                h.bg(theme
                                                    .tokens
                                                    .colors
                                                    .status
                                                    .error
                                                    .opacity(0.15))
                                            })
                                            .child(t.delete)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.person_delete_confirm =
                                                    Some(pid_for_del.clone());
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                        .when(is_stub && fs_connected, |d| {
                            let pid_for_sync = fs_person_id.clone();
                            d.child(
                                div()
                                    .id("fetch_from_fs_btn")
                                    .mt_1()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.warning)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child(t.download_from_fs)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.sync_single_person(pid_for_sync.clone(), cx);
                                    })),
                            )
                        })
                        .when(is_stub && !fs_connected, |d| {
                            d.child(
                                div()
                                    .mt_1()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.disabled)
                                    .child(t.connect_fs_to_download),
                            )
                        })
                        .child(
                            self.person_id_hover_chip(
                                detail.person.person_id.clone(),
                                "detail-id",
                                cx,
                            )
                            .absolute()
                            .left(px(0.0))
                            .top(px(18.0)),
                        ),
                ), // close inner portrait+info div
        ); // close outer header div
    header
    }

    pub(crate) fn render_person_confirm_dialog(&self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let has_delete_confirm = self.person_delete_confirm.is_some();
    if has_delete_confirm {        let _confirm_pid = self.person_delete_confirm.clone().unwrap_or_default();
        div()
            .mb_2()
            .p_3()
            .bg(theme.tokens.colors.status.error.opacity(0.15))
            .border_1()
            .border_color(theme.tokens.colors.status.error.opacity(0.4))
            .rounded(px(6.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.status.error)
                    .child("Delete this person permanently? This action cannot be undone."),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("confirm_delete_yes")
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.status.error)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.inverse)
                            .cursor_pointer()
                            .rounded(px(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.status.error.opacity(0.8)))
                            .child(t.yes_delete)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.do_delete_person(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("confirm_delete_no")
                            .px_3()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .cursor_pointer()
                            .rounded(px(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(t.cancel)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.person_delete_confirm = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_rel_delete_confirm_dialog(&self, detail: &familybook::db::person_detail::PersonDetail, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let rel_confirm = self.rel_delete_confirm.clone();
    if let Some((ref _pid, ref rtype, ref rid)) =        rel_confirm
    {
        let rtype_label = match rtype.as_str() {
            "spouse" => "spouse",
            "child" => "child",
            "parent" => "parent",
            "father" => "father",
            "mother" => "mother",
            other => other,
        };
        let rel_name = detail
            .related_people
            .get(rid)
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| rid.clone());
        div()
            .mb_2()
            .p_3()
            .bg(theme.tokens.colors.status.warning.opacity(0.1))
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(px(6.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.status.warning)
                    .child(format!("Delete {rtype_label} link with {rel_name}?")),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("confirm_unlink_yes")
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.status.warning)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.inverse)
                            .cursor_pointer()
                            .rounded(px(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.status.warning.opacity(0.8)))
                            .child(t.yes_unlink)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.do_delete_relationship(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("confirm_unlink_no")
                            .px_3()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .cursor_pointer()
                            .rounded(px(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(t.cancel)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.rel_delete_confirm = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_bio_section(&self, detail: &familybook::db::person_detail::PersonDetail) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if let Some(bio) = &detail.biography {        div()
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

    pub(crate) fn render_timeline_section(&self) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if !self.person_timeline.is_empty() {        let mut tcol = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();
        tcol = tcol.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.timeline_tab),
        );
        for entry in self.person_timeline.iter().take(20) {
            let badge_color = if entry.entry_type == "historical_event" {
                theme.tokens.colors.accent.default
            } else {
                theme.tokens.colors.status.success
            };
            tcol = tcol.child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .text_xs()
                    .py_0p5()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.disabled)
                            .w(px(40.0))
                            .child(entry.year_label.clone()),
                    )
                    .child(div().text_color(badge_color).w(px(60.0)).child(
                        if entry.entry_type == "historical_event" {
                            "Historical"
                        } else {
                            "Personal"
                        },
                    ))
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .flex_1()
                            .child(entry.title.clone()),
                    ),
            );
        }
        tcol.into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_notes_section(&self) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if !self.person_notes.is_empty() {        let mut ncol = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();
        ncol = ncol.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.notes_tab),
        );
        for note in self.person_notes.iter().take(10) {
            let title = note
                .subject
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| note.note_key.clone());
            let body = note.text_value.clone().unwrap_or_default();
            let preview: String = body.chars().take(200).collect();
            ncol = ncol.child(
                div()
                    .py_1()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(title),
                    )
                    .when(!preview.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(preview),
                        )
                    }),
            );
        }
        ncol.into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_sources_section(&self) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if !self.person_sources.is_empty() {        let mut scol = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();
        scol = scol.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.sources_tab),
        );
        for source in self.person_sources.iter().take(10) {
            let title = source
                .title
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| source.source_key.clone());
            scol = scol.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .py_0p5()
                    .child(title),
            );
        }
        scol.into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_memories_section(&self) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if !self.person_memories.is_empty() {        let mut mcol = div()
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
        for memory in self.person_memories.iter().take(10) {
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
}

fn date_hint_inline(
    validity: crate::gui::views::person_form::DateValidity,
) -> impl gpui::IntoElement {
    use crate::gui::views::person_form::DateValidity;
    let (color, text) = match validity {
        DateValidity::Empty => (rgb(0x3E4451u32), ""),
        DateValidity::Valid => (rgb(0x98C379u32), "✓"),
        DateValidity::Partial => (rgb(0xE5C07Bu32), "⚠ Incompleta"),
        DateValidity::Invalid => (rgb(0xE06C75u32), "✗ Invalid format - Example: 15 MAR 1935"),
    };
    div().text_xs().text_color(color).child(text)
}
