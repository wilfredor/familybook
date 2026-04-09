#![allow(dead_code)]
use gpui::{Div, FontWeight, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring,
    appearance::{w95_raised_bevel_wrap, w95_pressed_bevel_wrap, apply_win95_focus_rect},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Subtle,
    Danger,
    Ghost,
    Default, // Primary dialog button: raised + outer black 1px frame (Enter key default)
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
    // Win95 mode: use nested div wrapper for correct 3D bevel
    if theme.mode == ThemeMode::Win95 {
        let bevel = &theme.tokens.colors.bevel;
        let height = control_height(theme, size);
        let font_size = control_text_size(theme, size);
        let text_color = if variant == ButtonVariant::Danger {
            theme.tokens.colors.status.error
        } else {
            theme.tokens.colors.text.primary
        };
        let label_str: SharedString = label.into();

        let button_content = div()
            .flex()
            .flex_grow()
            .items_center()
            .justify_center()
            .h_full()
            .px(px(5.0))
            .text_size(font_size)
            .text_color(text_color)
            .font_weight(FontWeight::NORMAL)
            .child(label_str);

        let min_w = if size == ControlSize::Xs { px(0.0) } else { px(75.0) };

        let mut base = if variant == ButtonVariant::Default {
            // Default button: outer black 1px border wrapping the raised bevel
            div()
                .border_1()
                .border_color(bevel.black)
                .rounded(px(0.0))
                .h(height)
                .min_w(min_w)
                .m(px(2.0))
                .flex()
                .child(
                    w95_raised_bevel_wrap(button_content, bevel)
                        .flex_grow()
                )
        } else {
            w95_raised_bevel_wrap(button_content, bevel)
                .h(height)
                .min_w(min_w)
                .m(px(2.0))
        };

        if disabled {
            base = base.text_color(theme.tokens.colors.text.disabled).cursor_default();
        } else {
            base = base.cursor_pointer();
        }

        return base.focus(|this| apply_win95_focus_rect(this));
    }

    // Modern mode
    let mut base = div()
        .h(control_height(theme, size))
        .px(control_padding_x(theme, size))
        .rounded(theme.corner(theme.tokens.density.radius.sm))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .cursor_pointer()
        .text_size(control_text_size(theme, size))
        .line_height(theme.line_height_tight())
        .font_weight(FontWeight::MEDIUM);

    base = match variant {
        ButtonVariant::Primary | ButtonVariant::Default => {
            base.bg(theme.color_alpha(theme.tokens.colors.accent.default, 0.16))
                .border_color(theme.color_alpha(theme.tokens.colors.accent.default, 0.42))
                .text_color(theme.tokens.colors.text.primary)
                .hover(|this| this.bg(theme.tokens.colors.accent.default.opacity(0.24)))
        }
        ButtonVariant::Secondary => {
            base.bg(theme.tokens.colors.bg.surface)
                .border_color(theme.tokens.colors.border.default)
                .text_color(theme.tokens.colors.text.primary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover))
        }
        ButtonVariant::Subtle => {
            base.bg(theme.tokens.colors.bg.surface.opacity(0.0))
                .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                .text_color(theme.tokens.colors.text.secondary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover))
        }
        ButtonVariant::Danger => {
            base.bg(theme.color_alpha(theme.tokens.colors.status.error, 0.15))
                .border_color(theme.color_alpha(theme.tokens.colors.status.error, 0.6))
                .text_color(theme.tokens.colors.status.error)
                .hover(|this| this.bg(theme.tokens.colors.status.error.opacity(0.24)))
        }
        ButtonVariant::Ghost => {
            base.bg(theme.tokens.colors.bg.panel.opacity(0.0))
                .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                .text_color(theme.tokens.colors.text.secondary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover))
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
    let h = control_height(theme, size);

    // Win95 mode: use nested div wrapper for correct 3D bevel
    if theme.mode == ThemeMode::Win95 {
        let bevel = &theme.tokens.colors.bevel;
        let text_color = if variant == IconButtonVariant::Danger {
            theme.tokens.colors.status.error
        } else {
            theme.tokens.colors.text.primary
        };
        let icon_str: SharedString = icon.into();
        let is_sunken = selected || variant == IconButtonVariant::Selected;

        let icon_content = div()
            .flex()
            .flex_grow()
            .items_center()
            .justify_center()
            .h_full()
            .font_family(theme.tokens.typography.family.mono)
            .text_size(icon_size)
            .text_color(text_color)
            .when(is_sunken, |this| this.pt(px(1.0)).pl(px(1.0)))
            .child(icon_str);

        let mut base = if is_sunken {
            w95_pressed_bevel_wrap(icon_content, bevel).h(h).w(h).m(px(2.0))
        } else {
            w95_raised_bevel_wrap(icon_content, bevel).h(h).w(h).m(px(2.0))
        };

        if disabled {
            base = base.text_color(theme.tokens.colors.text.disabled).cursor_default();
        } else {
            base = base.cursor_pointer();
        }

        return base.focus(|this| apply_win95_focus_rect(this));
    }

    // Modern mode
    let mut base = div()
        .h(h)
        .w(h)
        .rounded(theme.corner(theme.tokens.density.radius.sm))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .font_family(theme.tokens.typography.family.mono)
        .text_size(icon_size)
        .line_height(theme.line_height_tight());

    base = match variant {
        IconButtonVariant::Toolbar => base
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.muted.opacity(0.0))
            .text_color(theme.tokens.colors.text.secondary),
        IconButtonVariant::Ghost => base
            .bg(theme.tokens.colors.bg.surface.opacity(0.0))
            .border_color(theme.tokens.colors.border.muted.opacity(0.0))
            .text_color(theme.tokens.colors.text.secondary),
        IconButtonVariant::Selected => base
            .bg(theme.tokens.colors.bg.selected)
            .border_color(theme.tokens.colors.border.selected)
            .text_color(theme.tokens.colors.text.accent),
        IconButtonVariant::Danger => base
            .bg(theme.color_alpha(theme.tokens.colors.status.error, 0.14))
            .border_color(theme.color_alpha(theme.tokens.colors.status.error, 0.5))
            .text_color(theme.tokens.colors.status.error),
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
