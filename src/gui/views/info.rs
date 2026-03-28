use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::GpuiRoot;

impl GpuiRoot {
    pub(crate) fn render_info(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let person_count = self.person_lookup.len();
        let counts_section: gpui::AnyElement = if let Some(status) = &self.db_status {
            fn table_label(table: &str) -> String {
                match table {
                    "persons" => "Personas",
                    "relationships" => "Relaciones",
                    "person_notes" => "Notas de personas",
                    "person_sources" => "Fuentes de personas",
                    "person_memories" => "Memorias de personas",
                    "media_items" => "Archivos multimedia",
                    "sync_runs" => "Ejecuciones de sincronización",
                    "sync_queue" => "Cola de sincronización",
                    other => other,
                }
                .to_string()
            }
            let mut count_col = div().flex().flex_col().gap_1();
            let mut sorted: Vec<_> = status.counts.iter().collect();
            sorted.sort_by_key(|(k, _)| k.as_str());
            for (table, count) in sorted {
                count_col = count_col.child(
                    div()
                        .flex()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .text_color(theme.tokens.colors.text.muted)
                                .w(px(200.0))
                                .child(table_label(table.as_str())),
                        )
                        .child(
                            div()
                                .text_color(theme.tokens.colors.text.primary)
                                .child(count.to_string()),
                        ),
                );
            }
            count_col.into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Cargando estadísticas...")
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child("Acerca de FamilyBook"),
            )
            .child(
                div()
                    .id("info-scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .scrollbar_width(gpui::px(12.0))
                    .flex()
                    .flex_col()
                    .px_3()
                    .pb_3()
                    .gap_2()
                    .child(
                        div()
                            .p_3()
                            .bg(theme.tokens.colors.bg.panel)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("FamilyBook \u{2014} aplicación nativa de genealogía"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("Personas en memoria: {person_count}")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("Base de datos: {}", self.db_path.display())),
                            ),
                    )
                    .child(
                        div()
                            .p_3()
                            .bg(theme.tokens.colors.bg.panel)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("Conteos por tabla"),
                            )
                            .child(counts_section),
                    ),
            ) // close scrollable div
    }
}
