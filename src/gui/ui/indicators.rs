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
    let is_win95 = theme.mode == ThemeMode::Win95;

    let (bg, border, text_color) = if is_win95 {
        let status_text = match variant {
            BadgeVariant::Neutral => theme.tokens.colors.text.secondary,
            BadgeVariant::Info => theme.tokens.colors.status.info,
            BadgeVariant::Success => theme.tokens.colors.status.success,
            BadgeVariant::Warning => theme.tokens.colors.status.warning,
            BadgeVariant::Error => theme.tokens.colors.status.error,
        };
        (
            theme.tokens.colors.bevel.face,
            theme.tokens.colors.bevel.dark_shadow,
            status_text,
        )
    } else {
        match variant {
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
        }
    };

    div()
        .w_full()
        .px_2()
        .py_1()
        .rounded(px(if is_win95 { 0.0 } else { theme.tokens.density.radius.sm }))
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

/// A section heading with a horizontal divider beneath.
/// Replaces the `render_settings_section_header` pattern used across views.
pub fn section_header(theme: &AppTheme, label: impl Into<SharedString>) -> impl IntoElement {
    use crate::gui::ui::primitives::divider;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(theme.text_xs())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.tokens.colors.text.muted)
                .child(label.into()),
        )
        .child(divider(theme))
}

/// A count badge — small pill showing a numeric count.
pub fn count_badge(theme: &AppTheme, count: usize) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(18.0))
        .h(px(18.0))
        .px_1()
        .rounded_full()
        .bg(theme.tokens.colors.bg.panel_muted)
        .text_size(theme.text_xs())
        .text_color(theme.tokens.colors.text.secondary)
        .child(SharedString::from(count.to_string()))
}

/// A collapsible panel: header row (clickable to toggle) + optional body.
pub fn collapsible_panel<H, B>(
    theme: &AppTheme,
    header: H,
    body: B,
    expanded: bool,
) -> impl IntoElement
where
    H: IntoElement,
    B: IntoElement,
{
    let body_el = if expanded {
        div().child(body).into_any_element()
    } else {
        div().into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(theme.tokens.density.radius.md))
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py(px(theme.tokens.density.space.s2))
                .bg(theme.tokens.colors.bg.panel)
                .child(header),
        )
        .child(body_el)
}
