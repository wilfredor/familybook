/// Chromosome Browser tab (tab index 9).
///
/// Shows all DNA match segments across the genome in an interactive two-panel layout:
///   Left  35% — Overview grid: 23 chromosome mini-cards with segment coverage heat.
///   Right 65% — Detail view for the selected chromosome:
///               Full-size chromosome ideogram (hg38 Giemsa bands) with centromere,
///               Mbp ruler, and stacked match-segment rows below.
///               Triangulation groups are highlighted with a background band.
use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n};

// ── hg38 reference constants (duplicated from dna_markers for independence) ──

const CHROMS: [&str; 23] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "X",
];

/// (cen_start_mbp, cen_end_mbp, chr_total_mbp)
const CEN: [(f32, f32, f32); 23] = [
    (120.7, 128.2, 248.9), // 1
    (91.8, 96.0, 242.2),   // 2
    (87.9, 93.9, 198.3),   // 3
    (48.1, 51.1, 190.2),   // 4
    (46.5, 49.5, 181.5),   // 5
    (58.5, 61.0, 170.8),   // 6
    (58.0, 61.5, 159.3),   // 7
    (43.1, 46.8, 145.1),   // 8
    (43.0, 50.3, 138.4),   // 9
    (38.0, 41.6, 133.8),   // 10
    (51.0, 56.0, 135.1),   // 11
    (34.0, 37.8, 133.3),   // 12
    (16.0, 17.9, 114.4),   // 13 acrocentric
    (16.0, 18.0, 107.0),   // 14 acrocentric
    (17.0, 20.0, 102.0),   // 15 acrocentric
    (35.3, 46.7, 90.3),    // 16
    (22.2, 26.2, 83.3),    // 17
    (15.4, 21.0, 80.4),    // 18
    (24.5, 27.7, 58.6),    // 19
    (26.4, 30.0, 64.4),    // 20
    (10.9, 13.0, 46.7),    // 21 acrocentric
    (13.7, 16.0, 50.8),    // 22 acrocentric
    (60.6, 65.4, 154.3),   // X
];

// ── Colour helpers ─────────────────────────────────────────────────────────────

/// Segment bar colour based on total cM of the match (Shared cM Project v4 tiers).
fn cm_color(cm: f64) -> u32 {
    match cm as u64 {
        c if c >= 2300 => 0xEF4444, // full sibling / parent-child  – deep red
        c if c >= 1750 => 0xF97316, // half sibling / grandparent   – orange
        c if c >= 553 => 0xF59E0B,  // 1C / grandparent half        – amber
        c if c >= 215 => 0x84CC16,  // 1C1R / 2C                    – lime
        c if c >= 90 => 0x22C55E,   // 2C1R / 3C                    – green
        c if c >= 20 => 0x14B8A6,   // 3C / distant                 – teal
        c if c >= 7 => 0x3B82F6,    // very distant                 – blue
        _ => 0x9CA3AF,              // < 7 cM — noise / speculative – grey
    }
}

/// Chromosome index (0-based) in CHROMS.
fn chr_idx(chr: &str) -> Option<usize> {
    CHROMS.iter().position(|&c| c == chr)
}

// ── Main render ───────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_chr_browser(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dis = theme.tokens.colors.text.disabled;

        // Guard — matches must be loaded.
        let Some(ref matches_resp) = self.dna.matches else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.chr_browser_load_hint),
                )
                .into_any_element();
        };

        let items = &matches_resp.items;
        if items.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.chr_browser_no_matches),
                )
                .into_any_element();
        }

        let selected_chr = self.dna.chr_ui.browser_chr.clone();

        // ── Summary bar ───────────────────────────────────────────────────────
        let n_matches = items.len();
        let n_with_segs = items.iter().filter(|m| !m.segments.is_empty()).count();
        let total_segs: usize = items.iter().map(|m| m.segments.len()).sum();
        let total_cm: f64 = items
            .iter()
            .flat_map(|m| m.segments.iter())
            .filter_map(|s| s.centimorgans)
            .sum();

        let summary = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(browser_chip(
                &n_matches.to_string(),
                t.chr_browser_total_matches,
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &n_with_segs.to_string(),
                t.chr_browser_with_segments,
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &total_segs.to_string(),
                t.chr_browser_total_segments,
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &format!("{total_cm:.0}"),
                t.chr_browser_total_cm,
                c_muted,
                theme,
            ))
            .child(
                div()
                    .ml_auto()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.chr_browser_select_hint),
            );

        // ── Panels ────────────────────────────────────────────────────────────
        let left = self.render_chr_overview(cx);
        let right = if let Some(ref chr) = selected_chr {
            self.render_chr_detail(chr.clone(), cx)
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.chr_browser_select_chr),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(summary)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .w(gpui::relative(0.35))
                            .h_full()
                            .border_r_1()
                            .border_color(c_border)
                            .child(left),
                    )
                    .child(div().flex_1().h_full().child(right)),
            )
            .into_any_element()
    }

    // ── Overview grid ─────────────────────────────────────────────────────────

    fn render_chr_overview(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_hover = theme.tokens.colors.bg.hover;
        let selected_chr = self.dna.chr_ui.browser_chr.clone();

        // Collect segment data per chromosome
        let mut chr_segments: [Vec<(f64, i64, i64, f64)>; 23] = std::array::from_fn(|_| Vec::new());
        // (match_cm, start_pos, end_pos, seg_cm)

        if let Some(ref resp) = self.dna.matches {
            for item in &resp.items {
                let match_cm = item.total_cm.unwrap_or(0.0);
                for seg in &item.segments {
                    if let Some(ci) = chr_idx(&seg.chromosome) {
                        chr_segments[ci].push((
                            match_cm,
                            seg.start_pos,
                            seg.end_pos,
                            seg.centimorgans.unwrap_or(0.0),
                        ));
                    }
                }
            }
        }

        let mut col = div()
            .size_full()
            .id("chr_overview_scroll")
            .overflow_scroll()
            .scrollbar_width(px(6.0))
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .bg(bg_app);

        let t = i18n::t(self.lang);
        col = col.child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .mb_1()
                .child(t.chr_browser_shared_chrs),
        );

        // Compact vertical list — one row per chromosome, with a segment heat bar.
        const SCALE: f32 = 0.6; // px per Mbp
        const CHR_H: f32 = 8.0; // chromosome bar height (px)
        const MAX_W: f32 = 149.0; // chr 1 at 248.9 * 0.6 ≈ 149

        for (ci, &chr_name) in CHROMS.iter().enumerate() {
            let (cen_start, cen_end, total_mbp) = CEN[ci];
            let segs = &chr_segments[ci];
            let _total_w = total_mbp * SCALE;
            let cen_x0 = cen_start * SCALE;
            let cen_x1 = cen_end * SCALE;

            let is_selected = selected_chr.as_deref() == Some(chr_name);
            let seg_count = segs.len();

            // Clone data for canvas closures
            let segs_c: Vec<(f64, i64, i64, f64)> = segs.clone();
            let total_mbp_c = total_mbp;
            let scale_c = SCALE;
            let chr_h_c = CHR_H;

            let chr_canvas = canvas(
                move |_, _, _| {},
                move |_bounds, _, window, _| {
                    let chr_len = total_mbp_c;
                    // Chromosome body
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(0.0), px(0.0)),
                            gpui::size(px(total_mbp_c * scale_c), px(chr_h_c)),
                        ),
                        rgb(0xE5E7EB),
                    ));
                    // Centromere
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(cen_x0), px(0.0)),
                            gpui::size(px((cen_x1 - cen_x0).max(2.0)), px(chr_h_c)),
                        ),
                        rgb(0xEF4444u32),
                    ));
                    // Segments
                    for &(match_cm, start_bp, end_bp, _seg_cm) in &segs_c {
                        let x0 = (start_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * scale_c);
                        let x1 = (end_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * scale_c);
                        let color = cm_color(match_cm);
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(x0), px(0.0)),
                                gpui::size(px((x1 - x0).max(2.0)), px(chr_h_c)),
                            ),
                            gpui::Rgba::from(rgb(color)),
                        ));
                    }
                },
            )
            .w(px(MAX_W))
            .h(px(CHR_H));

            let row_bg = if is_selected {
                theme.tokens.colors.bg.hover
            } else {
                bg_app
            };
            let c_accent = theme.tokens.colors.accent.default;
            let label_color = if seg_count > 0 {
                theme.tokens.colors.text.primary
            } else {
                theme.tokens.colors.text.disabled
            };
            let count_color = if seg_count > 0 {
                c_accent
            } else {
                theme.tokens.colors.text.disabled
            };

            col = col.child(
                div()
                    .id(SharedString::from(format!("chr_ov_{ci}")))
                    .px_2()
                    .py_1()
                    .bg(row_bg)
                    .border_1()
                    .border_color(if is_selected { c_accent } else { c_border })
                    .rounded(px(3.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .hover(move |h| h.bg(c_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new = if this.dna.chr_ui.browser_chr.as_deref() == Some(chr_name) {
                            None
                        } else {
                            Some(chr_name.to_string())
                        };
                        this.handle_message(
                            crate::gui::messages::DnaMsg::SelectBrowserChromosome(new),
                            cx,
                        );
                    }))
                    .child(
                        div()
                            .w(px(22.0))
                            .text_xs()
                            .text_color(label_color)
                            .child(format!("Chr{chr_name}")),
                    )
                    .child(chr_canvas)
                    .child(div().w(px(30.0)).text_xs().text_color(count_color).child(
                        if seg_count > 0 {
                            format!("{seg_count} seg")
                        } else {
                            "—".to_string()
                        },
                    )),
            );
        }

        col.into_any_element()
    }

    // ── Chromosome detail panel ────────────────────────────────────────────────

    fn render_chr_detail(&self, chr: String, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;

        let ci = match chr_idx(&chr) {
            Some(i) => i,
            None => {
                return div()
                    .size_full()
                    .child(
                        div()
                            .text_sm()
                            .text_color(c_dis)
                            .child(t.chr_browser_unknown),
                    )
                    .into_any_element();
            }
        };

        let (cen_start, cen_end, total_mbp) = CEN[ci];

        // Gather all match segments for this chromosome, sorted by start_pos.
        struct MatchRow {
            match_name: String,
            total_cm: f64,
            segs: Vec<(i64, i64, f64)>, // start_bp, end_bp, seg_cm
        }

        let mut rows: Vec<MatchRow> = Vec::new();
        let mut tri_intervals: Vec<(f64, f64)> = Vec::new(); // Mbp

        if let Some(ref resp) = self.dna.matches {
            for item in &resp.items {
                let chr_segs: Vec<(i64, i64, f64)> = item
                    .segments
                    .iter()
                    .filter(|s| s.chromosome == chr)
                    .map(|s| (s.start_pos, s.end_pos, s.centimorgans.unwrap_or(0.0)))
                    .collect();
                if !chr_segs.is_empty() {
                    rows.push(MatchRow {
                        match_name: item.match_name.clone(),
                        total_cm: item.total_cm.unwrap_or(0.0),
                        segs: chr_segs,
                    });
                }
            }
        }

        // Collect triangulation group intervals for this chromosome.
        for grp in &self.dna.analysis_ui.tri_groups {
            if grp.chromosome == chr {
                tri_intervals.push((
                    grp.start_bp as f64 / 1_000_000.0,
                    grp.end_bp as f64 / 1_000_000.0,
                ));
            }
        }

        let x_analysis = if chr.eq_ignore_ascii_case("X") {
            self.dna.matches.as_ref().map(|resp| {
                familybook::dna::kinship::analyze_x_dna(
                    &resp.items,
                    self.dna.person_gender.as_deref(),
                )
            })
        } else {
            None
        };
        let x_insight_map: std::collections::HashMap<
            String,
            familybook::dna::kinship::XDnaMatchInsight,
        > = x_analysis
            .as_ref()
            .map(|analysis| {
                analysis
                    .matches
                    .iter()
                    .cloned()
                    .map(|insight| (insight.match_name.clone(), insight))
                    .collect()
            })
            .unwrap_or_default();
        let mut x_overlay_segments: Vec<(i64, i64, u32)> = Vec::new();
        if chr.eq_ignore_ascii_case("X") {
            if let Some(ref resp) = self.dna.matches {
                for item in &resp.items {
                    let Some(insight) = x_insight_map.get(item.match_name.as_str()) else {
                        continue;
                    };
                    let color = x_path_color(insight.path, insight.incompatible_path);
                    for seg in item
                        .segments
                        .iter()
                        .filter(|seg| seg.chromosome.eq_ignore_ascii_case("X"))
                    {
                        x_overlay_segments.push((seg.start_pos, seg.end_pos, color));
                    }
                }
            }
        }

        // Sort rows by total_cm descending.
        rows.sort_by(|a, b| {
            b.total_cm
                .partial_cmp(&a.total_cm)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let n_matches_here = rows.len();
        let chr_total_cm: f64 = rows
            .iter()
            .flat_map(|r| r.segs.iter().map(|(_, _, cm)| cm))
            .sum();
        let x_mode_label_text = x_analysis
            .as_ref()
            .map(|analysis| x_mode_label(analysis.summary.tester_mode, self.lang));
        let x_person_gender_label = x_gender_label(self.dna.person_gender.as_deref(), t);

        // ── Header ────────────────────────────────────────────────────────────
        let mut header = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                div()
                    .id("browser_chr_back")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_panel))
                    .child(t.chr_browser_back)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(
                            crate::gui::messages::DnaMsg::SelectBrowserChromosome(None),
                            cx,
                        );
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child(format!("Cromosoma {} — hg38", chr)),
            )
            .child(browser_chip(
                &n_matches_here.to_string(),
                "Matches",
                c_muted,
                theme,
            ))
            .child(browser_chip(
                &format!("{chr_total_cm:.0}"),
                "cM total",
                c_muted,
                theme,
            ));
        if let Some(ref analysis) = x_analysis {
            header = header
                .child(browser_chip(
                    &analysis.summary.matches_with_x.to_string(),
                    "X-DNA",
                    c_muted,
                    theme,
                ))
                .child(browser_chip(
                    x_mode_label_text.unwrap_or("Desconocido"),
                    x_person_gender_label,
                    c_muted,
                    theme,
                ));
            if analysis.summary.incompatible_matches > 0 {
                header = header.child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(theme.tokens.colors.status.warning.opacity(0.14))
                        .border_1()
                        .border_color(theme.tokens.colors.status.warning.opacity(0.5))
                        .rounded(px(3.0))
                        .text_xs()
                        .text_color(theme.tokens.colors.status.warning)
                        .child(x_incompatible_label(
                            analysis.summary.incompatible_matches,
                            self.lang,
                        )),
                );
            }
        }
        header = header.child(
            div()
                .ml_auto()
                .text_xs()
                .text_color(c_dis)
                .child(format!("{:.1} Mbp", total_mbp)),
        );

        // ── Chromosome ideogram ───────────────────────────────────────────────
        const SCALE_DETAIL: f32 = 1.3; // px per Mbp  (slightly more zoomed than overview)
        const BAR_H: f32 = 12.0;
        let chr_draw_w = total_mbp * SCALE_DETAIL;
        let scale = SCALE_DETAIL;

        // Clone tri_intervals for the canvas closures
        let tri_c = tri_intervals.clone();
        let cen_x0 = cen_start * scale;
        let cen_x1 = cen_end * scale;

        let ideogram = canvas(
            move |_, _, _| {},
            move |_b, _, window, _| {
                // Body
                window.paint_quad(gpui::fill(
                    gpui::Bounds::new(
                        gpui::point(px(0.0), px(0.0)),
                        gpui::size(px(total_mbp * scale), px(BAR_H)),
                    ),
                    rgb(0xE5E7EB),
                ));
                // Centromere
                window.paint_quad(gpui::fill(
                    gpui::Bounds::new(
                        gpui::point(px(cen_x0), px(0.0)),
                        gpui::size(px((cen_x1 - cen_x0).max(2.0)), px(BAR_H)),
                    ),
                    rgb(0xEF4444u32),
                ));
                // Triangulation group bands
                for &(s, e) in &tri_c {
                    let x0 = s as f32 * scale;
                    let x1 = e as f32 * scale;
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(x0), px(0.0)),
                            gpui::size(px((x1 - x0).max(2.0)), px(BAR_H)),
                        ),
                        gpui::Rgba {
                            r: 0.49,
                            g: 0.22,
                            b: 0.93,
                            a: 0.25,
                        }, // purple-tinted
                    ));
                }
            },
        )
        .w(px(chr_draw_w))
        .h(px(BAR_H));
        let x_track_segments = x_overlay_segments.clone();
        let x_track = if chr.eq_ignore_ascii_case("X") {
            canvas(
                move |_, _, _| {},
                move |_b, _, window: &mut gpui::Window, _| {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(0.0), px(0.0)),
                            gpui::size(px(chr_draw_w), px(8.0)),
                        ),
                        gpui::Rgba::from(rgb(0xE5E7EB_u32)),
                    ));
                    for (start_bp, end_bp, color) in &x_track_segments {
                        let x0 = (*start_bp as f32 / 1_000_000.0) * scale;
                        let x1 = (*end_bp as f32 / 1_000_000.0) * scale;
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(x0), px(1.0)),
                                gpui::size(px((x1 - x0).max(3.0)), px(6.0)),
                            ),
                            gpui::Rgba::from(rgb(*color)),
                        ));
                    }
                },
            )
            .w(px(chr_draw_w))
            .h(px(8.0))
            .into_any_element()
        } else {
            div().into_any_element()
        };

        // ── Ruler (Mbp tick marks) ────────────────────────────────────────────
        let tick_step: f32 = if total_mbp > 200.0 {
            50.0
        } else if total_mbp > 100.0 {
            25.0
        } else {
            10.0
        };
        let mut ruler_row = div()
            .w(px(chr_draw_w))
            .h(px(12.0))
            .relative()
            .flex()
            .flex_row()
            .items_end();

        let mut tick = 0.0f32;
        while tick <= total_mbp {
            let x_pos = tick * scale;
            ruler_row = ruler_row.child(
                div()
                    .absolute()
                    .left(px(x_pos))
                    .text_xs()
                    .text_color(c_muted)
                    .child(format!("{:.0}", tick)),
            );
            tick += tick_step;
        }

        let mut ideogram_section = div()
            .px_3()
            .py_2()
            .bg(bg_app)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .overflow_hidden()
            .child(ideogram);
        if let Some(ref analysis) = x_analysis {
            ideogram_section = ideogram_section.child(
                div()
                    .px_2()
                    .py_1()
                    .bg(c_panel)
                    .border_1()
                    .border_color(c_border)
                    .rounded(px(3.0))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_3()
                    .child(browser_chip(
                        &analysis.summary.total_segments.to_string(),
                        "Seg. X",
                        c_muted,
                        theme,
                    ))
                    .child(browser_chip(
                        &format!("{:.1}", analysis.summary.total_x_cm),
                        "cM X",
                        c_muted,
                        theme,
                    ))
                    .child(browser_chip(
                        &analysis.summary.maternal_matches.to_string(),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Maternal, self.lang),
                        c_muted,
                        theme,
                    ))
                    .child(browser_chip(
                        &analysis.summary.paternal_matches.to_string(),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Paternal, self.lang),
                        c_muted,
                        theme,
                    ))
                    .child(browser_chip(
                        &analysis.summary.mixed_matches.to_string(),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Mixed, self.lang),
                        c_muted,
                        theme,
                    ))
                    .child(browser_chip(
                        &analysis.summary.unknown_matches.to_string(),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Unknown, self.lang),
                        c_muted,
                        theme,
                    )),
            );
        }
        ideogram_section = ideogram_section.child(ruler_row).child(x_track).child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .text_xs()
                .text_color(c_dis)
                .child(legend_swatch(0xE5E7EB, "Cromosoma", theme))
                .child(legend_swatch(0xEF4444, "Centrómero", theme))
                .child(legend_swatch_rgba(
                    0.49,
                    0.22,
                    0.93,
                    0.25,
                    "Triangulación",
                    theme,
                ))
                .when(chr.eq_ignore_ascii_case("X"), |d| {
                    d.child(legend_swatch(
                        x_path_color(familybook::dna::kinship::XDnaMatchPath::Maternal, false),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Maternal, self.lang),
                        theme,
                    ))
                    .child(legend_swatch(
                        x_path_color(familybook::dna::kinship::XDnaMatchPath::Paternal, false),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Paternal, self.lang),
                        theme,
                    ))
                    .child(legend_swatch(
                        x_path_color(familybook::dna::kinship::XDnaMatchPath::Mixed, false),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Mixed, self.lang),
                        theme,
                    ))
                    .child(legend_swatch(
                        x_path_color(familybook::dna::kinship::XDnaMatchPath::Unknown, false),
                        x_path_label(familybook::dna::kinship::XDnaMatchPath::Unknown, self.lang),
                        theme,
                    ))
                    .child(legend_swatch(
                        x_path_color(familybook::dna::kinship::XDnaMatchPath::Paternal, true),
                        x_conflict_label(self.lang),
                        theme,
                    ))
                }),
        );

        // ── Match rows ────────────────────────────────────────────────────────
        let mut match_col = div().flex().flex_col().bg(bg_app);

        // Header row
        match_col = match_col.child(
            div()
                .px_2()
                .py_1()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(c_muted)
                .child(div().w(px(180.0)).child(t.col_match))
                .child(div().w(px(55.0)).child(t.col_total_cm))
                .child(div().flex_1().child(format!("Segmentos en chr{chr}"))),
        );

        if rows.is_empty() {
            match_col = match_col.child(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(c_dis)
                    .child(t.chr_browser_no_segments),
            );
        }

        for (row_idx, row) in rows.iter().enumerate() {
            let match_cm = row.total_cm;
            let match_color = cm_color(match_cm);
            let x_insight = x_insight_map.get(row.match_name.as_str());
            let row_has_x_conflict = x_insight
                .map(|insight| insight.incompatible_path)
                .unwrap_or(false);
            let row_bg = if row_has_x_conflict {
                theme.tokens.colors.status.warning.opacity(0.08)
            } else if row_idx % 2 == 0 {
                bg_app
            } else {
                c_panel
            };

            // Build segment bar canvas
            let segs_c: Vec<(i64, i64, f64)> = row.segs.clone();
            let total_mbp_c = total_mbp;
            let scale_c = scale;
            let mc = x_insight
                .map(|insight| x_path_color(insight.path, insight.incompatible_path))
                .unwrap_or(match_color);

            let seg_bar = canvas(
                move |_, _, _| {},
                move |_b, _, window: &mut gpui::Window, _| {
                    let chr_len = total_mbp_c;
                    for &(start_bp, end_bp, _seg_cm) in &segs_c {
                        let x0 = (start_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * scale_c);
                        let x1 = (end_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * scale_c);
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(x0), px(2.0)),
                                gpui::size(px((x1 - x0).max(3.0)), px(8.0)),
                            ),
                            gpui::Rgba::from(rgb(mc)),
                        ));
                    }
                },
            )
            .w(px(chr_draw_w))
            .h(px(12.0));

            let row_total_cm: f64 = row.segs.iter().map(|(_, _, cm)| cm).sum();
            let name_short = if row.match_name.len() > 24 {
                format!("{}…", &row.match_name[..22])
            } else {
                row.match_name.clone()
            };

            match_col = match_col.child(
                div()
                    .id(SharedString::from(format!("br_{row_idx}")))
                    .px_2()
                    .py_1()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(if row_has_x_conflict {
                        theme.tokens.colors.status.warning.opacity(0.4)
                    } else {
                        c_border
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(230.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(8.0))
                                    .h(px(8.0))
                                    .rounded_full()
                                    .bg(gpui::Rgba::from(rgb(match_color))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(name_short),
                            )
                            .when_some(x_insight, |d, insight| {
                                d.child(
                                    div()
                                        .px_1()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg({
                                            let mut c = gpui::Hsla::from(rgb(x_path_color(
                                                insight.path,
                                                insight.incompatible_path,
                                            )));
                                            c.a = 0.16;
                                            c
                                        })
                                        .text_size(px(9.0))
                                        .text_color(gpui::Hsla::from(rgb(x_path_color(
                                            insight.path,
                                            insight.incompatible_path,
                                        ))))
                                        .child(x_path_label(insight.path, self.lang)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(55.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(format!("{row_total_cm:.1}")),
                    )
                    .child(div().flex_1().overflow_x_hidden().child(seg_bar)),
            );
        }

        // Assemble detail panel
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(header)
            .child(ideogram_section)
            .child(
                div()
                    .flex_grow()
                    .id("browser_match_scroll")
                    .overflow_scroll()
                    .scrollbar_width(px(8.0))
                    .child(match_col),
            )
            .into_any_element()
    }
}

// ── Helpers ────────────────────────────────────────────────────────────────────

fn browser_chip(
    value: &str,
    label: &str,
    label_color: gpui::Hsla,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .px_2()
        .py_1()
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(label_color)
                .child(label.to_string()),
        )
}

fn legend_swatch(hex: u32, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(div().w(px(10.0)).h(px(10.0)).bg(gpui::Rgba::from(rgb(hex))))
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label.to_string()),
        )
}

fn legend_swatch_rgba(
    r: f32,
    g: f32,
    b: f32,
    a: f32,
    label: &str,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(div().w(px(10.0)).h(px(10.0)).bg(gpui::Rgba { r, g, b, a }))
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label.to_string()),
        )
}

fn x_path_color(path: familybook::dna::kinship::XDnaMatchPath, incompatible: bool) -> u32 {
    if incompatible {
        return 0xEF4444;
    }

    match path {
        familybook::dna::kinship::XDnaMatchPath::Maternal => 0x14B8A6,
        familybook::dna::kinship::XDnaMatchPath::Paternal => 0xF59E0B,
        familybook::dna::kinship::XDnaMatchPath::Mixed => 0x3B82F6,
        familybook::dna::kinship::XDnaMatchPath::Unknown => 0x9CA3AF,
    }
}

fn x_mode_label(
    mode: familybook::dna::kinship::XDnaTesterMode,
    lang: crate::gui::i18n::Lang,
) -> &'static str {
    match (mode, lang) {
        (familybook::dna::kinship::XDnaTesterMode::MaternalOnly, crate::gui::i18n::Lang::Es) => {
            "solo materna"
        }
        (familybook::dna::kinship::XDnaTesterMode::Biparental, crate::gui::i18n::Lang::Es) => {
            "ambas líneas"
        }
        (familybook::dna::kinship::XDnaTesterMode::Unknown, crate::gui::i18n::Lang::Es) => {
            "sin contexto"
        }
        (familybook::dna::kinship::XDnaTesterMode::MaternalOnly, crate::gui::i18n::Lang::En) => {
            "maternal only"
        }
        (familybook::dna::kinship::XDnaTesterMode::Biparental, crate::gui::i18n::Lang::En) => {
            "both lines"
        }
        (familybook::dna::kinship::XDnaTesterMode::Unknown, crate::gui::i18n::Lang::En) => {
            "no context"
        }
    }
}

fn x_path_label(
    path: familybook::dna::kinship::XDnaMatchPath,
    lang: crate::gui::i18n::Lang,
) -> &'static str {
    match (path, lang) {
        (familybook::dna::kinship::XDnaMatchPath::Maternal, crate::gui::i18n::Lang::Es) => {
            "materna"
        }
        (familybook::dna::kinship::XDnaMatchPath::Paternal, crate::gui::i18n::Lang::Es) => {
            "paterna"
        }
        (familybook::dna::kinship::XDnaMatchPath::Mixed, crate::gui::i18n::Lang::Es) => "mixta",
        (familybook::dna::kinship::XDnaMatchPath::Unknown, crate::gui::i18n::Lang::Es) => {
            "desconocida"
        }
        (familybook::dna::kinship::XDnaMatchPath::Maternal, crate::gui::i18n::Lang::En) => {
            "maternal"
        }
        (familybook::dna::kinship::XDnaMatchPath::Paternal, crate::gui::i18n::Lang::En) => {
            "paternal"
        }
        (familybook::dna::kinship::XDnaMatchPath::Mixed, crate::gui::i18n::Lang::En) => "mixed",
        (familybook::dna::kinship::XDnaMatchPath::Unknown, crate::gui::i18n::Lang::En) => "unknown",
    }
}

fn x_gender_label(gender: Option<&str>, t: &crate::gui::i18n::Translations) -> &'static str {
    match gender
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("m") | Some("male") | Some("masculino") | Some("hombre") => t.male,
        Some("f") | Some("female") | Some("femenino") | Some("mujer") => t.female,
        _ => t.gender_unknown,
    }
}

fn x_conflict_label(lang: crate::gui::i18n::Lang) -> &'static str {
    match lang {
        crate::gui::i18n::Lang::Es => "incompatible",
        crate::gui::i18n::Lang::En => "incompatible",
    }
}

fn x_incompatible_label(count: usize, lang: crate::gui::i18n::Lang) -> String {
    match lang {
        crate::gui::i18n::Lang::Es => format!("{count} matches X incompatibles"),
        crate::gui::i18n::Lang::En => format!("{count} incompatible X matches"),
    }
}
