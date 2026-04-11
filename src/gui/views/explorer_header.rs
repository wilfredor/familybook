use gpui::{ClipboardItem, CursorStyle, MouseButton, MouseMoveEvent, div, img, prelude::*, px};

use crate::gui::messages::{BookMsg, ExplorerMsg, MediaMsg, SyncMsg};
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_person_header(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let fs_connected = self.fs.fs_connected;
        let is_stub = !is_local_person
            && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let edit_mode = self.explorer.person_edit.mode;
        let name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| fs_person_id.clone());
        let gender_raw = detail.person.gender.clone().unwrap_or_default();
        let gender = match gender_raw.to_uppercase().as_str() {
            "M" => "♂ Male".to_string(),
            "F" => "♀ Female".to_string(),
            other if !other.is_empty() => other.to_string(),
            _ => String::new(),
        };
        let lifespan = detail.person.lifespan.clone().unwrap_or_default();
        let fs_url = format!(
            "https://familysearch.org/tree/person/{}/details",
            fs_person_id
        );
        let _spinner_frame = crate::gui::SPINNER_FRAMES
            [(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
        let _syncing_ids = &self.sync.syncing_person_ids;
        let has_nav_history = !self.explorer.person_nav_history.is_empty();

        // Portrait: prefer blob portrait (locally uploaded), then FS portrait path.
        let portrait_path: Option<std::sync::Arc<std::path::Path>> = self
            .explorer
            .portrait_blob_path
            .as_deref()
            .filter(|p| p.exists())
            .map(|p| std::sync::Arc::from(p))
            .or_else(|| {
                detail
                    .person
                    .portrait_local_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
                    .map(|p| std::sync::Arc::from(std::path::Path::new(p)))
            });

        let portrait_pid = fs_person_id.clone();
        let portrait_element: gpui::AnyElement = {
            let inner: gpui::AnyElement = if let Some(arc_path) = portrait_path {
                if is_win95 {
                    use crate::gui::theme::appearance::apply_raised_bevel_w95;
                    apply_raised_bevel_w95(div(), &theme.tokens.colors.bevel)
                        .w(px(42.0)).h(px(42.0))
                        .overflow_hidden()
                        .child(
                            img(arc_path)
                                .w(px(40.0)).h(px(40.0))
                                .object_fit(gpui::ObjectFit::Cover),
                        )
                        .into_any_element()
                } else {
                    img(arc_path)
                        .w(px(80.0))
                        .h(px(80.0))
                        .object_fit(gpui::ObjectFit::Cover)
                        .into_any_element()
                }
            } else if is_win95 {
                use crate::gui::theme::appearance::apply_sunken_bevel_w95;
                apply_sunken_bevel_w95(div(), &theme.tokens.colors.bevel)
                    .w(px(42.0)).h(px(42.0))
                    .bg(theme.tokens.colors.bevel.face)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.0))
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.no_photo)
                    .into_any_element()
            } else {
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
            };
            // Wrap in clickable container
            div()
                .id("portrait_click_area")
                .cursor_pointer()
                .relative()
                .child(inner)
                .child(
                    // Hover overlay hint
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 })
                        .hover(|h| h.bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.45 }))
                        .child(
                            div()
                                .text_size(px(if is_win95 { 8.0 } else { 9.0 }))
                                .text_color(gpui::Hsla { h: 0.0, s: 0.0, l: 1.0, a: 0.0 })
                                .hover(|h| h.text_color(gpui::Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 }))
                                .child("📷"),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(
                        MediaMsg::OpenProfilePicker { person_id: portrait_pid.clone() },
                        cx,
                    );
                }))
                .into_any_element()
        };

        let header = div()
            .when(is_win95, |d| d.p(px(4.0)).bg(theme.tokens.colors.bevel.face))
            .when(!is_win95, |d| d.p_3().bg(theme.tokens.colors.bg.panel))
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
                            this.handle_message(ExplorerMsg::NavigateBack, cx);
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
                                let detail_pid_for_overlay = detail.person.person_id.clone();
                                div()
                                    .id("detail-name-hover-trigger")
                                    .on_hover(cx.listener({
                                        let detail_pid_for_overlay = detail_pid_for_overlay.clone();
                                        move |this, hovered, _, cx| {
                                            if *hovered {
                                                let entering =
                                                    this.layout.person_id_overlay_pid.as_deref()
                                                        != Some(detail_pid_for_overlay.as_str());
                                                this.layout.person_id_overlay_trigger_hovered = true;
                                                this.layout.person_id_overlay_hovered = false;
                                                if entering {
                                                    this.layout.person_id_overlay_anchor = None;
                                                    if this.layout.person_id_overlay_pid.as_deref()
                                                        != Some(detail_pid_for_overlay.as_str())
                                                    {
                                                        this.layout.person_id_overlay_copied_pid = None;
                                                    }
                                                }
                                                this.layout.person_id_overlay_pid =
                                                    Some(detail_pid_for_overlay.clone());
                                                cx.notify();
                                            } else {
                                                this.layout.person_id_overlay_trigger_hovered = false;
                                                if this.layout.person_id_overlay_pid.as_deref()
                                                    == Some(detail_pid_for_overlay.as_str())
                                                {
                                                    this.schedule_person_id_overlay_hide(
                                                        detail_pid_for_overlay.clone(),
                                                        cx,
                                                    );
                                                }
                                                cx.notify();
                                            }
                                        }
                                    }))
                                    .on_mouse_move(cx.listener({
                                        let detail_pid_for_overlay = detail_pid_for_overlay.clone();
                                        move |this, ev: &MouseMoveEvent, _, cx| {
                                            if this.layout.person_id_overlay_pid.as_deref()
                                                == Some(detail_pid_for_overlay.as_str())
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
                                    .when(!is_win95, |d| d.text_lg())
                                    .when(is_win95, |d| d.text_size(px(13.0)).font_weight(gpui::FontWeight::BOLD))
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
                                    .when(!is_win95, |d| d.text_sm())
                                    .when(is_win95, |d| d.text_size(px(11.0)))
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
                                                .rounded(theme.corner(3.0))
                                                .bg(theme.tokens.colors.status.success.opacity(if is_win95 { 0.0 } else { 0.1 }))
                                                .text_color(theme.tokens.colors.status.success)
                                                .child(t.local_label),
                                        )
                                    })
                                    .when(!is_local_person && !is_stub, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded(theme.corner(3.0))
                                                .bg(if is_win95 {
                                                    theme.tokens.colors.bevel.face
                                                } else {
                                                    theme.tokens.colors.bg.selected
                                                })
                                                .text_color(if is_win95 {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.accent.default
                                                })
                                                .child(t.col_fs_label),
                                        )
                                    })
                                    .when(is_stub, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded(theme.corner(3.0))
                                                .bg(theme.tokens.colors.status.warning.opacity(if is_win95 { 0.0 } else { 0.1 }))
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
                                        .when(!is_win95, |d| {
                                            d.border_1()
                                                .border_color(theme.tokens.colors.border.default)
                                                .bg(theme.tokens.colors.bg.app)
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        })
                                        .when(is_win95, |d| {
                                            use crate::gui::theme::apply_raised_bevel_w95;
                                            apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                .bg(theme.tokens.colors.bevel.face)
                                        })
                                        .text_xs()
                                        .text_color(theme.tokens.colors.accent.default)
                                        .cursor_pointer()
                                        .child(t.open_in_fs)
                                        .on_click(cx.listener(move |_, _, _, _| {
                                            if let Err(e) = open::that_detached(&fs_url) {
                                                log::warn!("failed to open FS URL in OS: {e:#}");
                                            }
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
                                            .when(!is_win95, |d| {
                                                d.border_1()
                                                    .border_color(theme.tokens.colors.border.default)
                                                    .bg(theme.tokens.colors.bg.panel)
                                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            })
                                            .when(is_win95, |d| {
                                                use crate::gui::theme::apply_raised_bevel_w95;
                                                apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                    .bg(theme.tokens.colors.bevel.face)
                                            })
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.secondary)
                                            .cursor_pointer()
                                            .child(t.edit)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.handle_message(
                                                    ExplorerMsg::BeginPersonEdit,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child({
                                        let pid_for_sheet = fs_person_id.clone();
                                        div()
                                            .id("person_sheet_btn")
                                            .px_2()
                                            .py_0p5()
                                            .when(!is_win95, |d| {
                                                d.border_1()
                                                    .border_color(theme.tokens.colors.border.default)
                                                    .bg(theme.tokens.colors.bg.panel)
                                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            })
                                            .when(is_win95, |d| {
                                                use crate::gui::theme::apply_raised_bevel_w95;
                                                apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                    .bg(theme.tokens.colors.bevel.face)
                                            })
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.secondary)
                                            .cursor_pointer()
                                            .child(t.export_family_sheet)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    BookMsg::ExportFamilyGroupSheet(
                                                        pid_for_sheet.clone(),
                                                    ),
                                                    cx,
                                                );
                                            }))
                                    })
                                    .when(edit_mode, |d| {
                                        d.child(
                                            div()
                                                .id("person_edit_save_btn")
                                                .px_2()
                                                .py_0p5()
                                                .when(!is_win95, |d| {
                                                    d.bg(theme.tokens.colors.accent.default)
                                                        .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                                })
                                                .when(is_win95, |d| {
                                                    use crate::gui::theme::apply_raised_bevel_w95;
                                                    apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                        .bg(theme.tokens.colors.bevel.face)
                                                })
                                                .text_xs()
                                                .text_color(if is_win95 {
                                                    theme.tokens.colors.text.primary
                                                } else {
                                                    theme.tokens.colors.text.inverse
                                                })
                                                .cursor_pointer()
                                                .child(t.save)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.handle_message(
                                                        ExplorerMsg::SavePersonEdit,
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("person_edit_cancel_btn")
                                                .px_2()
                                                .py_0p5()
                                                .when(!is_win95, |d| {
                                                    d.border_1()
                                                        .border_color(theme.tokens.colors.border.default)
                                                        .bg(theme.tokens.colors.bg.panel)
                                                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                })
                                                .when(is_win95, |d| {
                                                    use crate::gui::theme::apply_raised_bevel_w95;
                                                    apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                        .bg(theme.tokens.colors.bevel.face)
                                                })
                                                .text_xs()
                                                .text_color(theme.tokens.colors.text.secondary)
                                                .cursor_pointer()
                                                .child(t.cancel)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.handle_message(
                                                        ExplorerMsg::CancelPersonEdit,
                                                        cx,
                                                    );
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
                                                .when(!is_win95, |d| {
                                                    d.border_1()
                                                        .border_color(
                                                            theme.tokens.colors.status.error.opacity(0.4),
                                                        )
                                                        .bg(theme.tokens.colors.bg.panel)
                                                        .hover(|h| {
                                                            h.bg(theme
                                                                .tokens
                                                                .colors
                                                                .status
                                                                .error
                                                                .opacity(0.15))
                                                        })
                                                })
                                                .when(is_win95, |d| {
                                                    use crate::gui::theme::apply_raised_bevel_w95;
                                                    apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                        .bg(theme.tokens.colors.bevel.face)
                                                })
                                                .text_xs()
                                                .text_color(theme.tokens.colors.status.error)
                                                .cursor_pointer()
                                                .child(t.delete)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.handle_message(
                                                        ExplorerMsg::ConfirmDeletePerson(
                                                            pid_for_del.clone(),
                                                        ),
                                                        cx,
                                                    );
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
                                        .when(!is_win95, |d| {
                                            d.border_1()
                                                .border_color(theme.tokens.colors.border.default)
                                                .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                                .rounded(theme.corner(4.0))
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        })
                                        .when(is_win95, |d| {
                                            use crate::gui::theme::apply_raised_bevel_w95;
                                            apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                                .bg(theme.tokens.colors.bevel.face)
                                        })
                                        .text_xs()
                                        .text_color(theme.tokens.colors.status.warning)
                                        .cursor_pointer()
                                        .child(t.download_from_fs)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                SyncMsg::SyncSinglePerson(pid_for_sync.clone()),
                                                cx,
                                            );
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
                            }),
                    ), // close inner portrait+info div
            ); // close outer header div
        header
    }
}
