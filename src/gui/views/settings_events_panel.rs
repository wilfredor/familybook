use gpui::{IntoElement, Window, div, prelude::*, px};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_events_panel(
        &self,
        _root: &gpui::Entity<Self>,
        _window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let t = i18n::t(self.lang);
        let section_hit = self.settings_matches_query(query, &[t.section_events]);
        let show_domain = section_hit
            || self.settings_matches_query(
                query,
                &[t.events_wiki_domain_label, t.events_wiki_domain_desc],
            );

        if !show_domain {
            return None;
        }

        let domain_input = self.settings_events_domain_input.clone();

        let section = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_section_header(t.section_events))
            .child(self.render_settings_row_stacked(
                t.events_wiki_domain_label,
                t.events_wiki_domain_desc,
                div()
                    .w(px(320.0))
                    .child(self.render_settings_input_control_full(domain_input))
                    .into_any_element(),
                false,
            ));

        Some(section.into_any_element())
    }
}

