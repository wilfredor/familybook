#![allow(dead_code)]
#![allow(unused_imports)]
use gpui::{Div, FontWeight, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::gui::theme::{
    AppTheme, ThemeMode, apply_control_focus_ring, apply_text_muted,
    appearance::{w95_raised_shadows, w95_sunken_shadows},
};

// Re-export from sub-modules so callers that import from `primitives` continue to work.
pub use crate::gui::ui::buttons::{
    ButtonVariant, ControlSize, IconButtonVariant, button, icon_button,
};
pub use crate::gui::ui::forms::{
    InputVariant, checkbox, radio, search_input, select_trigger, text_input_frame, toggle,
};
pub use crate::gui::ui::indicators::{
    BadgeVariant, PanelVariant, app_panel, badge, inline_message, section, toast, tooltip,
};

// ---------------------------------------------------------------------------
// Layout / structural primitives
// ---------------------------------------------------------------------------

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
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .bg(theme.tokens.colors.bevel.face);
    }
    toolbar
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
        .line_height(theme.line_height_tight())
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

pub fn tab(theme: &AppTheme, label: impl Into<SharedString>, active: bool) -> Div {
    let mut base = div()
        .h(theme.control_sm())
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme.tokens.density.radius.sm))
        .border_1()
        .cursor_pointer()
        .text_size(theme.text_sm())
        .line_height(theme.line_height_tight())
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());

    if theme.mode == ThemeMode::Win95 {
        base = base
            .rounded(px(0.0))
            .border_1()
            .m(px(1.0))
            .shadow(if active {
                w95_sunken_shadows(&theme.tokens.colors.bevel)
            } else {
                w95_raised_shadows(&theme.tokens.colors.bevel)
            });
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
        .py(px(theme.tokens.density.space.s1))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(px(theme.tokens.density.radius.sm))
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

    let is_win95 = theme.mode == ThemeMode::Win95;

    if selected {
        base = base
            .bg(theme.tokens.colors.tech.list_row_selected)
            .border_color(theme.tokens.colors.border.selected)
            .text_color(if is_win95 {
                theme.tokens.colors.text.inverse
            } else {
                theme.tokens.colors.text.primary
            });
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
