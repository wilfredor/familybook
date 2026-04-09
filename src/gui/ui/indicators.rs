#![allow(dead_code)]
use gpui::{Div, FontWeight, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_panel_default, apply_panel_elevated, apply_panel_muted,
    appearance::{apply_sunken_bevel_w95, w95_etched_shadows},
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
    if theme.mode == ThemeMode::Win95 {
        let text_color = match variant {
            BadgeVariant::Neutral => theme.tokens.colors.text.primary,
            BadgeVariant::Info    => theme.tokens.colors.status.info,
            BadgeVariant::Success => theme.tokens.colors.status.success,
            BadgeVariant::Warning => theme.tokens.colors.status.warning,
            BadgeVariant::Error   => theme.tokens.colors.status.error,
        };
        return div()
            .h(px(16.0))
            .px(px(2.0))
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(theme.tokens.colors.bevel.face)
            .text_size(px(11.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(text_color)
            .child(label.into());
    }

    let (bg, text) = match variant {
        BadgeVariant::Neutral => (
            theme.tokens.colors.bg.panel_muted,
            theme.tokens.colors.text.secondary,
        ),
        BadgeVariant::Info => (
            theme.color_alpha(theme.tokens.colors.status.info, 0.18),
            theme.tokens.colors.status.info,
        ),
        BadgeVariant::Success => (
            theme.color_alpha(theme.tokens.colors.status.success, 0.18),
            theme.tokens.colors.status.success,
        ),
        BadgeVariant::Warning => (
            theme.color_alpha(theme.tokens.colors.status.warning, 0.18),
            theme.tokens.colors.status.warning,
        ),
        BadgeVariant::Error => (
            theme.color_alpha(theme.tokens.colors.status.error, 0.18),
            theme.tokens.colors.status.error,
        ),
    };

    div()
        .h(theme.control_xs())
        .px_1()
        .rounded(theme.corner(theme.tokens.density.radius.xs))
        .border_1()
        .border_color(bg)
        .bg(bg)
        .text_size(theme.text_xs())
        .text_color(text)
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

pub fn inline_message(
    theme: &AppTheme,
    text: impl Into<SharedString>,
    variant: BadgeVariant,
) -> Div {
    let is_win95 = theme.mode == ThemeMode::Win95;

    if is_win95 {
        let text_color = match variant {
            BadgeVariant::Error | BadgeVariant::Warning => theme.tokens.colors.status.error,
            _ => theme.tokens.colors.text.primary,
        };
        return div()
            .w_full()
            .px(px(4.0))
            .py(px(2.0))
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(theme.tokens.colors.bevel.face)
            .text_size(px(11.0))
            .text_color(text_color)
            .child(text.into());
    }

    let (bg, border, text_color) = match variant {
        BadgeVariant::Neutral => (
            theme.tokens.colors.bg.panel_muted,
            theme.tokens.colors.border.default,
            theme.tokens.colors.text.secondary,
        ),
        BadgeVariant::Info => (
            theme.color_alpha(theme.tokens.colors.status.info, 0.14),
            theme.color_alpha(theme.tokens.colors.status.info, 0.5),
            theme.tokens.colors.status.info,
        ),
        BadgeVariant::Success => (
            theme.color_alpha(theme.tokens.colors.status.success, 0.14),
            theme.color_alpha(theme.tokens.colors.status.success, 0.5),
            theme.tokens.colors.status.success,
        ),
        BadgeVariant::Warning => (
            theme.color_alpha(theme.tokens.colors.status.warning, 0.14),
            theme.color_alpha(theme.tokens.colors.status.warning, 0.5),
            theme.tokens.colors.status.warning,
        ),
        BadgeVariant::Error => (
            theme.color_alpha(theme.tokens.colors.status.error, 0.14),
            theme.color_alpha(theme.tokens.colors.status.error, 0.5),
            theme.tokens.colors.status.error,
        ),
    };

    div()
        .w_full()
        .px_2()
        .py_1()
        .rounded(theme.corner(theme.tokens.density.radius.sm))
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
    if theme.mode == ThemeMode::Win95 {
        div()
            .px(px(4.0))
            .py(px(2.0))
            .bg(theme.tokens.colors.caption.tooltip_bg)
            .border_1()
            .border_color(theme.tokens.colors.text.primary)
            .rounded(px(0.0))
            .text_size(px(11.0))
            .text_color(theme.tokens.colors.caption.tooltip_text)
            .child(text.into())
    } else {
        app_panel(theme, PanelVariant::Elevated)
            .px_2()
            .py_1()
            .text_size(theme.text_xs())
            .text_color(theme.tokens.colors.text.secondary)
            .child(text.into())
    }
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
    let is_win95 = theme.mode == ThemeMode::Win95;
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(16.0))
        .h(px(16.0))
        .px_1()
        .rounded(if is_win95 { px(0.0) } else { px(8.0) })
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

    if theme.mode == ThemeMode::Win95 {
        div()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(4.0))
                    .py(px(2.0))
                    .bg(theme.tokens.colors.bevel.face)
                    .child(header),
            )
            .child(body_el)
    } else {
        div()
            .flex()
            .flex_col()
            .w_full()
            .rounded(theme.corner(theme.tokens.density.radius.md))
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
}

/// Win95 GroupBox control: etched border with title interrupting the top border.
/// In non-Win95 mode, falls back to `section()`.
pub fn group_box(
    theme: &AppTheme,
    title: impl Into<SharedString>,
    body: gpui::AnyElement,
) -> gpui::AnyElement {
    if theme.mode == ThemeMode::Win95 {
        let bevel = &theme.tokens.colors.bevel;
        div()
            .relative()
            .rounded(px(0.0))
            .border_1()
            .border_color(bevel.dark_shadow)
            .shadow(w95_etched_shadows(bevel))
            .bg(bevel.face)
            .pt(px(12.0))
            .px(px(8.0))
            .pb(px(8.0))
            .child(
                div()
                    .absolute()
                    .top(px(-7.0))
                    .left(px(8.0))
                    .px(px(4.0))
                    .bg(bevel.face)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.tokens.colors.text.primary)
                    .child(title.into()),
            )
            .child(body)
            .into_any_element()
    } else {
        section(theme, title, body).into_any_element()
    }
}

/// Win95 segmented progress bar.
/// `percent`: 0.0–1.0, `width`: total width in pixels.
pub fn progress_bar_w95(
    theme: &AppTheme,
    percent: f32,
    width: f32,
) -> impl IntoElement {
    let bevel = &theme.tokens.colors.bevel;
    let chunk_w: f32 = 8.0;
    let chunk_gap: f32 = 2.0;
    let bar_h: f32 = 14.0;
    let inner_w = (width - 4.0).max(0.0);
    let num_chunks = ((inner_w + chunk_gap) / (chunk_w + chunk_gap)).floor() as usize;
    let filled = ((num_chunks as f32) * percent.clamp(0.0, 1.0)) as usize;

    let chunks: Vec<gpui::AnyElement> = (0..num_chunks)
        .map(|i| {
            div()
                .w(px(chunk_w))
                .h_full()
                .rounded(px(0.0))
                .bg(if i < filled {
                    theme.tokens.colors.bg.selected
                } else {
                    bevel.face
                })
                .into_any_element()
        })
        .collect();

    apply_sunken_bevel_w95(div(), bevel)
        .w(px(width))
        .h(px(bar_h))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(chunk_gap))
        .px(px(2.0))
        .bg(bevel.face)
        .children(chunks)
}
