#![allow(dead_code)]
use gpui::{Div, FontWeight, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring,
    appearance::w95_raised_shadows,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Subtle,
    Danger,
    Ghost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconButtonVariant {
    Toolbar,
    Ghost,
    Selected,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSize {
    Xs,
    Sm,
    Md,
}

pub(crate) fn control_height(theme: &AppTheme, size: ControlSize) -> gpui::Pixels {
    match size {
        ControlSize::Xs => theme.control_xs(),
        ControlSize::Sm => theme.control_sm(),
        ControlSize::Md => theme.control_md(),
    }
}

pub(crate) fn control_padding_x(theme: &AppTheme, size: ControlSize) -> gpui::Pixels {
    match size {
        ControlSize::Xs => px(theme.tokens.density.space.s1),
        ControlSize::Sm => px(theme.tokens.density.space.s2),
        ControlSize::Md => px(theme.tokens.density.space.s3),
    }
}

pub(crate) fn control_text_size(theme: &AppTheme, size: ControlSize) -> gpui::Pixels {
    match size {
        ControlSize::Xs => theme.text_xs(),
        ControlSize::Sm | ControlSize::Md => theme.text_sm(),
    }
}

pub fn button(
    theme: &AppTheme,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
) -> Div {
    let mut base = div()
        .h(control_height(theme, size))
        .px(control_padding_x(theme, size))
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .cursor_pointer()
        .text_size(control_text_size(theme, size))
        .line_height(theme.line_height_tight())
        .font_weight(FontWeight::MEDIUM);

    if theme.mode == ThemeMode::Win95 {
        base = base
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.face)
            .m(px(2.0))
            .shadow(w95_raised_shadows(&theme.tokens.colors.bevel));
    }

    base = match variant {
        ButtonVariant::Primary => {
            if theme.mode == ThemeMode::Win95 {
                base.bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.text.primary)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover))
            } else {
                base.bg(theme.tokens.colors.accent.default.opacity(0.16))
                    .border_color(theme.tokens.colors.accent.default.opacity(0.42))
                    .text_color(theme.tokens.colors.text.primary)
                    .hover(|this| this.bg(theme.tokens.colors.accent.default.opacity(0.24)))
            }
        }
        ButtonVariant::Secondary => {
            let mut btn = base
                .bg(theme.tokens.colors.bg.surface)
                .text_color(theme.tokens.colors.text.primary);

            if theme.mode == ThemeMode::Win95 {
                btn = btn
                    .bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover));
            } else {
                btn = btn
                    .border_color(theme.tokens.colors.border.default)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover));
            }
            btn
        }
        ButtonVariant::Subtle => {
            if theme.mode == ThemeMode::Win95 {
                base.bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.text.primary)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover))
            } else {
                base.bg(theme.tokens.colors.bg.surface.opacity(0.0))
                    .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                    .text_color(theme.tokens.colors.text.secondary)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover))
            }
        }
        ButtonVariant::Danger => {
            if theme.mode == ThemeMode::Win95 {
                base.bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.status.error)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover))
            } else {
                base.bg(theme.tokens.colors.status.error.opacity(0.15))
                    .border_color(theme.tokens.colors.status.error.opacity(0.6))
                    .text_color(theme.tokens.colors.status.error)
                    .hover(|this| this.bg(theme.tokens.colors.status.error.opacity(0.24)))
            }
        }
        ButtonVariant::Ghost => {
            if theme.mode == ThemeMode::Win95 {
                base.bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.text.primary)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover))
            } else {
                base.bg(theme.tokens.colors.bg.panel.opacity(0.0))
                    .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                    .text_color(theme.tokens.colors.text.secondary)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover))
            }
        }
    };

    base = base.focus(|this| apply_control_focus_ring(this, theme));

    if disabled {
        base = base
            .opacity(theme.tokens.density.opacity.disabled)
            .cursor_default();
    }

    base.child(label.into())
}

pub fn icon_button(
    theme: &AppTheme,
    icon: impl Into<SharedString>,
    variant: IconButtonVariant,
    size: ControlSize,
    selected: bool,
    disabled: bool,
) -> Div {
    let icon_size = match size {
        ControlSize::Xs => px(theme.tokens.density.icon.xs),
        ControlSize::Sm => px(theme.tokens.density.icon.sm),
        ControlSize::Md => px(theme.tokens.density.icon.md),
    };

    let mut base = div()
        .h(control_height(theme, size))
        .w(control_height(theme, size))
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .font_family(theme.tokens.typography.family.mono)
        .text_size(icon_size)
        .line_height(theme.line_height_tight());

    if theme.mode == ThemeMode::Win95 {
        base = base
            .rounded(px(0.0))
            .border_1()
            .border_color(theme.tokens.colors.bevel.face)
            .m(px(2.0))
            .shadow(w95_raised_shadows(&theme.tokens.colors.bevel));
    }

    base = match variant {
        IconButtonVariant::Toolbar => {
            let mut btn = base
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                .text_color(theme.tokens.colors.text.secondary);
            if theme.mode == ThemeMode::Win95 {
                btn = btn
                    .bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.text.primary);
            }
            btn
        }
        IconButtonVariant::Ghost => {
            if theme.mode == ThemeMode::Win95 {
                base.bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.text.primary)
            } else {
                base.bg(theme.tokens.colors.bg.surface.opacity(0.0))
                    .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                    .text_color(theme.tokens.colors.text.secondary)
            }
        }
        IconButtonVariant::Selected => base
            .bg(theme.tokens.colors.bg.selected)
            .border_color(theme.tokens.colors.border.selected)
            .text_color(theme.tokens.colors.text.accent),
        IconButtonVariant::Danger => {
            if theme.mode == ThemeMode::Win95 {
                base.bg(theme.tokens.colors.bevel.face)
                    .border_color(theme.tokens.colors.bevel.face)
                    .text_color(theme.tokens.colors.status.error)
            } else {
                base.bg(theme.tokens.colors.status.error.opacity(0.14))
                    .border_color(theme.tokens.colors.status.error.opacity(0.5))
                    .text_color(theme.tokens.colors.status.error)
            }
        }
    };

    if selected {
        base = base
            .bg(theme.tokens.colors.bg.selected)
            .border_color(theme.tokens.colors.border.selected)
            .text_color(theme.tokens.colors.text.accent);
    }

    base = base.hover(|this| this.bg(theme.tokens.colors.bg.hover));
    base = base.focus(|this| apply_control_focus_ring(this, theme));

    if disabled {
        base = base
            .opacity(theme.tokens.density.opacity.disabled)
            .cursor_default();
    }

    base.child(icon.into())
}
