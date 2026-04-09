#![allow(dead_code)]
use gpui::{AnyElement, IntoElement, div, prelude::*, px};

use crate::gui::theme::{AppTheme, ThemeMode};
use crate::gui::ui::primitives::{PanelVariant, app_panel, divider};

pub struct WorkspaceLayout {
    pub toolbar: AnyElement,
    pub left_nav: AnyElement,
    pub center: AnyElement,
    pub right_context: Option<AnyElement>,
    pub bottom_panel: Option<AnyElement>,
    pub status_bar: Option<AnyElement>,
}

pub fn render_workspace(theme: &AppTheme, slots: WorkspaceLayout) -> impl IntoElement {
    let left_panel = if theme.mode == ThemeMode::Win95 {
        div()
            .w(px(218.0))
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.tokens.colors.bevel.face)
            .border_r_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .child(slots.left_nav)
            .into_any_element()
    } else {
        app_panel(theme, PanelVariant::Muted)
            .w(px(218.0))
            .h_full()
            .rounded(px(0.0))
            .border_l_0()
            .border_t_0()
            .border_b_0()
            .child(slots.left_nav)
            .into_any_element()
    };

    let center = if theme.mode == ThemeMode::Win95 {
        div()
            .id("workspace-center")
            .flex_col()
            .flex_grow()
            .h_full()
            .overflow_hidden()
            .bg(theme.tokens.colors.bg.surface)
            .child(slots.center)
            .into_any_element()
    } else {
        app_panel(theme, PanelVariant::Default)
            .id("workspace-center")
            .flex_grow()
            .h_full()
            .rounded(px(0.0))
            .border_t_0()
            .border_b_0()
            .border_l_0()
            .border_r_0()
            .child(slots.center)
            .into_any_element()
    };

    let mut main_row = div()
        .id("workspace-main")
        .flex()
        .flex_row()
        .flex_grow()
        .min_h(px(120.0))
        .bg(theme.tokens.colors.bg.app)
        .child(left_panel);

    if theme.mode != ThemeMode::Win95 {
        main_row = main_row.child(divider(theme));
    }
    main_row = main_row.child(center);

    if let Some(right) = slots.right_context {
        let right_panel = if theme.mode == ThemeMode::Win95 {
            div()
                .w(px(268.0))
                .h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .bg(theme.tokens.colors.bevel.face)
                .border_l_1()
                .border_color(theme.tokens.colors.bevel.dark_shadow)
                .child(right)
                .into_any_element()
        } else {
            app_panel(theme, PanelVariant::Muted)
                .w(px(268.0))
                .h_full()
                .rounded(px(0.0))
                .border_t_0()
                .border_b_0()
                .border_r_0()
                .child(right)
                .into_any_element()
        };
        if theme.mode != ThemeMode::Win95 {
            main_row = main_row.child(divider(theme));
        }
        main_row = main_row.child(right_panel);
    }

    let mut body = div().id("workspace-body").flex().flex_col().flex_grow();
    body = body.child(main_row);

    if let Some(bottom) = slots.bottom_panel {
        body = body.child(divider(theme)).child(
            app_panel(theme, PanelVariant::Elevated)
                .id("workspace-bottom")
                .h(px(152.0))
                .rounded(px(0.0))
                .border_l_0()
                .border_r_0()
                .border_b_0()
                .child(bottom),
        );
    }

    if let Some(status) = slots.status_bar {
        let status_bar = if theme.mode == ThemeMode::Win95 {
            div()
                .id("workspace-status")
                .h(px(20.0))
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .px(px(4.0))
                .bg(theme.tokens.colors.bevel.face)
                .border_t_1()
                .border_color(theme.tokens.colors.bevel.dark_shadow)
                .text_size(px(11.0))
                .text_color(theme.tokens.colors.text.primary)
                .child(status)
                .into_any_element()
        } else {
            div()
                .id("workspace-status")
                .h(theme.control_xs())
                .px_2()
                .flex()
                .items_center()
                .bg(theme.tokens.colors.bg.panel_muted)
                .text_size(theme.text_xs())
                .text_color(theme.tokens.colors.text.muted)
                .child(status)
                .into_any_element()
        };
        if theme.mode != ThemeMode::Win95 {
            body = body.child(divider(theme));
        }
        body = body.child(status_bar);
    }

    div()
        .id("workspace-root")
        .size_full()
        .flex()
        .flex_col()
        .bg(theme.tokens.colors.bg.app)
        .child(slots.toolbar)
        .child(body)
}

/// Individual status bar cell with Win95 sunken bevel.
/// Used to create segmented sections in the Win95 status bar.
pub fn status_bar_cell_w95(
    theme: &AppTheme,
    content: impl IntoElement,
    width: Option<f32>,
) -> impl IntoElement {
    use crate::gui::theme::appearance::apply_sunken_bevel_w95;
    let cell = apply_sunken_bevel_w95(div(), &theme.tokens.colors.bevel)
        .h_full()
        .px(px(4.0))
        .flex()
        .items_center()
        .text_size(px(11.0))
        .text_color(theme.tokens.colors.text.primary)
        .child(content.into_any_element());
    if let Some(w) = width {
        cell.w(px(w)).into_any_element()
    } else {
        cell.flex_grow().into_any_element()
    }
}
