use gpui::{IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_memories_section(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if !self.explorer.person_memories.is_empty() {
            let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
            let bevel = &theme.tokens.colors.bevel;
            let mut mcol = {
                use crate::gui::theme::apply_raised_bevel_w95;
                let base = div()
                    .p_3()
                    .bg(if is_win95 { bevel.face } else { theme.tokens.colors.bg.panel })
                    .border_color(theme.tokens.colors.border.default)
                    .mb_2()
                    .flex()
                    .flex_col()
                    .gap_1();
                if is_win95 { apply_raised_bevel_w95(base, bevel) } else { base }
            };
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
