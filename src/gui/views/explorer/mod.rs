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

    /// Render the Zed-style closeable tab bar above the person detail panel.
    ///
    /// Visual design follows Zed's tab bar exactly:
    /// - Horizontal scroll when tabs overflow (no clip)
    /// - Active tab "lifted" effect: no bottom border, background merges with panel
    /// - Inactive tabs: `border_b_1` forms the baseline
    /// - Absolute-positioned baseline line spans the full bar width
    /// - Close button (×) only visible on tab hover (group_hover pattern)
    /// - Single `border_l_1` separator between tabs (no double borders)
    pub(crate) fn render_person_tab_bar(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tabs = self.explorer.person_tabs.clone();
        let active_idx = self.explorer.active_tab_idx;

        if tabs.is_empty() {
            return div().into_any_element();
        }

        let is_win95 = self.theme.mode == crate::gui::theme::ThemeMode::Win95;

        // All colors cloned up-front — no self.theme borrow inside element tree.
        let c_bar_bg = self.theme.tokens.colors.bg.app;
        let c_bar_border = self.theme.tokens.colors.border.default;
        let c_tab_active_bg = self.theme.tokens.colors.bg.panel;
        let c_tab_inactive_bg = self.theme.tokens.colors.bg.app;
        let c_tab_hover_bg = self.theme.tokens.colors.bg.panel_muted;
        let c_tab_border = self.theme.tokens.colors.border.default;
        let c_text_primary = self.theme.tokens.colors.text.primary;
        let c_text_muted = self.theme.tokens.colors.text.muted;
        let c_text_disabled = self.theme.tokens.colors.text.disabled;
        let c_close_hover_text = self.theme.tokens.colors.status.error;
        // Win95 colors
        let c_face = self.theme.tokens.colors.bevel.face;
        let c_dark = self.theme.tokens.colors.bevel.dark_shadow;

        let mut tab_elements: Vec<gpui::AnyElement> = Vec::with_capacity(tabs.len());

        for (idx, tab) in tabs.iter().enumerate() {
            let is_active = idx == active_idx;
            let name = tab.display_name.clone();

            // Truncate long names — tabs stay compact
            let display = if name.chars().count() > 22 {
                format!("{}…", name.chars().take(22).collect::<String>())
            } else {
                name
            };

            let bg = if is_active { c_tab_active_bg } else { c_tab_inactive_bg };
            let text_color = if is_active { c_text_primary } else { c_text_muted };

            // Close button — invisible by default, appears on tab group hover
            let close_btn = if is_win95 {
                div()
                    .id(("person-tab-close", idx))
                    .invisible()
                    .group_hover("person-tab-group", |s| s.visible())
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(14.0))
                    .h(px(14.0))
                    .border_1()
                    .border_color(c_dark)
                    .bg(c_face)
                    .text_xs()
                    .text_color(c_text_primary)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.handle_message(ExplorerMsg::ClosePersonTab(idx), cx);
                    }))
                    .child("×")
            } else {
                div()
                    .id(("person-tab-close", idx))
                    .invisible()
                    .group_hover("person-tab-group", |s| s.visible())
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded(self.theme.corner(3.0))
                    .text_xs()
                    .text_color(c_text_disabled)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(c_close_hover_text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.handle_message(ExplorerMsg::ClosePersonTab(idx), cx);
                    }))
                    .child("×")
            };

            let tab_el = if is_win95 {
                div()
                    .id(("person-tab", idx))
                    .group("person-tab-group")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(8.0))
                    .h(if is_active { px(19.0) } else { px(17.0) })
                    .mt(if is_active { px(0.0) } else { px(2.0) })
                    .bg(if is_active { c_face } else { c_face.opacity(0.85) })
                    .border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .border_color(c_dark)
                    .when(!is_active, |s| s.border_b_1())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(ExplorerMsg::SwitchPersonTab(idx), cx);
                    }))
                    .child(
                        div()
                            .text_sm()
                            .text_color(text_color)
                            .truncate()
                            .max_w(px(180.0))
                            .child(display),
                    )
                    .child(close_btn)
            } else {
                div()
                    .id(("person-tab", idx))
                    // Group name for close-button hover reveal
                    .group("person-tab-group")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(12.0))
                    .h_full()
                    .bg(bg)
                    // Zed border pattern:
                    // - Separator: border_l_1 on every tab except the first (avoids double borders)
                    // - Active: no bottom border — tab "lifts out", background merges with panel below
                    // - Inactive: border_b_1 forms the baseline line
                    .when(idx > 0, |s| s.border_l_1().border_color(c_tab_border))
                    .when(is_active, |s| s.pb(px(1.0)))
                    .when(!is_active, |s| s.border_b_1().border_color(c_tab_border))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(ExplorerMsg::SwitchPersonTab(idx), cx);
                    }))
                    .hover(move |s| s.bg(c_tab_hover_bg))
                    .child(
                        div()
                            .text_sm()
                            .text_color(text_color)
                            .truncate()
                            .max_w(px(180.0))
                            .child(display),
                    )
                    .child(close_btn)
            };

            tab_elements.push(tab_el.into_any_element());
        }

        // Two-layer structure matching Zed:
        // 1. Absolute baseline line across full width (covers the gap left by active tab)
        // 2. Horizontally-scrollable tab strip
        if is_win95 {
            div()
                .id("person-tab-bar")
                .relative()
                .flex_shrink_0()
                .h(px(22.0))
                .bg(c_face)
                .border_b_1()
                .border_color(c_dark)
                .items_end()
                .child(
                    div()
                        .id("person-tab-strip")
                        .h_full()
                        .flex()
                        .flex_row()
                        .items_end()
                        .overflow_x_scroll()
                        .children(tab_elements),
                )
                .into_any_element()
        } else {
            div()
                .id("person-tab-bar")
                .relative()
                .flex_shrink_0()
                .h(px(32.0))
                .bg(c_bar_bg)
                .child(
                    // Baseline line — sits at the very bottom, full width
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w_full()
                        .h(px(1.0))
                        .bg(c_bar_border),
                )
                .child(
                    // Scrollable tab strip — no clip, scrolls when tabs overflow
                    div()
                        .id("person-tab-strip")
                        .h_full()
                        .flex()
                        .flex_row()
                        .overflow_x_scroll()
                        .children(tab_elements),
                )
                .into_any_element()
        }
    }

    pub(crate) fn person_id_hover_chip(
        &self,
        person_id: impl Into<String>,
        tooltip_key: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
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
        let mut chip = if is_win95 {
            div()
                .px_2().py_1()
                .rounded(px(0.0))
                .border_1()
                .border_color(theme.tokens.colors.bevel.black)
                .bg(theme.tokens.colors.bevel.white)
                .flex().flex_col().gap_0p5()
                .text_xs()
                .line_height(theme.line_height_tight())
        } else {
            div()
                .px_2().py_1()
                .rounded(theme.corner(theme.tokens.density.radius.md))
                .border_2()
                .border_color(theme.tokens.colors.accent.default)
                .bg(theme.tokens.colors.bg.selected)
                .when(!reduce_fx, |d| d.shadow_md())
                .flex().flex_col().gap_0p5()
                .text_xs()
                .line_height(theme.line_height_tight())
        };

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
        let reduce_fx = theme.reduce_effects;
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
        let mut chip = if is_win95 {
            div()
                .px_2().py_1()
                .rounded(px(0.0))
                .border_1()
                .border_color(theme.tokens.colors.bevel.black)
                .bg(theme.tokens.colors.bevel.white)
                .flex().flex_col().gap_0p5()
                .text_xs()
                .line_height(theme.line_height_tight())
        } else {
            div()
                .px_2().py_1()
                .rounded(theme.corner(theme.tokens.density.radius.md))
                .border_2()
                .border_color(theme.tokens.colors.accent.default)
                .bg(theme.tokens.colors.bg.selected)
                .when(!reduce_fx, |d| d.shadow_md())
                .flex().flex_col().gap_0p5()
                .text_xs()
                .line_height(theme.line_height_tight())
        };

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
