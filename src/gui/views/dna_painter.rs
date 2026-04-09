use gpui::{IntoElement, canvas, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(crate) fn render_dna_painter(&self) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(painter) = self.dna.painter.as_ref() else {
            return div()
                .p_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.painter_no_segments),
                )
                .into_any_element();
        };

        if painter.segments.is_empty() {
            return div()
                .p_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.painter_no_dna),
                )
                .into_any_element();
        }

        const CHROMS: [&str; 23] = [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
            "17", "18", "19", "20", "21", "22", "X",
        ];
        // Approximate sizes in Mbp (chr1 = reference scale)
        const CHROM_MB: [f32; 23] = [
            248.0, 242.0, 198.0, 190.0, 181.0, 171.0, 159.0, 146.0, 141.0, 136.0, 135.0, 133.0,
            115.0, 107.0, 102.0, 90.0, 83.0, 80.0, 59.0, 64.0, 47.0, 51.0, 155.0,
        ];
        const BAR_MAX_W: f32 = 340.0;
        const BAR_H: f32 = 10.0;
        const ROW_H: f32 = 22.0;
        const SCALE: f32 = BAR_MAX_W / 248.0; // px per Mbp

        let palette: [u32; 8] = [
            0x61AFEF, 0xE06C75, 0x10B981, 0xF59E0B, 0x8B5CF6, 0xEC4899, 0x06B6D4, 0x84CC16,
        ];
        let mut branch_color: std::collections::HashMap<String, u32> =
            std::collections::HashMap::new();
        for (i, entry) in painter.legend.iter().enumerate() {
            branch_color.insert(entry.branch_key.clone(), palette[i % palette.len()]);
        }

        let mut rows = div()
            .size_full()
            .id("painter_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .p_3()
            .flex()
            .flex_col()
            .gap_0p5();

        // Legend
        let mut legend_row = div().flex().flex_row().flex_wrap().gap_2().mb_2();
        for entry in &painter.legend {
            let color = *branch_color.get(&entry.branch_key).unwrap_or(&0x61AFEF);
            legend_row = legend_row.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(div().w(px(12.0)).h(px(12.0)).bg(rgb(color)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(entry.label.clone()),
                    ),
            );
        }
        rows = rows.child(legend_row);
        rows = rows.child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .mb_2()
                .child(format!("{} total segments", painter.segments.len())),
        );

        for (ci, chrom) in CHROMS.iter().enumerate() {
            let chrom_mb = CHROM_MB[ci];
            let bar_w = chrom_mb * SCALE;
            // Collect (x_offset_px, width_px, color_hex) for this chromosome
            let segs_data: Vec<(f32, f32, u32)> = painter
                .segments
                .iter()
                .filter(|s| s.chromosome.as_str() == *chrom)
                .map(|s| {
                    let x = (s.start_pos as f32 / 1_000_000.0) * SCALE;
                    let w = ((s.end_pos - s.start_pos) as f32 / 1_000_000.0 * SCALE).max(1.5);
                    let color = *branch_color.get(&s.branch_key).unwrap_or(&0x61AFEF);
                    (x, w, color)
                })
                .collect();

            if segs_data.is_empty() {
                continue;
            }

            let chrom_bg_color = theme.tokens.colors.border.default;
            let chrom_bar = canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    // background
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: bounds.origin,
                            size: gpui::size(px(bar_w), px(BAR_H)),
                        },
                        chrom_bg_color,
                    ));
                    // segments
                    for (x_off, w, color_hex) in &segs_data {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(bounds.origin.x + px(*x_off), bounds.origin.y),
                                size: gpui::size(px(*w), px(BAR_H)),
                            },
                            rgb(*color_hex),
                        ));
                    }
                },
            )
            .w(px(bar_w))
            .h(px(BAR_H));

            rows = rows.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .h(px(ROW_H))
                    .child(
                        div()
                            .w(px(24.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(*chrom),
                    )
                    .child(chrom_bar),
            );
        }

        rows.into_any_element()
    }
}
