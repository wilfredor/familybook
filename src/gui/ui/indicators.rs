#![allow(dead_code)]
use gpui::{Div, FontWeight, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_panel_default, apply_panel_elevated, apply_panel_muted,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelVariant {
    Default,
    Muted,
    Elevated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Neutral,
    Info,
    Success,
    Warning,
    Error,
}

pub fn app_panel(theme: &AppTheme, variant: PanelVariant) -> Div {
    let base = div().flex().flex_col().overflow_hidden();
    match variant {
        PanelVariant::Default => apply_panel_default(base, theme),
        PanelVariant::Muted => apply_panel_muted(base, theme),
        PanelVariant::Elevated => apply_panel_elevated(base, theme),
    }
}

pub fn badge(theme: &AppTheme, label: impl Into<SharedString>, variant: BadgeVariant) -> Div {
    let (bg, text) = match variant {
        BadgeVariant::Neutral => (
            theme.tokens.colors.bg.panel_muted,
            theme.tokens.colors.text.secondary,
        ),
        BadgeVariant::Info => (
            theme.tokens.colors.status.info.opacity(0.18),
            theme.tokens.colors.status.info,
        ),
        BadgeVariant::Success => (
            theme.tokens.colors.status.success.opacity(0.18),
            theme.tokens.colors.status.success,
        ),
        BadgeVariant::Warning => (
            theme.tokens.colors.status.warning.opacity(0.18),
            theme.tokens.colors.status.warning,
        ),
        BadgeVariant::Error => (
            theme.tokens.colors.status.error.opacity(0.18),
            theme.tokens.colors.status.error,
        ),
    };

    let mut badge = div()
        .h(theme.control_xs())
        .px_1()
        .rounded(px(theme.tokens.density.radius.xs))
        .border_1()
        .border_color(bg)
        .bg(bg)
        .text_size(theme.text_xs())
        .text_color(text)
        .font_weight(FontWeight::MEDIUM);

    if theme.mode == ThemeMode::Win95 {
        badge = badge.rounded(px(0.0));
    }

    badge.child(label.into())
}

pub fn inline_message(
    theme: &AppTheme,
    text: impl Into<SharedString>,
    variant: BadgeVariant,
) -> Div {
    let (bg, border, text_color) = match variant {
        BadgeVariant::Neutral => (
            theme.tokens.colors.bg.panel_muted,
            theme.tokens.colors.border.default,
            theme.tokens.colors.text.secondary,
        ),
        BadgeVariant::Info => (
            theme.tokens.colors.status.info.opacity(0.14),
            theme.tokens.colors.status.info.opacity(0.5),
            theme.tokens.colors.status.info,
        ),
        BadgeVariant::Success => (
            theme.tokens.colors.status.success.opacity(0.14),
            theme.tokens.colors.status.success.opacity(0.5),
            theme.tokens.colors.status.success,
        ),
        BadgeVariant::Warning => (
            theme.tokens.colors.status.warning.opacity(0.14),
            theme.tokens.colors.status.warning.opacity(0.5),
            theme.tokens.colors.status.warning,
        ),
        BadgeVariant::Error => (
            theme.tokens.colors.status.error.opacity(0.14),
            theme.tokens.colors.status.error.opacity(0.5),
            theme.tokens.colors.status.error,
        ),
    };

    div()
        .w_full()
        .px_2()
        .py_1()
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(theme.text_sm())
        .text_color(text_color)
        .child(text.into())
}

pub fn toast(theme: &AppTheme, message: impl Into<SharedString>, variant: BadgeVariant) -> Div {
    inline_message(theme, message, variant)
}

pub fn tooltip(theme: &AppTheme, text: impl Into<SharedString>) -> Div {
    app_panel(theme, PanelVariant::Elevated)
        .px_2()
        .py_1()
        .text_size(theme.text_xs())
        .text_color(theme.tokens.colors.text.secondary)
        .child(text.into())
}

pub fn section(
    theme: &AppTheme,
    title: impl Into<SharedString>,
    body: gpui::AnyElement,
) -> impl IntoElement {
    app_panel(theme, PanelVariant::Default)
        .p_2()
        .gap_2()
        .child(
            div()
                .text_size(theme.text_sm())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.tokens.colors.text.secondary)
                .child(title.into()),
        )
        .child(body)
}
