#![allow(dead_code)]
use gpui::{AnyElement, Div, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring,
    appearance::{w95_raised_shadows, w95_sunken_shadows},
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
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .text_size(theme.text_sm())
        .font_family(theme.tokens.typography.family.ui)
        .line_height(theme.line_height_tight())
        .bg(theme.tokens.colors.bg.surface)
        .border_color(theme.tokens.colors.border.default)
        .text_color(theme.tokens.colors.text.primary);

    if theme.mode == ThemeMode::Win95 {
        base = base
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(theme.tokens.colors.bevel.white)
            .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel));
    }

    base = match variant {
        InputVariant::Default => base,
        InputVariant::Search => {
            let mut input = base
                .bg(theme.tokens.colors.bg.surface)
                .border_color(theme.tokens.colors.border.muted);
            if theme.mode == ThemeMode::Win95 {
                input = input
                    .border_color(theme.tokens.colors.bevel.dark_shadow)
                    .bg(theme.tokens.colors.bevel.white)
                    .shadow_none()
                    .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel));
            }
            input
        }
        InputVariant::Invalid => {
            let mut input = base
                .bg(theme.tokens.colors.status.error.opacity(0.06))
                .border_color(theme.tokens.colors.status.error);
            if theme.mode == ThemeMode::Win95 {
                input = input
                    .border_color(theme.tokens.colors.status.error)
                    .bg(theme.tokens.colors.bevel.white);
            }
            input
        }
        InputVariant::Disabled => {
            let mut input = base
                .bg(theme.tokens.colors.bg.panel_muted)
                .border_color(theme.tokens.colors.border.muted)
                .text_color(theme.tokens.colors.text.disabled);
            if theme.mode == ThemeMode::Win95 {
                input = input
                    .border_color(theme.tokens.colors.bevel.dark_shadow)
                    .bg(theme.tokens.colors.bevel.face);
            }
            input
        }
    };

    if focused {
        base = apply_control_focus_ring(base, theme);
    }

    if disabled {
        base = base.opacity(theme.tokens.density.opacity.disabled);
    }

    base
}

pub fn search_input(theme: &AppTheme, body: AnyElement, focused: bool) -> impl gpui::IntoElement {
    text_input_frame(theme, InputVariant::Search, focused, false)
        .child(div().h_full().w_full().flex().items_center().child(body))
}

pub fn select_trigger(theme: &AppTheme, label: impl Into<SharedString>) -> Div {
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
                .child(if theme.mode == ThemeMode::Win95 {
                    "▾"
                } else {
                    "v"
                }),
        )
}

pub fn checkbox(theme: &AppTheme, checked: bool, label: impl Into<SharedString>) -> Div {
    let checkbox_inner = if theme.mode == ThemeMode::Win95 {
        div()
            .h(theme.control_xs())
            .w(theme.control_xs())
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel))
            .bg(if checked {
                theme.tokens.colors.bevel.white
            } else {
                theme.tokens.colors.bevel.white
            })
            .flex()
            .items_center()
            .justify_center()
            .child(if checked { "✓" } else { "" })
    } else {
        div()
            .h(theme.control_xs())
            .w(theme.control_xs())
            .rounded(px(theme.tokens.density.radius.xs))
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
        .h(theme.control_sm())
        .flex()
        .items_center()
        .gap_2()
        .child(checkbox_inner)
        .child(
            div()
                .text_size(theme.text_sm())
                .text_color(theme.tokens.colors.text.secondary)
                .child(label.into()),
        )
}

pub fn radio(theme: &AppTheme, checked: bool, label: impl Into<SharedString>) -> Div {
    let radio_inner = if theme.mode == ThemeMode::Win95 {
        div()
            .h(theme.control_xs())
            .w(theme.control_xs())
            .rounded(px(theme.tokens.density.radius.xs))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel))
            .bg(theme.tokens.colors.bevel.white)
            .flex()
            .items_center()
            .justify_center()
            .child(if checked {
                div()
                    .h(px(4.0))
                    .w(px(4.0))
                    .rounded_full()
                    .bg(theme.tokens.colors.text.primary)
            } else {
                div()
            })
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
        div()
            .w(px(30.0))
            .h(px(18.0))
            .p(px(1.0))
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel))
            .bg(theme.tokens.colors.bevel.face)
            .flex()
            .items_center()
            .when(enabled, |this| this.justify_end())
            .when(!enabled, |this| this.justify_start())
            .child(
                div()
                    .w(px(12.0))
                    .h(px(12.0))
                    .rounded(px(0.0))
                    .border_1()
                    .border_color(theme.tokens.colors.bevel.face)
                    .shadow(w95_raised_shadows(&theme.tokens.colors.bevel))
                    .bg(theme.tokens.colors.bevel.face),
            )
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
