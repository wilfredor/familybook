use std::time::Duration;

use gpui::{
    ClipboardItem, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    SharedString, Window, div, prelude::*, px,
};

use crate::gui::messages::ExplorerMsg;
use crate::gui::ui::primitives::{
    ButtonVariant, ControlSize, PanelVariant, app_panel, button, list_row,
};
use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};

pub(super) mod toolbar;
pub(super) mod composition;

impl GpuiRoot {
    const EXPLORER_LIST_MIN_WIDTH: f32 = 220.0;
    const EXPLORER_DETAIL_MIN_WIDTH: f32 = 320.0;

    pub(super) fn clamp_explorer_list_width(&self, width: f32, window: &Window) -> f32 {
        let viewport = window.viewport_size();
        let max_width = (f32::from(viewport.width) - Self::EXPLORER_DETAIL_MIN_WIDTH)
            .max(Self::EXPLORER_LIST_MIN_WIDTH);
        width.clamp(Self::EXPLORER_LIST_MIN_WIDTH, max_width)
    }

    pub(crate) fn clear_person_id_overlay(&mut self) {
        self.layout.person_id_overlay_pid = None;
        self.layout.person_id_overlay_anchor = None;
        self.layout.person_id_overlay_copied_pid = None;
        self.layout.person_id_overlay_hovered = false;
        self.layout.person_id_overlay_trigger_hovered = false;
    }

    pub(crate) fn schedule_person_id_overlay_hide(
        &mut self,
        expected_pid: String,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    cx.background_executor()
                        .timer(Duration::from_millis(450))
                        .await;
                    this.update(&mut cx, |this, cx| {
                        let same_pid =
                            this.layout.person_id_overlay_pid.as_deref() == Some(expected_pid.as_str());
                        if same_pid
                            && !this.layout.person_id_overlay_trigger_hovered
                            && !this.layout.person_id_overlay_hovered
                        {
                            this.clear_person_id_overlay();
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(super) fn on_explorer_splitter_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left {
            return;
        }
        self.explorer.people_list_resizing = true;
        self.explorer.people_list_resize_start_x = f32::from(event.position.x);
        self.explorer.people_list_resize_start_width = self.explorer.people_list_width;
        window.prevent_default();
        cx.notify();
    }

    pub(super) fn on_explorer_splitter_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.explorer.people_list_resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.explorer.people_list_resizing = false;
            cx.notify();
            return;
        }

        let dx = f32::from(event.position.x) - self.explorer.people_list_resize_start_x;
        let desired = self.explorer.people_list_resize_start_width + dx;
        let clamped = self.clamp_explorer_list_width(desired, window);
        if (clamped - self.explorer.people_list_width).abs() > 0.5 {
            self.explorer.people_list_width = clamped;
            cx.notify();
        }
    }

    pub(super) fn on_explorer_splitter_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.explorer.people_list_resizing {
            return;
        }
        self.explorer.people_list_resizing = false;
        cx.notify();
    }

    pub(crate) fn person_id_hover_chip(
        &self,
        person_id: impl Into<String>,
        tooltip_key: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let pid = person_id.into();
        let key = tooltip_key.into();
        if self.layout.person_id_tooltip.as_deref() != Some(key.as_str()) {
            return div();
        }

        // Look up the FamilySearch external ID for this person, if any.
        let fs_id: Option<String> = self
            .explorer
            .person_lookup
            .iter()
            .find(|p| p.person_id == pid)
            .and_then(|p| p.fs_id.clone());

        // If the FS ID equals the internal person_id, the person was imported directly
        // from FamilySearch — no need to show it twice.
        let fs_id_differs = fs_id.as_deref().is_some_and(|f| f != pid.as_str());

        let copied = self.layout.person_id_tooltip_copied.as_deref() == Some(key.as_str());
        let copy_symbol = if copied { "✓" } else { "⧉" };
        let copy_color = if copied {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.accent.default
        };

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let chip_bg = if is_win95 {
            theme.tokens.colors.bevel.face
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
            use crate::gui::theme::appearance::w95_sunken_shadows;
            chip = chip
                .rounded(px(0.0))
                .border_1()
                .border_color(theme.tokens.colors.bevel.dark_shadow)
                .shadow_none()
                .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel));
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
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        fs_val.clone(),
                                    ));
                                    this.layout.person_id_tooltip_copied = Some(key_fs.clone());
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
                            .child(t.col_id),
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
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        pid_row.clone(),
                                    ));
                                    this.layout.person_id_tooltip_copied = Some(key_id.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        chip
    }

    pub(crate) fn person_id_overlay_chip(
        &self,
        person_id: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let pid = person_id.into();

        // Look up the FamilySearch external ID for this person, if any.
        let fs_id: Option<String> = self
            .explorer
            .person_lookup
            .iter()
            .find(|p| p.person_id == pid)
            .and_then(|p| p.fs_id.clone());

        let fs_id_differs = fs_id.as_deref().is_some_and(|f| f != pid.as_str());
        let copied = self.layout.person_id_overlay_copied_pid.as_deref() == Some(pid.as_str());
        let copy_symbol = if copied { "✓" } else { "⧉" };
        let copy_color = if copied {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.accent.default
        };

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let chip_bg = if is_win95 {
            theme.tokens.colors.bevel.face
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
            use crate::gui::theme::appearance::w95_sunken_shadows;
            chip = chip
                .rounded(px(0.0))
                .border_1()
                .border_color(theme.tokens.colors.bevel.dark_shadow)
                .shadow_none()
                .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel));
        }

        let show_fs_row = fs_id.is_some();
        let fs_display = fs_id.clone().unwrap_or_else(|| pid.clone());
        if show_fs_row {
            let fs_val = fs_display.clone();
            let pid_for_copy = pid.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(theme.tokens.colors.text.muted).child("FS"))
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
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        fs_val.clone(),
                                    ));
                                    this.layout.person_id_overlay_copied_pid = Some(pid_for_copy.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        if !show_fs_row || fs_id_differs {
            let pid_row = pid.clone();
            let pid_for_copy = pid.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.col_id),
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
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        pid_row.clone(),
                                    ));
                                    this.layout.person_id_overlay_copied_pid = Some(pid_for_copy.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        chip
    }
}
