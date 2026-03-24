use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

use crate::gui::GpuiRoot;

impl GpuiRoot {
    pub(crate) fn render_info(&self, _cx: &mut Context<Self>) -> impl IntoElement {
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
                                .text_color(rgb(0x828997))
                                .w(px(200.0))
                                .child(table_label(table.as_str())),
                        )
                        .child(div().text_color(rgb(0xABB2BF)).child(count.to_string())),
                );
            }
            count_col.into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(rgb(0x5C6370))
                .child("Cargando estadísticas...")
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x282C34))
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_sm()
                    .text_color(rgb(0xABB2BF))
                    .child("Acerca de FamilyBook"),
            )
            .child(
                div()
                    .id("info-scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .flex()
                    .flex_col()
                    .px_3()
                    .pb_3()
                    .gap_2()
                    .child(
                        div()
                            .p_3()
                            .bg(rgb(0x21252B))
                            .border_1()
                            .border_color(rgb(0x3E4451))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x9DA5B4))
                                    .child("FamilyBook \u{2014} aplicación nativa de genealogía"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x828997))
                                    .child(format!("Personas en memoria: {person_count}")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x828997))
                                    .child(format!("Base de datos: {}", self.db_path.display())),
                            ),
                    )
                    .child(
                        div()
                            .p_3()
                            .bg(rgb(0x21252B))
                            .border_1()
                            .border_color(rgb(0x3E4451))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x9DA5B4))
                                    .child("Conteos por tabla"),
                            )
                            .child(counts_section),
                    ),
            ) // close scrollable div
    }
}
