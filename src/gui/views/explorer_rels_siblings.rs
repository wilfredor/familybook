use gpui::{IntoElement, SharedString, div, prelude::*, px};

use crate::gui::{GpuiRoot, i18n, messages::ExplorerMsg};

impl GpuiRoot {
    pub(crate) fn render_rels_siblings_section(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let siblings = &self.explorer.person_siblings;
        if siblings.is_empty() {
            return div().into_any_element();
        }

        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let count = siblings.len();

        let mut col = div().flex().flex_col().gap_1();

        // Header
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.siblings_section),
                )
                .child(
                    div()
                        .px_1()
                        .rounded(theme.corner(3.0))
                        .bg(theme.tokens.colors.bg.hover)
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(format!("{count}")),
                ),
        );

        for (idx, sib) in siblings.iter().take(12).enumerate() {
            let nav_pid = sib.person_id.clone();
            let sib_name = sib
                .name
                .as_deref()
                .filter(|n| !n.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| sib.person_id.clone());
            let lifespan = sib.lifespan.clone().unwrap_or_default();
            let row_id = format!("sibling_row_{idx}");
            let name_id = format!("sibling_name_{idx}");

            col = col.child(
                div()
                    .id(SharedString::from(row_id))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_0p5()
                    .rounded(theme.corner(3.0))
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(
                        div()
                            .id(SharedString::from(name_id))
                            .flex_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.text_color(theme.tokens.colors.accent.hover))
                            .child(sib_name)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    ExplorerMsg::NavigateToPerson(nav_pid.clone()),
                                    cx,
                                );
                            })),
                    )
                    .when(!lifespan.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(lifespan),
                        )
                    }),
            );
        }

        col.into_any_element()
    }
}
