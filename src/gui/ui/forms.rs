#![allow(dead_code)]
use gpui::{AnyElement, Div, FontWeight, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring,
    appearance::{apply_raised_bevel_w95, apply_sunken_bevel_w95, w95_raised_bevel_wrap, w95_sunken_bevel_wrap, w95_pressed_bevel_wrap},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputVariant {
    Default,
    Search,
    Invalid,
    Disabled,
}

pub fn text_input_frame(
    theme: &AppTheme,
    variant: InputVariant,
    focused: bool,
    disabled: bool,
) -> Div {
    let mut base = div()
        .h(theme.control_sm())
        .px_2()
        .py(px(1.0))
        .rounded(theme.corner(theme.tokens.density.radius.sm))
        .border_1()
        .text_size(theme.text_sm())
        .font_family(theme.tokens.typography.family.ui)
        .line_height(theme.line_height_tight())
        .bg(theme.tokens.colors.bg.surface)
        .border_color(theme.tokens.colors.border.default)
        .text_color(theme.tokens.colors.text.primary);

    if theme.mode == ThemeMode::Win95 {
        base = apply_sunken_bevel_w95(base, &theme.tokens.colors.bevel)
            .h(px(21.0))
            .px(px(4.0))
            .py(px(2.0))
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bg.surface)
            .text_size(px(11.0));
    }

    base = match variant {
        InputVariant::Default => base,
        InputVariant::Search => {
            let mut input = base
                .bg(theme.tokens.colors.bg.surface)
                .border_color(theme.tokens.colors.border.muted);
            if theme.mode == ThemeMode::Win95 {
                input = apply_sunken_bevel_w95(input, &theme.tokens.colors.bevel)
                    .bg(theme.tokens.colors.bg.surface);
            }
            input
        }
        InputVariant::Invalid => {
            let mut input = base
                .bg(theme.tokens.colors.status.error.opacity(0.06))
                .border_color(theme.tokens.colors.status.error);
            if theme.mode == ThemeMode::Win95 {
                // Keep sunken bevel, just use white bg
                input = apply_sunken_bevel_w95(input, &theme.tokens.colors.bevel)
                    .bg(theme.tokens.colors.bg.surface);
            }
            input
        }
        InputVariant::Disabled => {
            let mut input = base
                .bg(theme.tokens.colors.bg.panel_muted)
                .border_color(theme.tokens.colors.border.muted)
                .text_color(theme.tokens.colors.text.disabled);
            if theme.mode == ThemeMode::Win95 {
                input = apply_sunken_bevel_w95(input, &theme.tokens.colors.bevel)
                    .bg(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.text.disabled);
            }
            input
        }
    };

    if focused && theme.mode != ThemeMode::Win95 {
        base = apply_control_focus_ring(base, theme);
    }

    if disabled {
        if theme.mode == ThemeMode::Win95 {
            base = base.text_color(theme.tokens.colors.text.disabled).cursor_default();
        } else {
            base = base.opacity(theme.tokens.density.opacity.disabled).cursor_default();
        }
    }

    base
}

pub fn search_input(theme: &AppTheme, body: AnyElement, focused: bool) -> impl gpui::IntoElement {
    text_input_frame(theme, InputVariant::Search, focused, false)
        .child(div().h_full().w_full().flex().items_center().child(body))
}

pub fn select_trigger(theme: &AppTheme, label: impl Into<SharedString>) -> Div {
    if theme.mode == ThemeMode::Win95 {
        let bevel = &theme.tokens.colors.bevel;
        let label_str: SharedString = label.into();
        div()
            .h(px(21.0))
            .flex()
            .flex_row()
            .child(
                w95_sunken_bevel_wrap(
                    div()
                        .flex_grow()
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .text_size(px(11.0))
                        .text_color(theme.tokens.colors.text.primary)
                        .child(label_str),
                    bevel,
                )
                .flex_grow(),
            )
            .child(
                w95_raised_bevel_wrap(
                    div()
                        .flex()
                        .flex_grow()
                        .items_center()
                        .justify_center()
                        .h_full()
                        .text_size(px(9.0))
                        .text_color(theme.tokens.colors.text.primary)
                        .child("▾"),
                    bevel,
                )
                .w(px(17.0))
                .h_full()
                .flex_shrink_0()
                .cursor_pointer(),
            )
    } else {
        text_input_frame(theme, InputVariant::Default, false, false)
            .flex()
            .items_center()
            .justify_between()
            .child(label.into())
            .child(
                div()
                    .font_family(theme.tokens.typography.family.mono)
                    .text_size(theme.text_xs())
                    .text_color(theme.tokens.colors.text.muted)
                    .child("v"),
            )
    }
}

pub fn checkbox(theme: &AppTheme, checked: bool, disabled: bool, label: impl Into<SharedString>) -> Div {
    let checkbox_inner = if theme.mode == ThemeMode::Win95 {
        let indicator_size = px(13.0);
        let bevel = &theme.tokens.colors.bevel;
        let check_content = if checked {
            let check_color = if disabled {
                theme.tokens.colors.text.disabled
            } else {
                theme.tokens.colors.text.primary
            };
            div()
                .flex()
                .flex_grow()
                .items_center()
                .justify_center()
                .text_color(check_color)
                .text_size(px(9.0))
                .font_weight(FontWeight::NORMAL)
                .child("✓")
        } else {
            div().flex().flex_grow()
        };
        w95_sunken_bevel_wrap(check_content, bevel)
            .h(indicator_size)
            .w(indicator_size)
    } else {
        div()
            .h(theme.control_xs())
            .w(theme.control_xs())
            .rounded(theme.corner(theme.tokens.density.radius.xs))
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(if checked {
                theme.tokens.colors.accent.default
            } else {
                theme.tokens.colors.bg.surface
            })
            .child(if checked { "x" } else { "" })
    };

    div()
        .h(if theme.mode == ThemeMode::Win95 {
            px(21.0)
        } else {
            theme.control_sm()
        })
        .flex()
        .items_center()
        .gap_2()
        .child(checkbox_inner)
        .child(
            div()
                .text_size(if theme.mode == ThemeMode::Win95 {
                    px(11.0)
                } else {
                    theme.text_sm()
                })
                .text_color(if disabled && theme.mode == ThemeMode::Win95 {
                    theme.tokens.colors.text.disabled
                } else if theme.mode == ThemeMode::Win95 {
                    theme.tokens.colors.text.primary
                } else {
                    theme.tokens.colors.text.secondary
                })
                .child(label.into()),
        )
}

pub fn radio(theme: &AppTheme, checked: bool, label: impl Into<SharedString>) -> Div {
    let radio_inner = if theme.mode == ThemeMode::Win95 {
        // Use box-shadow approach (apply_sunken_bevel_w95) so rounded_full
        // applies to a single div — nested-div approach makes inner layers square.
        let radio_size = px(13.0);
        let bevel = &theme.tokens.colors.bevel;
        let dot: gpui::AnyElement = if checked {
            div()
                .h(px(5.0))
                .w(px(5.0))
                .rounded_full()
                .bg(theme.tokens.colors.text.primary)
                .into_any_element()
        } else {
            div().into_any_element()
        };
        apply_sunken_bevel_w95(
            div()
                .h(radio_size)
                .w(radio_size)
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bevel.white)
                .child(dot),
            bevel,
        )
        .rounded_full()
    } else {
        div()
            .h(theme.control_xs())
            .w(theme.control_xs())
            .rounded_full()
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(theme.tokens.colors.bg.surface)
            .child(if checked { "•" } else { "" })
    };

    div()
        .h(theme.control_sm())
        .flex()
        .items_center()
        .gap_2()
        .child(radio_inner)
        .child(
            div()
                .text_size(theme.text_sm())
                .text_color(theme.tokens.colors.text.secondary)
                .child(label.into()),
        )
}

pub fn toggle(theme: &AppTheme, enabled: bool, label: Option<SharedString>) -> Div {
    let control = if theme.mode == ThemeMode::Win95 {
        let bevel = &theme.tokens.colors.bevel;
        if enabled {
            w95_pressed_bevel_wrap(
                div()
                    .flex()
                    .flex_grow()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .text_size(px(9.0))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.tokens.colors.text.primary)
                    .child("ON"),
                bevel,
            )
            .w(px(40.0))
            .h(px(23.0))
        } else {
            w95_raised_bevel_wrap(
                div()
                    .flex()
                    .flex_grow()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .text_size(px(9.0))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.tokens.colors.text.primary)
                    .child("OFF"),
                bevel,
            )
            .w(px(40.0))
            .h(px(23.0))
        }
    } else {
        let track_bg = if enabled {
            theme.tokens.colors.accent.default.opacity(0.28)
        } else {
            theme.tokens.colors.bg.panel_muted
        };
        let track_border = if enabled {
            theme.tokens.colors.accent.default.opacity(0.55)
        } else {
            theme.tokens.colors.border.default
        };
        let thumb_opacity = if enabled { 1.0 } else { 0.55 };

        div()
            .w(px(30.0))
            .h(px(18.0))
            .p(px(1.0))
            .rounded_full()
            .border_1()
            .border_color(track_border)
            .bg(track_bg)
            .flex()
            .items_center()
            .justify_between()
            .when(enabled, |this| this.justify_end())
            .when(!enabled, |this| this.justify_start())
            .child(
                div()
                    .w(px(14.0))
                    .h(px(14.0))
                    .rounded_full()
                    .bg(theme.tokens.colors.text.primary)
                    .opacity(thumb_opacity),
            )
    };

    div()
        .h(theme.control_sm())
        .flex()
        .items_center()
        .gap_2()
        .child(control)
        .when_some(label, |this, label| {
            this.child(
                div()
                    .text_size(theme.text_sm())
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(label),
            )
        })
}

/// Win95 Spin/UpDown control — two stacked arrow buttons attached to the right of an edit.
/// Width: 16px (SM_CXVSCROLL). Height: 21px to match edit control.
pub fn spin_control_w95(theme: &AppTheme) -> impl IntoElement {
    let bevel = &theme.tokens.colors.bevel;
    div()
        .w(px(16.0))
        .h(px(21.0))
        .flex()
        .flex_col()
        .child(
            apply_raised_bevel_w95(div(), bevel)
                .w(px(16.0))
                .h(px(10.0))
                .rounded(px(0.0))
                .bg(bevel.face)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(7.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme.tokens.colors.text.primary)
                .cursor_pointer()
                .child("▲"),
        )
        .child(
            apply_raised_bevel_w95(div(), bevel)
                .w(px(16.0))
                .h(px(11.0))
                .rounded(px(0.0))
                .bg(bevel.face)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(7.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme.tokens.colors.text.primary)
                .cursor_pointer()
                .child("▼"),
        )
}

/// Win95 horizontal trackbar (slider).
/// `value`: 0.0–1.0. `width`: total control width in pixels.
/// Total control height is 31px (23px thumb + 8px for tick area below).
pub fn trackbar_w95(theme: &AppTheme, value: f32, width: f32) -> impl IntoElement {
    let bevel = &theme.tokens.colors.bevel;
    let track_h: f32 = 4.0;
    let thumb_w: f32 = 11.0;
    let thumb_h: f32 = 23.0;
    let control_h: f32 = thumb_h + 8.0; // 31px total
    let usable_w = (width - thumb_w).max(0.0);
    let thumb_offset = usable_w * value.clamp(0.0, 1.0);
    let track_y = (control_h - track_h) / 2.0;

    div()
        .w(px(width))
        .h(px(control_h))
        .bg(bevel.face)
        .relative()
        // Sunken track centered vertically
        .child(
            apply_sunken_bevel_w95(div(), bevel)
                .absolute()
                .top(px(track_y))
                .left(px(0.0))
                .w(px(width))
                .h(px(track_h))
                .bg(bevel.face),
        )
        // Raised thumb
        .child(
            apply_raised_bevel_w95(div(), bevel)
                .absolute()
                .top(px(0.0))
                .left(px(thumb_offset))
                .w(px(thumb_w))
                .h(px(thumb_h))
                .rounded(px(0.0))
                .bg(bevel.face)
                .cursor_pointer(),
        )
}
