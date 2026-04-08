use super::*;
use gpui::{canvas, div, px, rgb, prelude::*};

// Chromosome coverage map rendering constants
const SCALE: f32 = 0.55;
const CHR_H: f32 = 6.0;
const MAX_W: f32 = 137.0;

pub fn render_chromosome_coverage(
    members: &[&familybook::dna::analysis::DnaMatchItem],
    color: u32,
    bg_app: gpui::Hsla,
    c_border: gpui::Hsla,
    c_muted: gpui::Hsla,
    c_accent: gpui::Hsla,
    c_dis: gpui::Hsla,
    coverage_label: &str,
) -> gpui::AnyElement {
    use super::algorithm::{CHROMS, CEN, chr_idx};

    let mut seg_map: [Vec<(i64, i64)>; 23] = std::array::from_fn(|_| Vec::new());
    for m in members {
        for seg in &m.segments {
            if let Some(ci) = chr_idx(&seg.chromosome) {
                seg_map[ci].push((seg.start_pos, seg.end_pos));
            }
        }
    }

    let mut cov_grid = div()
        .px_3()
        .py_2()
        .bg(bg_app)
        .border_b_1()
        .border_color(c_border)
        .flex()
        .flex_col()
        .gap_0p5();

    cov_grid = cov_grid.child(
        div()
            .text_xs()
            .text_color(c_muted)
            .mb_1()
            .child(coverage_label.to_string()),
    );

    let mut chr_row = div().flex().flex_row().flex_wrap().gap_1();
    for (ci, &chr_name) in CHROMS.iter().enumerate() {
        let (cen_start, cen_end, total_mbp) = CEN[ci];
        let segs = seg_map[ci].clone();
        let has_segs = !segs.is_empty();
        let cen_x0 = cen_start * SCALE;
        let cen_x1 = cen_end * SCALE;
        let color_c = color;

        let bar = canvas(
            move |_, _, _| {},
            move |_b, _, window: &mut gpui::Window, _| {
                window.paint_quad(gpui::fill(
                    gpui::Bounds::new(
                        gpui::point(px(0.0), px(0.0)),
                        gpui::size(px(total_mbp * SCALE), px(CHR_H)),
                    ),
                    rgb(0xE5E7EB),
                ));
                window.paint_quad(gpui::fill(
                    gpui::Bounds::new(
                        gpui::point(px(cen_x0), px(0.0)),
                        gpui::size(px((cen_x1 - cen_x0).max(2.0)), px(CHR_H)),
                    ),
                    rgb(0xEF4444u32),
                ));
                for &(start_bp, end_bp) in &segs {
                    let chr_len = total_mbp;
                    let x0 = (start_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * SCALE);
                    let x1 = (end_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * SCALE);
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(x0), px(0.0)),
                            gpui::size(px((x1 - x0).max(2.0)), px(CHR_H)),
                        ),
                        gpui::Rgba::from(rgb(color_c)),
                    ));
                }
            },
        )
        .w(px(MAX_W))
        .h(px(CHR_H));

        chr_row = chr_row.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_0p5()
                .child(bar)
                .child(
                    div()
                        .text_xs()
                        .text_color(if has_segs { c_accent } else { c_dis })
                        .child(chr_name.to_string()),
                ),
        );
    }
    cov_grid = cov_grid.child(chr_row);

    cov_grid.into_any_element()
}
