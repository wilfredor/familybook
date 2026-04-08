use gpui::{IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_bio_section(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if let Some(bio) = &detail.biography {
            div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(t.biography_tab),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(bio.text.chars().take(800).collect::<String>()),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        }
    }
}
