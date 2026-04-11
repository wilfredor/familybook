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
            use crate::gui::theme::apply_raised_bevel_w95;
            let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
            let bevel = &theme.tokens.colors.bevel;
            let base = div()
                .p_3()
                .bg(if is_win95 { bevel.face } else { theme.tokens.colors.bg.panel })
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
                );
            let container = if is_win95 { apply_raised_bevel_w95(base, bevel) } else { base };
            container.into_any_element()
        } else {
            div().into_any_element()
        }
    }
}
