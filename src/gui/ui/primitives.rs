use gpui::{AnyElement, Div, FontWeight, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring, apply_panel_default, apply_panel_elevated,
    apply_panel_muted, apply_text_muted,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelVariant {
    Default,
    Muted,
    Elevated,
}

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
pub enum InputVariant {
    Default,
    Search,
    Invalid,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Neutral,
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSize {
    Xs,
    Sm,
    Md,
}

fn control_height(theme: &AppTheme, size: ControlSize) -> gpui::Pixels {
    match size {
        ControlSize::Xs => theme.control_xs(),
        ControlSize::Sm => theme.control_sm(),
        ControlSize::Md => theme.control_md(),
    }
}

pub fn app_panel(theme: &AppTheme, variant: PanelVariant) -> Div {
    let base = div().flex().flex_col().overflow_hidden();
    match variant {
        PanelVariant::Default => apply_panel_default(base, theme),
        PanelVariant::Muted => apply_panel_muted(base, theme),
        PanelVariant::Elevated => apply_panel_elevated(base, theme),
    }
}

pub fn section(
    theme: &AppTheme,
    title: impl Into<SharedString>,
    body: AnyElement,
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

pub fn divider(theme: &AppTheme) -> Div {
    div()
        .h(px(1.0))
        .w_full()
        .bg(theme.tokens.colors.border.muted)
}

pub fn toolbar(theme: &AppTheme) -> Div {
    let mut toolbar = div()
        .h(theme.control_md())
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .bg(theme.tokens.colors.bg.panel)
        .border_b_1()
        .border_color(theme.tokens.colors.border.muted);
    
    if theme.mode == ThemeMode::Win95 {
        toolbar = toolbar
            .border_b_2()
            .border_color(theme.tokens.colors.bevel.dark_shadow);
    }
    toolbar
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
        .px_2()
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_size(theme.text_sm())
        .font_weight(FontWeight::MEDIUM);

    if theme.mode == ThemeMode::Win95 {
        base = base
            .rounded(px(0.0))
            .border_2()
            .border_color(theme.tokens.colors.bevel.light_highlight);
    }

    base = match variant {
        ButtonVariant::Primary => {
            let mut btn = base
                .bg(theme.tokens.colors.bg.surface)
                .text_color(theme.tokens.colors.text.primary);
            
            if theme.mode == ThemeMode::Win95 {
                btn = btn
                    .border_color(theme.tokens.colors.bevel.light_highlight)
                    .hover(|this| {
                        this.bg(theme.tokens.colors.bg.hover)
                            .border_color(theme.tokens.colors.bevel.light_highlight)
                    });
            } else {
                btn = btn
                    .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover));
            }
            btn
        }
        ButtonVariant::Secondary => {
            let mut btn = base
                .bg(theme.tokens.colors.bg.surface)
                .text_color(theme.tokens.colors.text.primary);
            
            if theme.mode == ThemeMode::Win95 {
                btn = btn
                    .border_color(theme.tokens.colors.bevel.light_highlight)
                    .hover(|this| {
                        this.bg(theme.tokens.colors.bg.hover)
                            .border_color(theme.tokens.colors.bevel.light_highlight)
                    });
            } else {
                btn = btn
                    .border_color(theme.tokens.colors.border.default)
                    .hover(|this| this.bg(theme.tokens.colors.bg.hover));
            }
            btn
        }
        ButtonVariant::Subtle => base
            .bg(theme.tokens.colors.bg.surface.opacity(0.0))
            .border_color(theme.tokens.colors.border.muted.opacity(0.0))
            .text_color(theme.tokens.colors.text.secondary)
            .hover(|this| this.bg(theme.tokens.colors.bg.hover)),
        ButtonVariant::Danger => base
            .bg(theme.tokens.colors.status.error.opacity(0.15))
            .border_color(theme.tokens.colors.status.error.opacity(0.6))
            .text_color(theme.tokens.colors.status.error)
            .hover(|this| this.bg(theme.tokens.colors.status.error.opacity(0.24))),
        ButtonVariant::Ghost => base
            .bg(theme.tokens.colors.bg.panel.opacity(0.0))
            .border_color(theme.tokens.colors.border.muted.opacity(0.0))
            .text_color(theme.tokens.colors.text.secondary)
            .hover(|this| this.bg(theme.tokens.colors.bg.hover)),
    };

    base = base.focus(|this| apply_control_focus_ring(this, theme));

    if disabled {
        base = base.opacity(theme.tokens.density.opacity.disabled);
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
        .text_size(theme.text_xs());

    if theme.mode == ThemeMode::Win95 {
        base = base
            .rounded(px(0.0))
            .border_2()
            .border_color(theme.tokens.colors.bevel.light_highlight);
    }

    base = match variant {
        IconButtonVariant::Toolbar => base
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.muted)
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
            .bg(theme.tokens.colors.status.error.opacity(0.14))
            .border_color(theme.tokens.colors.status.error.opacity(0.5))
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
        base = base.opacity(theme.tokens.density.opacity.disabled);
    }

    base.child(icon.into())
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
            .border_2()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(theme.tokens.colors.tech.code_bg);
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
                    .bg(theme.tokens.colors.tech.code_bg);
            }
            input
        }
        InputVariant::Invalid => {
            let mut input = base
                .bg(theme.tokens.colors.status.error.opacity(0.06))
                .border_color(theme.tokens.colors.status.error);
            if theme.mode == ThemeMode::Win95 {
                input = input
                    .border_color(theme.tokens.colors.status.error);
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
                    .border_color(theme.tokens.colors.bevel.dark_shadow);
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

pub fn search_input(theme: &AppTheme, body: AnyElement, focused: bool) -> impl IntoElement {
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

pub fn menu(theme: &AppTheme) -> Div {
    app_panel(theme, PanelVariant::Elevated)
        .p_1()
        .gap_1()
        .bg(theme.tokens.colors.bg.overlay)
}

pub fn menu_item(theme: &AppTheme, label: impl Into<SharedString>) -> Div {
    let mut item = div()
        .h(theme.control_sm())
        .px_2()
        .rounded(px(theme.tokens.density.radius.sm))
        .text_size(theme.text_sm())
        .text_color(theme.tokens.colors.text.secondary)
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .hover(|this| {
            this.bg(theme.tokens.colors.bg.hover)
                .text_color(theme.tokens.colors.text.primary)
        });
    
    if theme.mode == ThemeMode::Win95 {
        item = item.rounded(px(0.0));
    }
    
    item.child(label.into())
}

pub fn checkbox(theme: &AppTheme, checked: bool, label: impl Into<SharedString>) -> Div {
    let checkbox_inner = if theme.mode == ThemeMode::Win95 {
        div()
            .h(theme.control_xs())
            .w(theme.control_xs())
            .rounded(px(0.0))
            .border_2()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(if checked {
                theme.tokens.colors.accent.default
            } else {
                theme.tokens.colors.tech.code_bg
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
            .border_2()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(theme.tokens.colors.tech.code_bg)
            .flex()
            .items_center()
            .justify_center()
            .child(if checked {
                div()
                    .h(px(4.0))
                    .w(px(4.0))
                    .rounded_full()
                    .bg(theme.tokens.colors.accent.default)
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

pub fn toggle(theme: &AppTheme, enabled: bool, label: impl Into<SharedString>) -> Div {
    let toggle_inner = if theme.mode == ThemeMode::Win95 {
        div()
            .h(theme.control_xs())
            .w(px(theme.tokens.density.control_height.xs * 1.7))
            .rounded(px(0.0))
            .border_2()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(if enabled {
                theme.tokens.colors.accent.default
            } else {
                theme.tokens.colors.bg.surface
            })
    } else {
        div()
            .h(theme.control_xs())
            .w(px(theme.tokens.density.control_height.xs * 1.7))
            .rounded_full()
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(if enabled {
                theme.tokens.colors.accent.default
            } else {
                theme.tokens.colors.bg.panel_muted
            })
    };
    
    div()
        .h(theme.control_sm())
        .flex()
        .items_center()
        .gap_2()
        .child(toggle_inner)
        .child(
            div()
                .text_size(theme.text_sm())
                .text_color(theme.tokens.colors.text.secondary)
                .child(label.into()),
        )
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

pub fn tooltip(theme: &AppTheme, text: impl Into<SharedString>) -> Div {
    app_panel(theme, PanelVariant::Elevated)
        .px_2()
        .py_1()
        .text_size(theme.text_xs())
        .text_color(theme.tokens.colors.text.secondary)
        .child(text.into())
}

pub fn tab(theme: &AppTheme, label: impl Into<SharedString>, active: bool) -> Div {
    let mut base = div()
        .h(theme.control_sm())
        .px_2()
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .cursor_pointer()
        .text_size(theme.text_sm())
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());
    
    if theme.mode == ThemeMode::Win95 {
        base = base.rounded(px(0.0)).border_2();
    }

    if active {
        base = base
            .bg(theme.tokens.colors.bg.selected)
            .border_color(theme.tokens.colors.border.selected)
            .text_color(theme.tokens.colors.text.primary);
    } else {
        base = base
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.muted)
            .text_color(theme.tokens.colors.text.secondary)
            .hover(|this| this.bg(theme.tokens.colors.bg.hover));
    }

    base.focus(|this| apply_control_focus_ring(this, theme))
}

pub fn tab_bar(theme: &AppTheme) -> Div {
    div()
        .h(theme.control_md())
        .w_full()
        .px_2()
        .gap_1()
        .flex()
        .items_center()
        .bg(theme.tokens.colors.bg.panel_muted)
        .border_b_1()
        .border_color(theme.tokens.colors.border.muted)
}

pub fn list_row(theme: &AppTheme, selected: bool, selected_inactive: bool, disabled: bool) -> Div {
    let mut base = div()
        .min_h(theme.control_sm())
        .w_full()
        .px_2()
        .py_1()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .cursor_pointer()
        .border_color(theme.tokens.colors.border.muted.opacity(0.0))
        .text_size(theme.text_sm())
        .text_color(theme.tokens.colors.text.secondary)
        .hover(|this| {
            this.bg(theme.tokens.colors.tech.list_row_hover)
                .text_color(theme.tokens.colors.text.primary)
        });

    if selected {
        base = base
            .bg(theme.tokens.colors.tech.list_row_selected)
            .border_color(theme.tokens.colors.border.selected)
            .text_color(theme.tokens.colors.text.primary);
    }

    if selected_inactive {
        base = base
            .bg(theme.tokens.colors.bg.selected_inactive)
            .border_color(theme.tokens.colors.border.default)
            .text_color(theme.tokens.colors.text.secondary);
    }

    if disabled {
        base = base.opacity(theme.tokens.density.opacity.disabled);
    }

    base.focus(|this| apply_control_focus_ring(this, theme))
}

pub fn table_row(theme: &AppTheme, selected: bool) -> Div {
    let base = list_row(theme, selected, false, false).rounded(px(0.0));
    base.border_color(theme.tokens.colors.border.muted)
}

pub fn empty_state(
    theme: &AppTheme,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .child(
            div()
                .text_size(theme.text_md())
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.tokens.colors.text.secondary)
                .child(title.into()),
        )
        .child(apply_text_muted(div(), theme).child(body.into()))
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

pub fn scroll_container(theme: &AppTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(theme.tokens.colors.bg.surface)
}

// ========================
// Struct-based Components (Zed-style)
// ========================

use crate::gui::theme::ActiveTheme;

/// Struct-based button component with builder pattern.
/// Renders as a stylized button with theme access via context.
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct AppButton {
    id: gpui::ElementId,
    label: SharedString,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
}

impl AppButton {
    pub fn new(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::Primary,
            size: ControlSize::Md,
            disabled: false,
        }
    }
    
    pub fn variant(mut self, v: ButtonVariant) -> Self {
        self.variant = v;
        self
    }
    
    pub fn size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    
    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }
}

impl gpui::RenderOnce for AppButton {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        let mut base = div()
            .id(self.id.clone())
            .h(control_height(theme, self.size))
            .px_2()
            .rounded(px(theme.tokens.density.radius.sm))
            .border_1()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(theme.text_sm())
            .font_weight(FontWeight::MEDIUM);

        if theme.mode == ThemeMode::Win95 {
            base = base.rounded(px(0.0));
        }

        base = match self.variant {
            ButtonVariant::Primary => base
                .bg(theme.tokens.colors.bg.surface)
                .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                .text_color(theme.tokens.colors.text.primary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover)),
            ButtonVariant::Secondary => base
                .bg(theme.tokens.colors.bg.surface)
                .border_color(theme.tokens.colors.border.default)
                .text_color(theme.tokens.colors.text.primary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover)),
            ButtonVariant::Subtle => base
                .bg(theme.tokens.colors.bg.surface.opacity(0.0))
                .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                .text_color(theme.tokens.colors.text.secondary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover)),
            ButtonVariant::Danger => base
                .bg(theme.tokens.colors.status.error.opacity(0.15))
                .border_color(theme.tokens.colors.status.error.opacity(0.6))
                .text_color(theme.tokens.colors.status.error)
                .hover(|this| this.bg(theme.tokens.colors.status.error.opacity(0.24))),
            ButtonVariant::Ghost => base
                .bg(theme.tokens.colors.bg.panel.opacity(0.0))
                .border_color(theme.tokens.colors.border.muted.opacity(0.0))
                .text_color(theme.tokens.colors.text.secondary)
                .hover(|this| this.bg(theme.tokens.colors.bg.hover)),
        };

        base = base.focus(|this| apply_control_focus_ring(this, theme));

        if self.disabled {
            base = base.opacity(theme.tokens.density.opacity.disabled);
        }

        base.child(self.label)
    }
}

/// Struct-based panel component.
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct AppPanel {
    variant: PanelVariant,
}

impl AppPanel {
    pub fn new(variant: PanelVariant) -> Self {
        Self {
            variant,
        }
    }
    
    pub fn default() -> Self {
        Self::new(PanelVariant::Default)
    }
    
    pub fn elevated() -> Self {
        Self::new(PanelVariant::Elevated)
    }
    
    pub fn muted() -> Self {
        Self::new(PanelVariant::Muted)
    }
}

impl gpui::RenderOnce for AppPanel {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        let base = div().flex().flex_col().overflow_hidden();
        
        let styled = match self.variant {
            PanelVariant::Default => apply_panel_default(base, theme),
            PanelVariant::Muted => apply_panel_muted(base, theme),
            PanelVariant::Elevated => apply_panel_elevated(base, theme),
        };
        
        styled
    }
}

/// Struct-based badge component.
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct AppBadge {
    label: SharedString,
    variant: BadgeVariant,
}

impl AppBadge {
    pub fn new(label: impl Into<SharedString>, variant: BadgeVariant) -> Self {
        Self {
            label: label.into(),
            variant,
        }
    }
}

impl gpui::RenderOnce for AppBadge {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        let (bg, text) = match self.variant {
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

        div()
            .h(theme.control_xs())
            .px_1()
            .rounded(px(theme.tokens.density.radius.xs))
            .border_1()
            .border_color(bg)
            .bg(bg)
            .text_size(theme.text_xs())
            .text_color(text)
            .child(self.label)
    }
}

/// Struct-based divider component.
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct AppDivider;

impl gpui::RenderOnce for AppDivider {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .h(px(1.0))
            .w_full()
            .bg(theme.tokens.colors.border.muted)
    }
}

/// Struct-based section component (panel with title and body).
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct AppSection {
    title: SharedString,
}

impl AppSection {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
        }
    }
}

impl gpui::RenderOnce for AppSection {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        let base = div().flex().flex_col().overflow_hidden();
        
        apply_panel_default(base, theme)
            .p_2()
            .gap_2()
            .child(
                div()
                    .text_size(theme.text_sm())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(self.title),
            )
    }
}
