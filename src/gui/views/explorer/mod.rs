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

/// Render Zed's pin.svg with the given color (hex string like "#a0b0c0").
/// Returns a 32x32 RGBA RenderImage (crisp at any 1x/2x DPI).
fn render_pin_icon(r: u8, g: u8, b: u8) -> Option<std::sync::Arc<gpui::RenderImage>> {
    const PIN_SVG_TEMPLATE: &str = include_str!("../../../../assets/pin.svg");
    let hex = format!("#{r:02x}{g:02x}{b:02x}");
    let svg_str = PIN_SVG_TEMPLATE.replace("STROKE_COLOR", &hex);
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(&svg_str, &opts).ok()?;
    let scale = 2u32; // 2× for retina clarity
    let w = (tree.size().width() * scale as f32) as u32;
    let h = (tree.size().height() * scale as f32) as u32;
    let xf = resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32);
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, xf, &mut pm.as_mut());
    let buf = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(w, h, pm.take())?;
    let frame = image::Frame::new(buf);
    Some(std::sync::Arc::new(gpui::RenderImage::new(
        smallvec::smallvec![frame],
    )))
}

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

    /// Ensure the pin icon cache is up-to-date with the current accent color.
    /// Must be called (once, with &mut self) before render_person_tab_bar.
    pub(crate) fn ensure_pin_icon_cache(&mut self) {
        let accent_rgba: gpui::Rgba = self.theme.tokens.colors.accent.default.into();
        let ar = (accent_rgba.r * 255.0) as u8;
        let ag = (accent_rgba.g * 255.0) as u8;
        let ab = (accent_rgba.b * 255.0) as u8;
        let key = ((ar as u32) << 16) | ((ag as u32) << 8) | (ab as u32);
        if self.explorer.pin_icon_cache.as_ref().map(|(k, _)| *k) != Some(key) {
            self.explorer.pin_icon_cache = render_pin_icon(ar, ag, ab).map(|img| (key, img));
        }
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
        let pinned_count = self.explorer.pinned_tab_count;

        if tabs.is_empty() {
            return div().into_any_element();
        }

        let is_win95 = self.theme.mode == crate::gui::theme::ThemeMode::Win95;

        // Colors up-front — no self.theme borrow inside element tree.
        let c_bar_bg = self.theme.tokens.colors.bg.app;
        let c_bar_border = self.theme.tokens.colors.border.default;
        let c_tab_active_bg = self.theme.tokens.colors.bg.panel;
        let c_tab_inactive_bg = self.theme.tokens.colors.bg.app;
        let c_tab_hover_bg = self.theme.tokens.colors.bg.panel_muted;
        let c_tab_border = self.theme.tokens.colors.border.default;
        let c_text_primary = self.theme.tokens.colors.text.primary;
        let c_text_muted = self.theme.tokens.colors.text.muted;
        let c_text_disabled = self.theme.tokens.colors.text.disabled;
        let c_close_hover = self.theme.tokens.colors.status.error;
        let c_pin_active = self.theme.tokens.colors.accent.default;
        let c_face = self.theme.tokens.colors.bevel.face;
        let c_dark = self.theme.tokens.colors.bevel.dark_shadow;
        let corner = self.theme.corner(3.0);

        // Read cached pin icon (cache is updated by ensure_pin_icon_cache before render).
        let pin_img = self.explorer.pin_icon_cache.as_ref().map(|(_, img)| img.clone());
        let total = tabs.len();
        let has_nav_back = !self.explorer.tab_nav_back.is_empty();
        let has_nav_forward = !self.explorer.tab_nav_forward.is_empty();
        let tab_hover_idx = self.explorer.tab_hover_idx;

        let mut tab_elements: Vec<gpui::AnyElement> = Vec::with_capacity(total);

        for (idx, tab) in tabs.iter().enumerate() {
            let is_active = idx == active_idx;
            let is_pinned = tab.pinned;
            let name = tab.display_name.clone();

            // Truncate long names — same rule for pinned and unpinned
            let display = if name.chars().count() > 18 {
                format!("{}…", name.chars().take(18).collect::<String>())
            } else {
                name.clone()
            };
            let _tooltip_name = name.clone();

            let bg = if is_active { c_tab_active_bg } else { c_tab_inactive_bg };
            let text_color = if is_active { c_text_primary } else { c_text_muted };

            // Right slot: unpin icon for pinned tabs, close button for unpinned
            let right_slot: gpui::AnyElement = if is_pinned {
                // Pin icon — click to unpin
                let pin_div = div()
                    .id(("person-tab-pin", idx))
                    .invisible()
                    .group_hover("person-tab-group", |s| s.visible())
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(14.0))
                    .h(px(14.0))
                    .rounded(corner)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.handle_message(ExplorerMsg::UnpinPersonTab(idx), cx);
                    }));
                if let Some(img) = pin_img.clone() {
                    pin_div
                        .child(
                            gpui::img(gpui::ImageSource::Render(img))
                                .w(px(14.0))
                                .h(px(14.0)),
                        )
                        .into_any_element()
                } else {
                    pin_div
                        .text_size(px(10.0))
                        .text_color(c_pin_active)
                        .child("📌")
                        .into_any_element()
                }
            } else if is_win95 {
                let close_content = div()
                    .flex().items_center().justify_center()
                    .flex_grow()
                    .h_full()
                    .text_size(px(12.0))
                    .text_color(c_text_primary)
                    .child("×");
                let bevel = &self.theme.tokens.colors.bevel;
                use crate::gui::theme::appearance::w95_raised_bevel_wrap;
                w95_raised_bevel_wrap(close_content, bevel)
                    .id(("person-tab-close", idx))
                    .invisible()
                    .group_hover("person-tab-group", |s| s.visible())
                    .w(px(14.0)).h(px(14.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.handle_message(ExplorerMsg::ClosePersonTab(idx), cx);
                    }))
                    .into_any_element()
            } else {
                div()
                    .id(("person-tab-close", idx))
                    .invisible()
                    .group_hover("person-tab-group", |s| s.visible())
                    .flex().items_center().justify_center()
                    .w(px(16.0)).h(px(16.0))
                    .rounded(corner)
                    .text_xs().text_color(c_text_disabled)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(c_close_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.handle_message(ExplorerMsg::ClosePersonTab(idx), cx);
                    }))
                    .child("×")
                    .into_any_element()
            };

            // Context menu items (built per-tab, captured by idx)
            let tab_el = if is_win95 {
                use crate::gui::theme::apply_raised_bevel_w95;
                let bevel_ref = &self.theme.tokens.colors.bevel;
                apply_raised_bevel_w95(
                    div()
                        .id(("person-tab", idx))
                        .group("person-tab-group")
                        .flex().flex_row().items_center().gap(px(4.0))
                        .px(px(8.0))
                        .h(if is_active { px(21.0) } else { px(17.0) })
                        .mt(if is_active { px(0.0) } else { px(2.0) })
                        .bg(if is_active { c_face } else { c_face.opacity(0.85) })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(ExplorerMsg::SwitchPersonTab(idx), cx);
                        }))
                        .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.handle_message(ExplorerMsg::SwitchPersonTab(idx), cx);
                        }))
                        .child(
                            div().text_sm().text_color(text_color).truncate()
                                .max_w(px(140.0))
                                .child(display.clone()),
                        )
                        .child(right_slot),
                    bevel_ref,
                )
                .into_any_element()
            } else {
                let show_tooltip = tab_hover_idx == Some(idx) && name.chars().count() > 18;
                let tooltip_text = name.clone();
                div()
                    .id(("person-tab", idx))
                    .group("person-tab-group")
                    .relative()
                    .flex().flex_row().items_center().gap(px(4.0))
                    .px(px(12.0))
                    .h_full()
                    .bg(bg)
                    .when(idx > 0, |s| s.border_l_1().border_color(c_tab_border))
                    .when(is_active, |s| s.pb(px(1.0)))
                    .when(!is_active, |s| s.border_b_1().border_color(c_tab_border))
                    .when(is_pinned && idx == pinned_count.saturating_sub(1) && total > pinned_count,
                        |s| s.border_r_2().border_color(c_tab_border))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(ExplorerMsg::SwitchPersonTab(idx), cx);
                    }))
                    .hover(move |s| s.bg(c_tab_hover_bg))
                    // Hover state for tooltip
                    .on_hover(cx.listener(move |this, hovered, _, cx| {
                        let new_idx = if *hovered { Some(idx) } else { None };
                        if this.explorer.tab_hover_idx != new_idx {
                            this.explorer.tab_hover_idx = new_idx;
                            cx.notify();
                        }
                    }))
                    // Middle-click to close (except pinned)
                    .on_mouse_down(MouseButton::Middle, cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !is_pinned {
                            this.handle_message(ExplorerMsg::ClosePersonTab(idx), cx);
                        }
                    }))
                    // Context menu on right-click — capture mouse position for root-level overlay
                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.handle_message(ExplorerMsg::SwitchPersonTab(idx), cx);
                        this.explorer.tab_context_menu_idx = Some(idx);
                        this.explorer.tab_context_menu_pos = Some((
                            f32::from(event.position.x),
                            f32::from(event.position.y),
                        ));
                        cx.notify();
                    }))
                    .child(
                        div().text_sm().text_color(text_color).truncate()
                            .max_w(px(140.0))
                            .child(display.clone()),
                    )
                    .when(is_pinned && is_active, |s| {
                        s.child(
                            div().absolute().bottom(px(-1.0)).left_0().w_full()
                                .h(px(2.0)).bg(c_pin_active)
                        )
                    })
                    .child(right_slot)
                    // Tooltip on hover (full name for pinned/truncated tabs)
                    .when(show_tooltip, |s| {
                        s.child(
                            div()
                                .absolute()
                                .top(px(32.0))
                                .left_0()
                                .bg(c_tab_active_bg)
                                .border_1()
                                .border_color(c_tab_border)
                                .rounded(corner)
                                .shadow_lg()
                                .px(px(8.0))
                                .py(px(4.0))
                                .text_xs()
                                .text_color(c_text_primary)
                                .child(SharedString::from(tooltip_text))
                        )
                    })
                    .into_any_element()
            };

            tab_elements.push(tab_el.into_any_element());
        }

        // Two-layer structure matching Zed:
        // 1. Absolute baseline line across full width
        // 2. Horizontally-scrollable tab strip
        if is_win95 {
            use crate::gui::theme::apply_raised_bevel_w95;
            let bevel = &self.theme.tokens.colors.bevel;
            apply_raised_bevel_w95(
                div()
                    .id("person-tab-bar")
                    .relative()
                    .flex_shrink_0()
                    .h(px(22.0))
                    .bg(c_face)
                    .items_end(),
                bevel,
            )
            .child(
                div()
                    .id("person-tab-strip")
                    .h_full()
                    .flex().flex_row().items_end()
                    .overflow_x_scroll()
                    .children(tab_elements),
            )
            .into_any_element()
        } else {
            let nav_btn_color = |enabled: bool| {
                if enabled { c_text_muted } else { c_text_disabled }
            };
            let back_color = nav_btn_color(has_nav_back);
            let fwd_color = nav_btn_color(has_nav_forward);

            // Back/Forward nav buttons (Zed-style, left of tabs)
            let back_btn = div()
                .id("tab-nav-back")
                .flex().items_center().justify_center()
                .w(px(28.0)).h_full()
                .text_sm().text_color(back_color)
                .when(has_nav_back, |s| s.cursor_pointer().hover(move |h| h.bg(c_tab_hover_bg)))
                .when(!has_nav_back, |s| s.cursor_default())
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if has_nav_back {
                        this.tab_navigate_back(cx);
                    }
                }))
                .child("←");

            let fwd_btn = div()
                .id("tab-nav-fwd")
                .flex().items_center().justify_center()
                .w(px(28.0)).h_full()
                .text_sm().text_color(fwd_color)
                .when(has_nav_forward, |s| s.cursor_pointer().hover(move |h| h.bg(c_tab_hover_bg)))
                .when(!has_nav_forward, |s| s.cursor_default())
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if has_nav_forward {
                        this.tab_navigate_forward(cx);
                    }
                }))
                .child("→");

            div()
                .id("person-tab-bar")
                .relative()
                .flex_shrink_0()
                .flex().flex_row()
                .h(px(32.0))
                .bg(c_bar_bg)
                .child(
                    div()
                        .absolute().bottom_0().left_0()
                        .w_full().h(px(1.0))
                        .bg(c_bar_border),
                )
                .child(back_btn)
                .child(fwd_btn)
                .child(
                    div()
                        .id("person-tab-strip")
                        .h_full()
                        .flex().flex_row()
                        .flex_1()
                        .overflow_x_scroll()
                        .children(tab_elements),
                )
                .into_any_element()
        }
    }

    /// Render the tab context menu as a root-level absolute overlay (avoids overflow-clip issues).
    /// Call from `render.rs` root, positioned at the stored mouse anchor.
    pub(crate) fn render_tab_context_menu_overlay(
        &self,
        window: &gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let (idx, (ax, ay)) = match (self.explorer.tab_context_menu_idx, self.explorer.tab_context_menu_pos) {
            (Some(i), Some(pos)) => (i, pos),
            _ => return None,
        };
        let tabs = &self.explorer.person_tabs;
        if idx >= tabs.len() { return None; }

        let vp = window.viewport_size();
        let menu_w = 215.0_f32;
        let menu_h_est = 248.0_f32; // estimated height
        let left = (ax + 2.0).min(f32::from(vp.width) - menu_w - 4.0).max(4.0);
        let top  = if ay + menu_h_est + 4.0 > f32::from(vp.height) {
            (ay - menu_h_est).max(4.0)
        } else {
            ay + 2.0
        };

        let is_pinned   = tabs[idx].pinned;
        let total       = tabs.len();
        let pinned_count = self.explorer.pinned_tab_count;
        let pin_label: &'static str = if is_pinned { "Unpin Tab" } else { "Pin Tab" };

        let has_left_unpinned  = idx > pinned_count;
        let has_right_unpinned = (idx + 1..total).any(|i| !tabs[i].pinned);
        let has_other_unpinned = (0..total).any(|i| i != idx && !tabs[i].pinned);

        let corner   = self.theme.corner(3.0);
        let menu_bg  = self.theme.tokens.colors.bg.panel;
        let menu_border = self.theme.tokens.colors.border.default;
        let menu_text   = self.theme.tokens.colors.text.primary;
        let menu_muted  = self.theme.tokens.colors.text.muted;
        let menu_disabled = self.theme.tokens.colors.text.disabled;
        let menu_danger = self.theme.tokens.colors.status.error;

        let el = div()
            .id("tab-ctx-menu-overlay")
            .absolute()
            .left(px(left))
            .top(px(top))
            .bg(menu_bg)
            .border_1()
            .border_color(menu_border)
            .rounded(corner)
            .shadow_lg()
            .py(px(4.0))
            .min_w(px(menu_w))
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.explorer.tab_context_menu_idx = None;
                this.explorer.tab_context_menu_pos = None;
                cx.notify();
            }))
            // ── Close
            .child(
                div().id(("ctx-close", idx)).px(px(12.0)).py(px(5.0)).text_sm()
                    .text_color(menu_danger).cursor_pointer()
                    .hover(move |s| s.bg(menu_danger.opacity(0.10)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.explorer.tab_context_menu_idx = None;
                        this.explorer.tab_context_menu_pos = None;
                        this.close_person_tab_force(idx, true, cx);
                    }))
                    .child("Close")
            )
            // ── Close Others
            .child(
                div().id(("ctx-close-others", idx)).px(px(12.0)).py(px(5.0)).text_sm()
                    .text_color(if has_other_unpinned { menu_text } else { menu_text.opacity(0.35) })
                    .when(has_other_unpinned, |s| s.cursor_pointer()
                        .hover(move |h| h.bg(menu_text.opacity(0.08)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.explorer.tab_context_menu_idx = None;
                            this.explorer.tab_context_menu_pos = None;
                            this.handle_message(ExplorerMsg::CloseOtherPersonTabs(idx), cx);
                        })))
                    .when(!has_other_unpinned, |s| s.cursor_default())
                    .child("Close Others")
            )
            .child(ctx_menu_separator(menu_border))
            // ── Close Left
            .child(
                div().id(("ctx-close-left", idx)).px(px(12.0)).py(px(5.0)).text_sm()
                    .text_color(if has_left_unpinned { menu_muted } else { menu_muted.opacity(0.35) })
                    .when(has_left_unpinned, |s| s.cursor_pointer()
                        .hover(move |h| h.bg(menu_muted.opacity(0.08)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.explorer.tab_context_menu_idx = None;
                            this.explorer.tab_context_menu_pos = None;
                            this.handle_message(ExplorerMsg::ClosePersonTabsToLeft(idx), cx);
                        })))
                    .when(!has_left_unpinned, |s| s.cursor_default())
                    .child("Close Left")
            )
            // ── Close Right
            .child(
                div().id(("ctx-close-right", idx)).px(px(12.0)).py(px(5.0)).text_sm()
                    .text_color(if has_right_unpinned { menu_muted } else { menu_muted.opacity(0.35) })
                    .when(has_right_unpinned, |s| s.cursor_pointer()
                        .hover(move |h| h.bg(menu_muted.opacity(0.08)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.explorer.tab_context_menu_idx = None;
                            this.explorer.tab_context_menu_pos = None;
                            this.handle_message(ExplorerMsg::ClosePersonTabsToRight(idx), cx);
                        })))
                    .when(!has_right_unpinned, |s| s.cursor_default())
                    .child("Close Right")
            )
            .child(ctx_menu_separator(menu_border))
            // ── Close All (non-pinned)
            .child(
                div().id(("ctx-close-all", idx)).px(px(12.0)).py(px(5.0)).text_sm()
                    .text_color(menu_disabled).cursor_pointer()
                    .hover(move |s| s.bg(menu_disabled.opacity(0.08)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.explorer.tab_context_menu_idx = None;
                        this.explorer.tab_context_menu_pos = None;
                        this.handle_message(ExplorerMsg::CloseAllPersonTabs, cx);
                    }))
                    .child("Close All")
            )
            .child(ctx_menu_separator(menu_border))
            // ── Pin / Unpin
            .child(
                div().id(("ctx-pin", idx)).px(px(12.0)).py(px(5.0)).text_sm()
                    .text_color(menu_text).cursor_pointer()
                    .hover(move |s| s.bg(menu_text.opacity(0.08)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.explorer.tab_context_menu_idx = None;
                        this.explorer.tab_context_menu_pos = None;
                        if is_pinned {
                            this.handle_message(ExplorerMsg::UnpinPersonTab(idx), cx);
                        } else {
                            this.handle_message(ExplorerMsg::PinPersonTab(idx), cx);
                        }
                    }))
                    .child(pin_label)
            )
            .into_any_element();

        Some(el)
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

// ─── Context menu helpers (no cx needed — pure layout) ───────────────────────

fn ctx_menu_separator(color: gpui::Hsla) -> impl gpui::IntoElement {
    div()
        .my(px(2.0))
        .mx(px(4.0))
        .h(px(1.0))
        .bg(color.opacity(0.4))
}
