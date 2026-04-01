use gpui::{Context, IntoElement, prelude::*};

use crate::gui::ui::primitives::{tab, tab_bar};
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_connections(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.conn.hub_mode {
            self.render_connections_hub(cx).into_any_element()
        } else {
            self.render_connections_pair(cx).into_any_element()
        }
    }

    // -----------------------------------------------------------------------
    // Tab bar shared between both modes
    // -----------------------------------------------------------------------

    pub(super) fn render_conn_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = i18n::t(self.lang);
        let hub_mode = self.conn.hub_mode;

        tab_bar(&self.theme)
            .child(
                tab(&self.theme, t.conn_relationship, !hub_mode)
                    .id("tab_pair")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.conn.hub_mode = false;
                        cx.notify();
                    })),
            )
            .child(
                tab(&self.theme, t.conn_hub, hub_mode)
                    .id("tab_hub")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.conn.hub_mode = true;
                        cx.notify();
                    })),
            )
    }
}
