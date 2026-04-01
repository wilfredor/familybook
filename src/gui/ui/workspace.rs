#![allow(dead_code)]
use gpui::{AnyElement, IntoElement, div, prelude::*, px};

use crate::gui::theme::AppTheme;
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
    let mut main_row = div()
        .id("workspace-main")
        .flex()
        .flex_row()
        .flex_grow()
        .min_h(px(120.0))
        .bg(theme.tokens.colors.bg.app)
        .child(
            app_panel(theme, PanelVariant::Muted)
                .w(px(218.0))
                .h_full()
                .rounded(px(0.0))
                .border_l_0()
                .border_t_0()
                .border_b_0()
                .child(slots.left_nav),
        )
        .child(divider(theme))
        .child(
            app_panel(theme, PanelVariant::Default)
                .id("workspace-center")
                .flex_grow()
                .h_full()
                .rounded(px(0.0))
                .border_t_0()
                .border_b_0()
                .border_l_0()
                .border_r_0()
                .child(slots.center),
        );

    if let Some(right) = slots.right_context {
        main_row = main_row.child(divider(theme)).child(
            app_panel(theme, PanelVariant::Muted)
                .w(px(268.0))
                .h_full()
                .rounded(px(0.0))
                .border_t_0()
                .border_b_0()
                .border_r_0()
                .child(right),
        );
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
        body = body.child(divider(theme)).child(
            div()
                .id("workspace-status")
                .h(theme.control_xs())
                .px_2()
                .flex()
                .items_center()
                .bg(theme.tokens.colors.bg.panel_muted)
                .text_size(theme.text_xs())
                .text_color(theme.tokens.colors.text.muted)
                .child(status),
        );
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
