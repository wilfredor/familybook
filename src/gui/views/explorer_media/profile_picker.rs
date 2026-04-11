use gpui::{IntoElement, div, img, prelude::*, px};

use crate::gui::messages::MediaMsg;
use crate::gui::views::explorer_dialogs::{w95_dialog_button, w95_titlebar_close_btn};
use crate::gui::{GpuiRoot, i18n};

const THUMB: f32 = 64.0;

impl GpuiRoot {
    pub(crate) fn render_profile_picker_overlay(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        if !self.explorer.profile_picker_open {
            return div().into_any_element();
        }

        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let current_profile = self.explorer.profile_blob_id;

        // Collect only image blobs
        let image_blobs: Vec<_> = self
            .explorer
            .person_media_blobs
            .iter()
            .filter(|b| super::viewer::is_image_blob(&b.filename))
            .collect();

        // Determine person_id from current state
        let person_id = self
            .explorer
            .selected_person_id
            .clone()
            .unwrap_or_default();
        let pid_import = person_id.clone();
        let pid_clear = person_id.clone();

        // ── Build grid of image blobs ────────────────────────────────────
        let mut grid = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .p(px(8.0));

        if image_blobs.is_empty() {
            grid = grid.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.media_no_items),
            );
        } else {
            for blob in &image_blobs {
                let bid = blob.id;
                let is_current = current_profile == Some(bid);
                let cached_path = self.explorer.media_blob_cache.get(&bid)
                    .map(|p| p.to_string_lossy().to_string());
                let pid_set = person_id.clone();
                let label = blob.title.as_deref()
                    .unwrap_or(&blob.filename)
                    .chars().take(12).collect::<String>();

                let thumb: gpui::AnyElement = if let Some(ref path) = cached_path {
                    img(gpui::SharedString::from(path.clone()))
                        .w(px(THUMB)).h(px(THUMB))
                        .object_fit(gpui::ObjectFit::Cover)
                        .into_any_element()
                } else {
                    div()
                        .w(px(THUMB)).h(px(THUMB))
                        .flex().items_center().justify_center()
                        .text_size(px(20.0))
                        .child("🖼")
                        .into_any_element()
                };

                let border_color = if is_current {
                    theme.tokens.colors.accent.default
                } else {
                    theme.tokens.colors.border.default
                };

                grid = grid.child(
                    div()
                        .id(gpui::ElementId::Integer(bid as u64 + 9_000_000))
                        .flex().flex_col().items_center().gap_1()
                        .cursor_pointer()
                        .w(px(THUMB + 8.0))
                        .p(px(3.0))
                        .border_2()
                        .border_color(border_color)
                        .when(is_win95, |d| d.bg(theme.tokens.colors.bevel.face))
                        .when(!is_win95, |d| d.rounded(theme.corner(4.0)).bg(theme.tokens.colors.bg.surface))
                        .hover(|h| h.border_color(theme.tokens.colors.accent.default))
                        .child(
                            div()
                                .w(px(THUMB)).h(px(THUMB))
                                .overflow_hidden()
                                .when(!is_win95, |d| d.rounded(theme.corner(3.0)))
                                .child(thumb),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(if is_current {
                                    theme.tokens.colors.accent.default
                                } else {
                                    theme.tokens.colors.text.secondary
                                })
                                .child(if is_current { format!("✓ {label}") } else { label }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                MediaMsg::SetProfileMedia { person_id: pid_set.clone(), blob_id: bid },
                                cx,
                            );
                            this.explorer.profile_picker_open = false;
                            cx.notify();
                        })),
                );
            }
        }

        // ── Action buttons ───────────────────────────────────────────────
        let import_btn_pid = pid_import.clone();
        let import_btn: gpui::AnyElement = if is_win95 {
            w95_dialog_button(theme, t.media_import_file)
                .id("profile_picker_import")
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(
                        MediaMsg::ImportLocalMediaFile(import_btn_pid.clone()),
                        cx,
                    );
                    this.explorer.profile_picker_open = false;
                }))
                .into_any_element()
        } else {
            div()
                .id("profile_picker_import")
                .px_3().py_1()
                .border_1()
                .border_color(theme.tokens.colors.accent.default.opacity(0.5))
                .text_xs()
                .text_color(theme.tokens.colors.accent.default)
                .rounded(theme.corner(4.0))
                .cursor_pointer()
                .hover(|h| h.bg(theme.tokens.colors.accent.default.opacity(0.08)))
                .child(t.media_import_file)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(
                        MediaMsg::ImportLocalMediaFile(pid_import.clone()),
                        cx,
                    );
                    this.explorer.profile_picker_open = false;
                }))
                .into_any_element()
        };

        let clear_btn: gpui::AnyElement = if current_profile.is_some() {
            if is_win95 {
                w95_dialog_button(theme, t.media_is_profile)
                    .id("profile_picker_clear")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            MediaMsg::ClearProfileMedia { person_id: pid_clear.clone() },
                            cx,
                        );
                        this.explorer.profile_picker_open = false;
                    }))
                    .into_any_element()
            } else {
                div()
                    .id("profile_picker_clear")
                    .px_3().py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .rounded(theme.corner(4.0))
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(t.media_is_profile)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            MediaMsg::ClearProfileMedia { person_id: pid_clear.clone() },
                            cx,
                        );
                        this.explorer.profile_picker_open = false;
                    }))
                    .into_any_element()
            }
        } else {
            div().into_any_element()
        };

        // ── Dialog panel ─────────────────────────────────────────────────
        let panel = if is_win95 {
            use crate::gui::theme::w95_raised_bevel_wrap;
            let bevel = &theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full().h(px(18.0))
                            .bg(theme.tokens.colors.accent.default)
                            .flex().flex_row().items_center()
                            .px(px(3.0)).gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.tokens.colors.bevel.white)
                                    .child("Foto de perfil"),
                            )
                            .child(
                                w95_titlebar_close_btn(theme)
                                    .id("profile_picker_x")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.profile_picker_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(grid)
                    .child(
                        div()
                            .px(px(8.0)).pb(px(8.0))
                            .flex().flex_row().gap_1()
                            .child(import_btn)
                            .child(clear_btn),
                    ),
                bevel,
            )
            .w(px(340.0))
            .id("profile_picker_panel")
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        } else {
            div()
                .id("profile_picker_panel")
                .w(px(360.0))
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.strong)
                .rounded(theme.corner(8.0))
                .shadow_lg()
                .flex().flex_col()
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .child(
                    div()
                        .px_3().py_2()
                        .border_b_1()
                        .border_color(theme.tokens.colors.border.default)
                        .flex().items_center().justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.tokens.colors.text.primary)
                                .child("Foto de perfil"),
                        )
                        .child(
                            div()
                                .id("profile_picker_close_btn")
                                .px_2().py_0p5()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .cursor_pointer()
                                .hover(|h| h.text_color(theme.tokens.colors.text.primary))
                                .child("✕")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explorer.profile_picker_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(grid)
                .child(
                    div()
                        .px_3().pb_3().pt_2()
                        .border_t_1()
                        .border_color(theme.tokens.colors.border.default)
                        .flex().gap_2()
                        .child(import_btn)
                        .child(clear_btn),
                )
        };

        let backdrop_alpha = if is_win95 { 0.15 } else { 0.5 };
        div()
            .id("profile_picker_overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("profile_picker_backdrop")
                    .absolute()
                    .inset_0()
                    .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: backdrop_alpha })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.explorer.profile_picker_open = false;
                        cx.notify();
                    })),
            )
            .child(div().relative().child(panel))
            .into_any_element()
    }
}
