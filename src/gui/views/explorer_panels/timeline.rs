use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::ExplorerMsg,
};

impl GpuiRoot {
    pub(crate) fn render_timeline_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        if self.explorer.person_detail.is_none() {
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

        let entries = &self.explorer.person_timeline;
        let hist_entries = &self.explorer.person_hist_events;
        let hist_loaded = self.explorer.hist_events_loaded;
        let hist_loading = self.explorer.hist_events_loading;
        let hist_expanded = self.explorer.hist_events_expanded;

        let mut col = div()
            .p_3()
            .bg(c_bg)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_0p5();

        // Section header
        col = col.child(
            div()
                .flex()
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

        // ── Personal / family events (always shown) ──────────────────────────
        for entry in entries.iter() {
            let (dot_color, type_label): (gpui::Hsla, &str) = match entry.entry_type.as_str() {
                "person_life" => (c_success, t.event_type_life),
                "person_fact" => (c_accent, t.event_type_fact),
                "family_event" => (c_warn, t.event_type_family),
                _ => (c_dim, "—"),
            };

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

            col = col.child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .py_0p5()
                    .border_l_2()
                    .border_color(dot_color)
                    .child(div().ml_1().w(gpui::px(12.0))) // indent spacer
                    .child(
                        div()
                            .w(gpui::px(34.0))
                            .text_size(gpui::px(9.0))
                            .text_color(c_dim)
                            .flex_shrink_0()
                            .child(entry.year_label.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::px(46.0))
                            .text_size(gpui::px(9.0))
                            .text_color(dot_color)
                            .flex_shrink_0()
                            .child(type_label),
                    )
                    .child(content),
            );
        }

        // ── Historical events group (on-demand toggle) ────────────────────────
        let toggle_icon = if hist_expanded { "−" } else { "+" };
        let hist_label = if hist_loading {
            "Eventos históricos (cargando…)".to_string()
        } else if hist_loaded {
            if hist_entries.is_empty() {
                "Eventos históricos (sin datos para este periodo)".to_string()
            } else {
                format!("Eventos históricos ({})", hist_entries.len())
            }
        } else {
            "Eventos históricos".to_string()
        };

        col = col.child(
            div()
                .id(gpui::SharedString::from("hist_group_toggle"))
                .flex()
                .items_center()
                .gap_2()
                .py_0p5()
                .pl_1()
                .mt_1()
                .border_l_2()
                .border_color(c_dim)
                .cursor_pointer()
                .hover(|h| h.bg(c_dim.opacity(0.05)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.handle_message(ExplorerMsg::ToggleHistoricalGroup, cx);
                    }),
                )
                .child(
                    div()
                        .w(gpui::px(12.0))
                        .text_size(gpui::px(10.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c_muted)
                        .child(toggle_icon),
                )
                .child(
                    div()
                        .text_size(gpui::px(10.0))
                        .text_color(c_muted)
                        .child(hist_label),
                ),
        );

        // Expanded historical events
        if hist_expanded && hist_loaded && hist_entries.is_empty() {
            col = col.child(
                div()
                    .pl_5()
                    .py_0p5()
                    .text_size(gpui::px(9.0))
                    .text_color(c_dim)
                    .child("Sin eventos históricos registrados para este periodo."),
            );
        } else if hist_expanded && hist_loaded {
            for (g_idx, evt) in hist_entries.iter().enumerate() {
                let mut content = div().flex().flex_col().gap_0p5().flex_1();
                content = content.child(
                    div()
                        .text_xs()
                        .text_color(c_secondary)
                        .child(evt.title.clone()),
                );
                if let Some(desc) = &evt.description {
                    if !desc.trim().is_empty() {
                        content = content.child(
                            div()
                                .text_size(gpui::px(9.0))
                                .text_color(c_muted)
                                .child(desc.chars().take(200).collect::<String>()),
                        );
                    }
                }
                if let Some(scope) = &evt.historical_scope {
                    if !scope.trim().is_empty() {
                        content = content.child(
                            div()
                                .text_size(gpui::px(9.0))
                                .text_color(c_muted)
                                .child(format!("🌍 {scope}")),
                        );
                    }
                }
                col = col.child(
                    div()
                        .id(gpui::SharedString::from(format!("hist_evt_{g_idx}")))
                        .flex()
                        .items_start()
                        .gap_2()
                        .py_0p5()
                        .pl_4()
                        .border_l_2()
                        .border_color(c_muted.opacity(0.3))
                        .child(
                            div()
                                .w(gpui::px(34.0))
                                .text_size(gpui::px(9.0))
                                .text_color(c_muted)
                                .flex_shrink_0()
                                .child(evt.year_label.clone()),
                        )
                        .child(content),
                );
            }
        }

        col.into_any_element()
    }
}
