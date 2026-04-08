/// Database statistics panel — DB table row counts, birth-decade chart, DNA table stats.
use gpui::{IntoElement, canvas, div, prelude::*, px};

use crate::gui::GpuiRoot;

impl GpuiRoot {
    /// Birth-decade bar chart section.
    pub(super) fn render_db_chart_section(
        &self,
        t: &'static crate::gui::i18n::Translations,
        c_border: gpui::Hsla,
        c_panel: gpui::Hsla,
        c_muted: gpui::Hsla,
        c_dis: gpui::Hsla,
        c_accent: gpui::Hsla,
    ) -> impl IntoElement {
        let lookup = &self.explorer.person_lookup;
        let decades = super::birth_decades(lookup);
        let max_count = decades.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);

        const CHART_H: f32 = 80.0;
        const PAD_T: f32 = 4.0;
        const BAR_GAP: f32 = 2.0;
        let max_c = max_count as f32;

        let decades_for_canvas: Vec<(i32, usize)> = decades.clone();

        let chart_element: gpui::AnyElement = if decades.is_empty() {
            div()
                .h(px(CHART_H + PAD_T + 4.0))
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_xs().text_color(c_dis).child(t.info_no_births))
                .into_any_element()
        } else {
            let accent_color = c_accent;

            canvas(
                move |_, _, _| {},
                move |bounds, _, window: &mut gpui::Window, _| {
                    let origin_x = f32::from(bounds.origin.x);
                    let origin_y = f32::from(bounds.origin.y);
                    let chart_w = f32::from(bounds.size.width);
                    let n_bars = decades_for_canvas.len().max(1);
                    let bar_w_px = ((chart_w / n_bars as f32) - BAR_GAP).max(4.0);

                    for (i, (_, count)) in decades_for_canvas.iter().enumerate() {
                        let bh = (*count as f32 / max_c) * CHART_H;
                        if bh < 0.5 {
                            continue;
                        }
                        let x = i as f32 * (bar_w_px + BAR_GAP);
                        let y = PAD_T + CHART_H - bh;
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(origin_x + x), px(origin_y + y)),
                                gpui::size(px(bar_w_px), px(bh)),
                            ),
                            accent_color,
                        ));
                    }
                },
            )
            .w_full()
            .h(px(CHART_H + PAD_T + 4.0))
            .into_any_element()
        };

        let label_row: gpui::AnyElement = if !decades.is_empty() {
            let mut row = div().flex().flex_row();
            for (decade, count) in decades.iter() {
                row = row.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .text_center()
                                .child(format!("{}'s", decade)),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(c_dis)
                                .text_center()
                                .child(count.to_string()),
                        ),
                );
            }
            row.into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .mx_3()
            .mt_2()
            .p_2()
            .bg(c_panel)
            .border_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.info_births_chart),
            )
            .child(chart_element)
            .child(label_row)
    }

    /// DB table row-count panel (left column).
    pub(super) fn render_db_stats_panel(
        &self,
        t: &'static crate::gui::i18n::Translations,
        c_border: gpui::Hsla,
        c_panel: gpui::Hsla,
        c_muted: gpui::Hsla,
        c_primary: gpui::Hsla,
        c_dis: gpui::Hsla,
    ) -> impl IntoElement {
        let db_counts: gpui::AnyElement = if let Some(status) = &self.db_status {
            let mut col = div().flex().flex_col().gap_0p5();
            let mut sorted: Vec<_> = status.counts.iter().collect();
            sorted.sort_by_key(|(k, _)| k.as_str());
            for (table, count) in &sorted {
                let label = match table.as_str() {
                    "persons" => t.table_persons,
                    "relationships" => t.table_relationships,
                    "person_notes" => t.table_person_notes,
                    "person_sources" => t.table_person_sources,
                    "person_memories" => t.table_person_memories,
                    "media_items" => t.table_media_items,
                    "sync_runs" => t.table_sync_runs,
                    "sync_queue" => t.table_sync_queue,
                    "dna_segments" => t.table_dna_segments,
                    "dna_raw_snps" => t.table_dna_raw_snps,
                    "dna_matches" => t.table_dna_matches,
                    "dna_snp_annotations" => t.table_dna_snp_annotations,
                    _ => t.table_other,
                };
                if label == t.table_other {
                    continue;
                }
                col = col.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .child(div().flex_1().text_color(c_muted).child(label))
                        .child(
                            div()
                                .w(px(70.0))
                                .text_color(c_primary)
                                .child(super::format_count(*(*count) as usize)),
                        ),
                );
            }
            col.into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(c_dis)
                .child(t.loading_stats)
                .into_any_element()
        };

        div()
            .w(gpui::relative(0.5))
            .p_3()
            .bg(c_panel)
            .border_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .mb_1()
                    .child(t.info_db_tables),
            )
            .child(db_counts)
    }
}
