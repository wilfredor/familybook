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

    pub(crate) fn render_timeline_section(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let entries = &self.explorer.person_timeline;
        if entries.is_empty() {
            return div().into_any_element();
        }

        let c_bg = theme.tokens.colors.bg.panel;
        let c_border = theme.tokens.colors.border.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_accent = theme.tokens.colors.accent.default;
        let c_success = theme.tokens.colors.status.success;
        let c_warn = theme.tokens.colors.status.warning;

        let mut col = div()
            .p_3()
            .bg(c_bg)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_0p5();

        // Header: label + count
        col = col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_1()
                .child(div().text_sm().text_color(c_muted).child(t.timeline_tab))
                .child(
                    div()
                        .text_size(gpui::px(9.0))
                        .text_color(c_dim)
                        .child(format!("{} {}", entries.len(), t.timeline_event_label)),
                ),
        );

        for entry in entries.iter() {
            // Per-type: dot color + label
            let (dot_color, type_label): (gpui::Hsla, &str) = match entry.entry_type.as_str() {
                "person_life" => (c_success, t.event_type_life),
                "person_fact" => (c_accent, t.event_type_fact),
                "family_event" => (c_warn, t.event_type_family),
                "historical_event" => (c_dim, t.event_type_history),
                _ => (c_dim, "—"),
            };

            let mut row = div()
                .flex()
                .flex_row()
                .gap_2()
                .items_start()
                .py_0p5()
                .border_l_2()
                .border_color(dot_color);

            // Year badge
            row = row.child(
                div()
                    .ml_2()
                    .w(gpui::px(36.0))
                    .text_size(gpui::px(9.0))
                    .text_color(c_dim)
                    .child(entry.year_label.clone()),
            );

            // Type chip
            row = row.child(
                div()
                    .w(gpui::px(46.0))
                    .text_size(gpui::px(9.0))
                    .text_color(dot_color)
                    .child(type_label),
            );

            // Title + optional description + optional place
            let mut content = div().flex().flex_col().gap_0p5().flex_1();
            content = content.child(
                div()
                    .text_xs()
                    .text_color(c_primary)
                    .child(entry.title.clone()),
            );
            if let Some(desc) = &entry.description {
                if !desc.trim().is_empty() {
                    content = content.child(
                        div()
                            .text_size(gpui::px(9.0))
                            .text_color(c_secondary)
                            .child(desc.chars().take(120).collect::<String>()),
                    );
                }
            }
            if let Some(place) = &entry.place {
                if !place.trim().is_empty() {
                    content = content.child(
                        div()
                            .text_size(gpui::px(9.0))
                            .text_color(c_dim)
                            .child(format!("📍 {place}")),
                    );
                }
            }
            row = row.child(content);
            col = col.child(row);
        }

        col.into_any_element()
    }

    pub(crate) fn render_notes_section(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if !self.explorer.person_notes.is_empty() {
            let mut ncol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            ncol = ncol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.notes_tab),
            );
            for note in self.explorer.person_notes.iter().take(10) {
                let title = note
                    .subject
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| note.note_key.clone());
                let body = note.text_value.clone().unwrap_or_default();
                let preview: String = body.chars().take(200).collect();
                ncol = ncol.child(
                    div()
                        .py_1()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(title),
                        )
                        .when(!preview.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(preview),
                            )
                        }),
                );
            }
            ncol.into_any_element()
        } else {
            div().into_any_element()
        }
    }

    pub(crate) fn render_sources_section(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if !self.explorer.person_sources.is_empty() {
            let mut scol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            scol = scol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.sources_tab),
            );
            for source in self.explorer.person_sources.iter().take(10) {
                let title = source
                    .title
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| source.source_key.clone());
                scol = scol.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .py_0p5()
                        .child(title),
                );
            }
            scol.into_any_element()
        } else {
            div().into_any_element()
        }
    }

    pub(crate) fn render_memories_section(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if !self.explorer.person_memories.is_empty() {
            let mut mcol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            mcol = mcol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.memories_tab),
            );
            for memory in self.explorer.person_memories.iter().take(10) {
                // Build a meaningful title: prefer explicit title, then description,
                // then text_value. Never fall back to the raw numeric memory_key.
                let title = memory
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.chars().take(80).collect::<String>())
                    .or_else(|| {
                        memory
                            .description
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && !s.starts_with("http"))
                            .map(|s| s.chars().take(80).collect::<String>())
                    })
                    .or_else(|| {
                        memory
                            .text_value
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && !s.starts_with("http"))
                            .map(|s| s.chars().take(80).collect::<String>())
                    })
                    .unwrap_or_else(|| {
                        memory
                            .memory_type
                            .as_deref()
                            .map(|t| format!("({t})"))
                            .unwrap_or_else(|| "(Untitled)".to_string())
                    });
                // Secondary line: only show description/text if not already used as title
                let used_desc_as_title = memory
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_none();
                let desc = if used_desc_as_title {
                    None
                } else {
                    memory
                        .description
                        .clone()
                        .filter(|s| !s.trim().is_empty() && !s.starts_with("http"))
                        .or_else(|| memory.text_value.clone().filter(|s| !s.starts_with("http")))
                };
                mcol = mcol.child(
                    div()
                        .py_0p5()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(title),
                        )
                        .when_some(desc, |d, desc| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(desc),
                            )
                        }),
                );
            }
            mcol.into_any_element()
        } else {
            div().into_any_element()
        }
    }
}
