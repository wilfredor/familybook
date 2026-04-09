#![allow(dead_code)]
#![allow(unused_imports)]
use gpui::{AnyElement, Div, FontWeight, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring, apply_text_muted,
    appearance::{apply_raised_bevel_w95, apply_sunken_bevel_w95, apply_win95_focus_rect, w95_raised_shadows, w95_sunken_shadows},
};

// Re-export from sub-modules so callers that import from `primitives` continue to work.
pub use crate::gui::ui::buttons::{
    ButtonVariant, ControlSize, IconButtonVariant, button, icon_button,
};
pub use crate::gui::ui::forms::{
    InputVariant, checkbox, radio, search_input, select_trigger, spin_control_w95, text_input_frame,
    toggle, trackbar_w95,
};
pub use crate::gui::ui::indicators::{
    BadgeVariant, PanelVariant, app_panel, badge, inline_message, section, toast, tooltip,
};

// ---------------------------------------------------------------------------
// Layout / structural primitives
// ---------------------------------------------------------------------------

pub fn divider(theme: &AppTheme) -> AnyElement {
    if theme.mode == ThemeMode::Win95 {
        div()
            .flex_col()
            .w_full()
            .child(
                div()
                    .h(px(1.0))
                    .w_full()
                    .bg(theme.tokens.colors.bevel.dark_shadow),
            )
            .child(
                div()
                    .h(px(1.0))
                    .w_full()
                    .bg(theme.tokens.colors.bevel.white),
            )
            .into_any()
    } else {
        div()
            .h(px(1.0))
            .w_full()
            .bg(theme.tokens.colors.border.muted)
            .into_any()
    }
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
        toolbar = div()
            .h(px(26.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(1.0))
            .px(px(2.0))
            .bg(theme.tokens.colors.bevel.face)
            .border_b_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow);
    }
    toolbar
}

/// Win95 vertical toolbar separator: etched 2-line vertical divider
pub fn toolbar_separator(theme: &AppTheme) -> impl IntoElement {
    div()
        .w(px(6.0))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(2.0))
                .h(px(20.0))
                .flex()
                .flex_row()
                .child(
                    div()
                        .w(px(1.0))
                        .h_full()
                        .bg(theme.tokens.colors.bevel.dark_shadow),
                )
                .child(
                    div()
                        .w(px(1.0))
                        .h_full()
                        .bg(theme.tokens.colors.bevel.white),
                ),
        )
}

pub fn menu(theme: &AppTheme) -> Div {
    if theme.mode == ThemeMode::Win95 {
        apply_raised_bevel_w95(div(), &theme.tokens.colors.bevel)
            .flex_col()
            .bg(theme.tokens.colors.bevel.face)
            .py(px(2.0))
    } else {
        app_panel(theme, PanelVariant::Elevated)
            .p_1()
            .gap_1()
            .bg(theme.tokens.colors.bg.overlay)
    }
}

pub fn menu_item(theme: &AppTheme, label: impl Into<SharedString>) -> Div {
    let item = if theme.mode == ThemeMode::Win95 {
        div()
            .h(px(19.0))
            .px(px(4.0))
            .rounded(px(0.0))
            .text_size(px(11.0))
            .text_color(theme.tokens.colors.text.primary)
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .hover(|this| {
                this.bg(theme.tokens.colors.bg.selected)
                    .text_color(theme.tokens.colors.text.inverse)
            })
    } else {
        div()
            .h(theme.control_sm())
            .px_2()
            .rounded(theme.corner(theme.tokens.density.radius.sm))
            .text_size(theme.text_sm())
            .line_height(theme.line_height_tight())
            .text_color(theme.tokens.colors.text.secondary)
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .hover(|this| {
                this.bg(theme.tokens.colors.bg.hover)
                    .text_color(theme.tokens.colors.text.primary)
            })
    };

    item.child(label.into())
}

/// Win95 menu separator: etched 2px divider inside a 5px high container
pub fn menu_separator(theme: &AppTheme) -> impl IntoElement {
    div()
        .h(px(5.0))
        .w_full()
        .px(px(2.0))
        .flex_col()
        .justify_center()
        .child(divider(theme))
}

pub fn tab(theme: &AppTheme, label: impl Into<SharedString>, active: bool) -> Div {
    if theme.mode == ThemeMode::Win95 {
        let mut base = div()
            .px(px(8.0))
            .h(px(20.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(0.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::NORMAL)
            .cursor_pointer()
            .child(label.into());

        if active {
            base = base
                .bg(theme.tokens.colors.bevel.face)
                .border_t_2()
                .border_l_2()
                .border_r_2()
                .border_color(theme.tokens.colors.bevel.white)
                .mt(px(0.0))
                .text_color(theme.tokens.colors.text.primary);
        } else {
            base = base
                .bg(theme.tokens.colors.bevel.face)
                .border_1()
                .border_color(theme.tokens.colors.bevel.dark_shadow)
                .mt(px(2.0))
                .text_color(theme.tokens.colors.text.primary);
        }
        return base;
    }

    let mut base = div()
        .h(theme.control_sm())
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.corner(theme.tokens.density.radius.sm))
        .border_1()
        .cursor_pointer()
        .text_size(theme.text_sm())
        .line_height(theme.line_height_tight())
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());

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
    if theme.mode == ThemeMode::Win95 {
        return div()
            .h(px(22.0))
            .w_full()
            .px(px(4.0))
            .gap(px(2.0))
            .flex()
            .items_end()
            .bg(theme.tokens.colors.bevel.face)
            .border_b_2()
            .border_color(theme.tokens.colors.bevel.white);
    }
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
    if theme.mode == ThemeMode::Win95 {
        let mut base = div()
            .min_h(px(16.0))
            .w_full()
            .px(px(4.0))
            .py(px(1.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(4.0))
            .rounded(px(0.0))
            .cursor_pointer()
            .text_size(px(11.0))
            .text_color(theme.tokens.colors.text.primary);

        if selected {
            base = base
                .bg(theme.tokens.colors.bg.selected)
                .text_color(theme.tokens.colors.text.inverse);
        }

        if selected_inactive {
            base = base
                .bg(theme.tokens.colors.bevel.face)
                .border_1()
                .border_color(theme.tokens.colors.text.primary);
        }

        if disabled {
            base = base.text_color(theme.tokens.colors.text.disabled);
        }

        return base.focus(|this| apply_win95_focus_rect(this));
    }

    let mut base = div()
        .min_h(theme.control_sm())
        .w_full()
        .px_2()
        .py(px(theme.tokens.density.space.s1))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(theme.corner(theme.tokens.density.radius.sm))
        .border_1()
        .cursor_pointer()
        .border_color(theme.tokens.colors.border.muted.opacity(0.0))
        .text_size(theme.text_sm())
        .line_height(theme.line_height_tight())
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

pub fn scroll_container(theme: &AppTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(theme.tokens.colors.bg.surface)
}
