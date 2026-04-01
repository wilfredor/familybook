use gpui::{IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_bio_section(&self, detail: &familybook::db::person_detail::PersonDetail) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if let Some(bio) = &detail.biography {        div()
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
    if !self.explorer.person_timeline.is_empty() {        let mut tcol = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();
        tcol = tcol.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.timeline_tab),
        );
        for entry in self.explorer.person_timeline.iter().take(20) {
            let badge_color = if entry.entry_type == "historical_event" {
                theme.tokens.colors.accent.default
            } else {
                theme.tokens.colors.status.success
            };
            tcol = tcol.child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .text_xs()
                    .py_0p5()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.disabled)
                            .w(gpui::px(40.0))
                            .child(entry.year_label.clone()),
                    )
                    .child(div().text_color(badge_color).w(gpui::px(60.0)).child(
                        if entry.entry_type == "historical_event" {
                            "Historical"
                        } else {
                            "Personal"
                        },
                    ))
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .flex_1()
                            .child(entry.title.clone()),
                    ),
            );
        }
        tcol.into_any_element()
    } else {
        div().into_any_element()
    }
    }

    pub(crate) fn render_notes_section(&self) -> gpui::AnyElement {
            let theme = &self.theme;
            let t = i18n::t(self.lang);
    if !self.explorer.person_notes.is_empty() {        let mut ncol = div()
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
    if !self.explorer.person_sources.is_empty() {        let mut scol = div()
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
    if !self.explorer.person_memories.is_empty() {        let mut mcol = div()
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
