use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use familybook::dna::reference_data::{ACROCENTRIC, CENTROMERES_HG38 as CEN, CHROMS, DARK_BANDS, chrom_index};
use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;
use super::helpers::{genotype_color, legend_dot_hex, stat_chip_fn, detail_row_fn, roh_interpretation};

impl GpuiRoot {
    // ── Ideogram overview (23 clickable chromosome cards) ────────────────────

    pub(super) fn render_ideogram_overview(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;

        let t = i18n::t(self.lang);
        let chr_counts: std::collections::HashMap<&str, i64> = self
            .dna
            .chr_ui
            .chr_counts
            .iter()
            .map(|c| (c.chromosome.as_str(), c.snp_count))
            .collect();

        const CHROM_MAX_H: f32 = 100.0;
        const CHROM_W: f32 = 11.0;
        const CEN_W: f32 = 7.0;
        const SCALE: f32 = CHROM_MAX_H / 248.9;

        let max_count = chr_counts.values().copied().max().unwrap_or(1).max(1) as f32;

        // ROH segments: (y0_px, height_px, color_hex) per chromosome index
        let roh_by_ci: Vec<Vec<(f32, f32, u32)>> = {
            let mut map: Vec<Vec<(f32, f32, u32)>> = vec![Vec::new(); 23];
            for seg in &self.dna.analysis_ui.roh_segments {
                if let Some(ci) = chrom_index(&seg.chromosome) {
                    let y0 = seg.start_pos as f32 / 1_000_000.0 * SCALE;
                    let y1 = seg.end_pos as f32 / 1_000_000.0 * SCALE;
                    map[ci].push((y0, (y1 - y0).max(2.0), seg.category.color_hex()));
                }
            }
            map
        };
        let roh_summary_opt = self.dna.analysis_ui.roh_summary.clone();

        let c_arm_p = 0xD1D5DBu32; // light gray
        let c_arm_q = 0xE5E7EBu32; // slightly lighter
        let c_cen = 0xEF4444u32; // red
        let c_stalk = 0x9CA3AFu32; // acrocentric stalk
        let c_density = 0x3B82F6u32; // blue SNP density
        let c_dark_bd = 0x6B7280u32; // heterochromatin bands
        let c_hover = theme.tokens.colors.bg.hover;
        let c_border = theme.tokens.colors.border.default;
        let c_bg_pnl = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;

        let mut grid = div()
            .size_full()
            .id("ideogram_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col()
            .p_2();

        grid = grid.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.secondary)
                .mb_2()
                .child(t.markers_ideogram_title),
        );

        let mut cards_row = div().flex().flex_row().flex_wrap().gap_1();

        for (ci, &chr_name) in CHROMS.iter().enumerate() {
            let (cen_start, cen_end, total_mbp) = CEN[ci];
            let acro = ACROCENTRIC[ci];
            let count = chr_counts.get(chr_name).copied().unwrap_or(0) as f32;
            let density = count / max_count;

            let total_h = total_mbp * SCALE;
            let cen_y0 = cen_start * SCALE;
            let cen_y1 = cen_end * SCALE;
            let cen_h = (cen_y1 - cen_y0).max(3.0);
            let q_h = total_h - cen_y1;
            let overlay_h = q_h * density;

            let dark: Vec<(f32, f32)> = DARK_BANDS
                .iter()
                .filter(|(idx, _, _)| *idx == ci as u8)
                .map(|(_, s, e)| (*s * SCALE, (*e - *s) * SCALE))
                .collect();

            let chr_for_click = chr_name.to_string();
            let chr_label = chr_name.to_string();
            let roh_segs = roh_by_ci[ci].clone();

            let chrom_canvas = canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let ox = bounds.origin.x;
                    let oy = bounds.origin.y;

                    // p arm
                    if acro {
                        if cen_y0 > 1.0 {
                            window.paint_quad(gpui::fill(
                                gpui::Bounds {
                                    origin: gpui::point(ox, oy),
                                    size: gpui::size(px(CEN_W), px(cen_y0)),
                                },
                                rgb(c_stalk),
                            ));
                        }
                    } else {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy),
                                size: gpui::size(px(CHROM_W), px(cen_y0)),
                            },
                            rgb(c_arm_p),
                        ));
                    }

                    // Centromere
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox + px((CHROM_W - CEN_W) / 2.0), oy + px(cen_y0)),
                            size: gpui::size(px(CEN_W), px(cen_h)),
                        },
                        rgb(c_cen),
                    ));

                    // q arm
                    if q_h > 0.0 {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy + px(cen_y1)),
                                size: gpui::size(px(CHROM_W), px(q_h)),
                            },
                            rgb(c_arm_q),
                        ));
                    }

                    // Dark heterochromatic bands (Giemsa pattern)
                    for (band_y, band_h) in &dark {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox + px(1.0), oy + px(*band_y)),
                                size: gpui::size(px(CHROM_W - 2.0), px(*band_h)),
                            },
                            rgb(c_dark_bd),
                        ));
                    }

                    // SNP density overlay
                    if overlay_h > 0.0 {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox + px(2.0), oy + px(cen_y1)),
                                size: gpui::size(px(CEN_W - 2.0), px(overlay_h)),
                            },
                            rgb(c_density),
                        ));
                    }

                    // ROH overlay: 3px strip on the left edge of the chromosome
                    for (ry0, rh, rcolor) in &roh_segs {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy + px(*ry0)),
                                size: gpui::size(px(3.0), px(*rh)),
                            },
                            rgb(*rcolor),
                        ));
                    }
                },
            )
            .w(px(CHROM_W))
            .h(px(total_h));

            let snp_badge: gpui::AnyElement = if count > 0.0 {
                div()
                    .text_xs()
                    .text_color(rgb(c_density))
                    .child(if count >= 1000.0 {
                        format!("{:.0}k", count / 1000.0)
                    } else {
                        format!("{:.0}", count)
                    })
                    .into_any_element()
            } else {
                div().into_any_element()
            };

            cards_row = cards_row.child(
                div()
                    .id(SharedString::from(format!("chrom_{ci}")))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .px_1()
                    .py_1()
                    .rounded(theme.corner(3.0))
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_pnl)
                    .cursor_pointer()
                    .hover(move |h| h.bg(c_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            DnaMsg::SelectChromosome(Some(chr_for_click.clone())),
                            cx,
                        );
                    }))
                    .child(chrom_canvas)
                    .child(div().text_xs().text_color(c_muted).child(chr_label))
                    .child(snp_badge),
            );
        }

        grid = grid.child(cards_row);
        grid = grid.child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .flex_wrap()
                .pt_2()
                .child(legend_dot_hex(0xEF4444, "Centrómero", theme))
                .child(legend_dot_hex(0xD1D5DB, "Brazo p", theme))
                .child(legend_dot_hex(0xE5E7EB, "Brazo q", theme))
                .child(legend_dot_hex(0x6B7280, "Heterocromatina", theme))
                .child(legend_dot_hex(0x3B82F6, "Densidad SNPs", theme))
                .child(legend_dot_hex(0xFF5733, "ROH >10 Mbp", theme))
                .child(legend_dot_hex(0xF59E0B, "ROH 5–10 Mbp", theme))
                .child(legend_dot_hex(0xFCD34D, "ROH 2–5 Mbp", theme)),
        );
        grid = grid.child(
            div()
                .mt_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.markers_ideogram_legend),
        );

        // ROH summary card (shown when ROH has been computed)
        if let Some(ref summary) = roh_summary_opt {
            let autozygosity = format!("{:.3}%", summary.autozygosity_pct);
            let total_mbp = format!("{:.1} Mbp", summary.total_roh_mbp);
            grid = grid.child(
                div()
                    .mt_2()
                    .p_2()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(theme.corner(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.markers_roh_summary_title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_1()
                            .child(stat_chip_fn(&autozygosity, "Autozigosidad", theme))
                            .child(stat_chip_fn(&total_mbp, "ROH total", theme))
                            .child(stat_chip_fn(
                                &summary.segment_count.to_string(),
                                "Segmentos",
                                theme,
                            ))
                            .child(stat_chip_fn(
                                &summary.very_recent.to_string(),
                                ">10 Mbp",
                                theme,
                            ))
                            .child(stat_chip_fn(&summary.recent.to_string(), "5–10 Mbp", theme))
                            .child(stat_chip_fn(
                                &summary.moderate.to_string(),
                                "2–5 Mbp",
                                theme,
                            ))
                            .child(stat_chip_fn(
                                &summary.background.to_string(),
                                "1.5–2 Mbp",
                                theme,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(roh_interpretation(summary.autozygosity_pct)),
                    ),
            );
        }

        grid.into_any_element()
    }

    // ── Chromosome detail panel ───────────────────────────────────────────────

    pub(super) fn render_chromosome_detail(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(ref chr) = self.dna.chr_ui.selected_chr else {
            return div().into_any_element();
        };
        let chr = chr.clone();

        if self.dna.chr_ui.chr_snps_loading {
            return div()
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.markers_chr_loading.replacen("{}", &chr, 1)),
                )
                .into_any_element();
        }

        let ci = match chrom_index(&chr) {
            Some(i) => i,
            None => {
                return div()
                    .p_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.chr_browser_unknown),
                    )
                    .into_any_element();
            }
        };

        let snps = &self.dna.chr_ui.chr_snps;
        let (cen_start, cen_end, total_mbp) = CEN[ci];
        let acro = ACROCENTRIC[ci];

        // Statistics
        let total = snps.len();
        let het_ct = snps.iter().filter(|s| s.heterozygous).count();
        let hom_ct = total - het_ct;
        let het_pct = if total > 0 {
            het_ct as f32 / total as f32 * 100.0
        } else {
            0.0
        };
        let trait_ct = snps.iter().filter(|s| s.trait_name.is_some()).count();

        // Canvas drawing
        const CHR_W: f32 = 18.0;
        const CEN_W2: f32 = 12.0;
        const MAX_H: f32 = 320.0;
        let scale = MAX_H / total_mbp.max(50.0);
        let total_h = total_mbp * scale;
        let cen_y0 = cen_start * scale;
        let cen_y1 = cen_end * scale;
        let cen_h = (cen_y1 - cen_y0).max(4.0);
        let q_h = total_h - cen_y1;

        let dark: Vec<(f32, f32)> = DARK_BANDS
            .iter()
            .filter(|(idx, _, _)| *idx == ci as u8)
            .map(|(_, s, e)| (*s * scale, (*e - *s) * scale))
            .collect();

        // SNP ticks (y_pos, color_hex)
        let tick_data: Vec<(f32, u32)> = snps
            .iter()
            .map(|s| {
                let y = s.position as f32 / 1_000_000.0 * scale;
                let c = if s.heterozygous {
                    0x3B82F6u32
                } else {
                    0x10B981u32
                };
                (y, c)
            })
            .collect();

        let c_arm_p = 0xD1D5DBu32;
        let c_arm_q = 0xE5E7EBu32;
        let c_cen_hex = 0xEF4444u32;
        let c_stalk = 0x9CA3AFu32;
        let c_dark = 0x6B7280u32;

        // ROH segments for this chromosome (for canvas overlay + stats)
        let roh_segs_detail: Vec<(f32, f32, u32)> = self
            .dna
            .analysis_ui
            .roh_segments
            .iter()
            .filter(|s| s.chromosome == chr)
            .map(|s| {
                let y0 = s.start_pos as f32 / 1_000_000.0 * scale;
                let y1 = s.end_pos as f32 / 1_000_000.0 * scale;
                (y0, (y1 - y0).max(3.0), s.category.color_hex())
            })
            .collect();
        let roh_total_mbp: f64 = self
            .dna
            .analysis_ui
            .roh_segments
            .iter()
            .filter(|s| s.chromosome == chr)
            .map(|s| s.length_mbp)
            .sum();
        let roh_pct = roh_total_mbp / total_mbp as f64 * 100.0;
        let roh_count_chr = roh_segs_detail.len();

        let chr_canvas = canvas(
            move |_, _, _| {},
            move |bounds, _, window, _| {
                let ox = bounds.origin.x + px(4.0);
                let oy = bounds.origin.y;

                if acro {
                    if cen_y0 > 1.0 {
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(ox, oy),
                                size: gpui::size(px(CEN_W2), px(cen_y0)),
                            },
                            rgb(c_stalk),
                        ));
                    }
                } else {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox, oy),
                            size: gpui::size(px(CHR_W), px(cen_y0)),
                        },
                        rgb(c_arm_p),
                    ));
                }

                window.paint_quad(gpui::fill(
                    gpui::Bounds {
                        origin: gpui::point(ox + px((CHR_W - CEN_W2) / 2.0), oy + px(cen_y0)),
                        size: gpui::size(px(CEN_W2), px(cen_h)),
                    },
                    rgb(c_cen_hex),
                ));

                if q_h > 0.0 {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox, oy + px(cen_y1)),
                            size: gpui::size(px(CHR_W), px(q_h)),
                        },
                        rgb(c_arm_q),
                    ));
                }

                for (band_y, band_h) in &dark {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox + px(1.0), oy + px(*band_y)),
                            size: gpui::size(px(CHR_W - 2.0), px(*band_h)),
                        },
                        rgb(c_dark),
                    ));
                }

                // ROH bands: 6px strip to the left of the chromosome body (before ox)
                for (ry0, rh, rcolor) in &roh_segs_detail {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox - px(8.0), oy + px(*ry0)),
                            size: gpui::size(px(6.0), px(*rh)),
                        },
                        rgb(*rcolor),
                    ));
                }

                for (y, color_hex) in &tick_data {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(ox + px(CHR_W + 2.0), oy + px(*y)),
                            size: gpui::size(px(10.0), px(1.5)),
                        },
                        rgb(*color_hex),
                    ));
                }
            },
        )
        .w(px(CHR_W + 26.0)) // +8 for ROH strip on left + gap
        .h(px(total_h));

        // Position labels every 50 Mbp
        let mut ruler = div().flex().flex_col().relative().h(px(total_h));
        let mut pos_mbp = 0.0f32;
        let step = if total_mbp > 200.0 {
            50.0f32
        } else if total_mbp > 100.0 {
            25.0
        } else {
            10.0
        };
        while pos_mbp <= total_mbp {
            let y_val = pos_mbp * scale;
            ruler = ruler.child(
                div()
                    .absolute()
                    .top(px(y_val - 5.0))
                    .left(px(0.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(format!("{:.0}", pos_mbp)),
            );
            pos_mbp += step;
        }

        // Selected SNP detail card
        let detail_card = self
            .dna
            .chr_ui
            .selected_snp_idx
            .and_then(|idx| self.dna.chr_ui.chr_snps.get(idx))
            .map(|snp| {
                let gt_color = genotype_color(&snp.genotype);
                let pos_full = format!(
                    "{} bp  ({:.4} Mbp)",
                    snp.position,
                    snp.position as f64 / 1_000_000.0
                );
                let zygosity = if snp.heterozygous {
                    "Heterocigoto"
                } else {
                    "Homocigoto"
                };
                div()
                    .p_2()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(theme.corner(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .child(snp.rsid.clone()),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .rounded(theme.corner(2.0))
                                    .bg(rgb(gt_color))
                                    .text_xs()
                                    .text_color(rgb(0xFFFFFF))
                                    .child(snp.genotype.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(detail_row_fn("Posición", &pos_full, theme))
                            .child(detail_row_fn("Cigosidad", zygosity, theme))
                            .child(detail_row_fn("Cromosoma", &chr, theme))
                            .when_some(snp.trait_name.clone(), |d, tn| {
                                d.child(detail_row_fn("Rasgo", &tn, theme))
                            })
                            .when_some(snp.effect.clone(), |d, eff| {
                                d.child(detail_row_fn("Efecto", &eff, theme))
                            }),
                    )
            });

        let _ = cx; // cx not needed after listeners are registered

        div()
            .size_full()
            .id("chr_detail_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col()
            .p_2()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(format!("Cromosoma {} — hg38", chr)),
            )
            // Statistics chips
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(stat_chip_fn(&format!("{total}"), "SNPs totales", theme))
                    .child(stat_chip_fn(
                        &format!("{:.1}%", het_pct),
                        "Heterocig.",
                        theme,
                    ))
                    .child(stat_chip_fn(&het_ct.to_string(), "Heterocigotos", theme))
                    .child(stat_chip_fn(&hom_ct.to_string(), "Homocigotos", theme))
                    .child(stat_chip_fn(&trait_ct.to_string(), "Con rasgo", theme))
                    .child(stat_chip_fn(
                        &format!("{:.1} Mbp", total_mbp),
                        "Tamaño",
                        theme,
                    ))
                    .when(self.dna.analysis_ui.roh_loaded, |d| {
                        d.child(stat_chip_fn(&roh_count_chr.to_string(), "ROH segs.", theme))
                            .child(stat_chip_fn(
                                &format!("{:.1} Mbp", roh_total_mbp),
                                "ROH total",
                                theme,
                            ))
                            .child(stat_chip_fn(&format!("{:.1}%", roh_pct), "ROH %", theme))
                    }),
            )
            // Chromosome visualization + ruler
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_start()
                    .child(div().w(px(30.0)).h(px(total_h)).relative().child(ruler))
                    .child(chr_canvas)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .pt_1()
                            .child(legend_dot_hex(0x10B981, "Homocigoto", theme))
                            .child(legend_dot_hex(0x3B82F6, "Heterocigoto", theme))
                            .child(legend_dot_hex(0xEF4444, "Centrómero", theme))
                            .child(legend_dot_hex(0x6B7280, "Banda oscura", theme))
                            .child(legend_dot_hex(0xFF5733, "ROH >10 Mbp", theme))
                            .child(legend_dot_hex(0xF59E0B, "ROH 5–10 Mbp", theme))
                            .child(legend_dot_hex(0xFCD34D, "ROH 2–5 Mbp", theme))
                            .child(legend_dot_hex(0xFEF9C3, "ROH 1.5–2 Mbp", theme)),
                    ),
            )
            .when_some(detail_card, |d, card| d.child(card))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.markers_detail_hint),
            )
            .into_any_element()
    }
}
