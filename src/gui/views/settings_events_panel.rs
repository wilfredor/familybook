use gpui::{IntoElement, SharedString, Window, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_events_panel(
        &self,
        root: &gpui::Entity<Self>,
        window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let section_hit = self.settings_matches_query(query, &[t.section_events]);
        let show_lang = section_hit
            || self.settings_matches_query(
                query,
                &[t.wiki_lang_label, t.events_wiki_lang_desc],
            );
        let show_domain = section_hit
            || self.settings_matches_query(
                query,
                &[t.events_wiki_domain_label, t.events_wiki_domain_desc],
            );

        if !show_lang && !show_domain {
            return None;
        }

        let current_wiki_lang = self.historical.wiki_lang.clone();
        let domain_input = self.settings_events_domain_input.clone();

        // Language pill buttons (same set as on the historical events page).
        let lang_pills = {
            let langs: &[(&str, &str)] = &[
                ("en", "EN"),
                ("es", "ES"),
                ("fr", "FR"),
                ("pt", "PT"),
                ("de", "DE"),
            ];
            let mut row = div().flex().flex_row().gap_1();
            for (lang, label) in langs {
                let lang = *lang;
                let label = *label;
                let is_active = current_wiki_lang == lang;
                row = row.child(
                    div()
                        .id(SharedString::from(format!("events_settings_lang_{lang}")))
                        .px_2()
                        .py_1()
                        .rounded(px(5.0))
                        .text_xs()
                        .cursor_pointer()
                        .border_1()
                        .border_color(if is_active {
                            theme.tokens.colors.border.selected
                        } else {
                            theme.tokens.colors.border.muted
                        })
                        .bg(if is_active {
                            theme.tokens.colors.bg.selected
                        } else {
                            theme.tokens.colors.bg.surface
                        })
                        .text_color(if is_active {
                            theme.tokens.colors.text.primary
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(label)
                        .on_click(window.listener_for(root, move |this, _, _, cx| {
                            this.handle_message(
                                AppMessage::SetEventsWikiLangPersist(lang.to_string()),
                                cx,
                            );
                        })),
                );
            }
            div().flex().justify_end().child(row)
        };

        let save_btn = div().flex().justify_end().child(
            button(
                theme,
                t.events_save_btn,
                ButtonVariant::Primary,
                ControlSize::Sm,
                false,
            )
            .id("events_save_btn")
            .on_click(window.listener_for(root, |this, _, _, cx| {
                this.handle_message(AppMessage::SaveEventsSettings, cx);
            })),
        );

        let mut section = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_section_header(t.section_events));

        if show_lang {
            section = section.child(self.render_settings_row(
                t.wiki_lang_label,
                t.events_wiki_lang_desc,
                lang_pills.into_any_element(),
                show_domain,
            ));
        }

        if show_domain {
            section = section.child(self.render_settings_row_stacked(
                t.events_wiki_domain_label,
                t.events_wiki_domain_desc,
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.render_settings_input_control_full(domain_input))
                    .child(save_btn)
                    .into_any_element(),
                false,
            ));
        } else {
            // Show save button even if domain row is hidden.
            section = section.child(
                div()
                    .flex()
                    .justify_end()
                    .px_3()
                    .py_2()
                    .child(save_btn),
            );
        }

        Some(section.into_any_element())
    }
}
