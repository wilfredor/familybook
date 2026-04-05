use gpui::{IntoElement, div, prelude::*, px, rgb};

use familybook::dna::clustering::CLUSTER_COLORS;
use crate::gui::messages::AppMessage;
use crate::gui::views::tree_helpers::find_person_lookup_matches;
use crate::gui::{GpuiRoot, i18n};

/// Colours for each kit slot (reuse cluster palette).
fn kit_color(idx: usize) -> gpui::Rgba {
    let hex = CLUSTER_COLORS[idx % CLUSTER_COLORS.len()];
    rgb(hex)
}

/// Chromosomes in display order.
const CHROM_ORDER: &[&str] = &[
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "X",
];

impl GpuiRoot {
    pub(crate) fn render_dna_compare(&mut self, cx: &mut gpui::Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_bg = theme.tokens.colors.bg.app;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_surface = theme.tokens.colors.bg.surface;
        let c_border = theme.tokens.colors.border.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_muted = theme.tokens.colors.text.disabled;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_accent = theme.tokens.colors.accent.default;

        let kits = self.dna.compare_ui.kits.clone();
        let kit_names = self.dna.compare_ui.kit_names.clone();
        let loading = self.dna.compare_ui.loading;
        let picker_open = self.dna.compare_ui.picker_open;
        let chr_filter = self.dna.compare_ui.chr_filter.clone();
        let can_add_more = kits.len() < 6;

        // ── Kit pill strip + add button ───────────────────────────────────────
        let picker_query_entity = self.dna.compare_ui.picker_query.clone();
        let picker_query_str = picker_query_entity.read(cx).content().trim().to_string();
        let picker_results = if picker_open && !picker_query_str.is_empty() {
            let all = self.explorer.person_lookup.clone();
            find_person_lookup_matches(&all, &picker_query_str, 8)
                .into_iter()
                .filter(|p| !kits.contains(&p.person_id))
                .take(6)
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        let mut kit_strip = div().flex().flex_wrap().gap_2().items_center();

        for (idx, name) in kit_names.iter().enumerate() {
            let color = kit_color(idx);
            let color_dim = gpui::Hsla {
                h: color.r * 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.15,
            };
            let _ = color_dim;
            kit_strip = kit_strip.child(
                div()
                    .id(("compare_kit_pill", idx))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(c_border)
                    .bg(c_surface)
                    .child(
                        div()
                            .w(px(8.0))
                            .h(px(8.0))
                            .rounded_full()
                            .bg(gpui::Hsla::from(color)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_primary)
                            .max_w(px(140.0))
                            .truncate()
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .id(("compare_kit_remove", idx))
                            .text_xs()
                            .text_color(c_muted)
                            .cursor_pointer()
                            .hover(|h| h.text_color(c_primary))
                            .child(t.dna_compare_remove_kit)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(AppMessage::RemoveCompareKit(idx), cx);
                            })),
                    ),
            );
        }

        if can_add_more {
            let add_btn = div()
                .id("compare_add_kit_btn")
                .px_2()
                .py_0p5()
                .rounded(px(12.0))
                .border_1()
                .border_color(c_accent)
                .text_xs()
                .text_color(c_accent)
                .cursor_pointer()
                .hover(|h| h.bg(c_hover))
                .child(t.dna_compare_add_kit)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.dna.compare_ui.picker_open = !this.dna.compare_ui.picker_open;
                    cx.notify();
                }));
            kit_strip = kit_strip.child(add_btn);
        } else {
            kit_strip = kit_strip.child(
                div()
                    .text_size(px(10.0))
                    .text_color(c_muted)
                    .child(t.dna_compare_max_kits),
            );
        }

        // ── Person picker dropdown ────────────────────────────────────────────
        let picker = if picker_open {
            let mut picker_div = div()
                .mt_1()
                .w(px(340.0))
                .bg(c_panel)
                .border_1()
                .border_color(c_border)
                .rounded(px(6.0))
                .shadow_md()
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .border_b_1()
                        .border_color(c_border)
                        .child(picker_query_entity.clone()),
                );

            if picker_results.is_empty() {
                picker_div = picker_div.child(
                    div()
                        .px_3()
                        .py_2()
                        .text_xs()
                        .text_color(c_muted)
                        .child(if picker_query_str.is_empty() {
                            t.dna_compare_pick_hint
                        } else {
                            "Sin resultados"
                        }),
                );
            } else {
                for (row_idx, person) in picker_results.iter().enumerate() {
                    let pid = person.person_id.clone();
                    let display_name = person
                        .name
                        .clone()
                        .unwrap_or_else(|| pid.clone());
                    let name_for_msg = display_name.clone();
                    picker_div = picker_div.child(
                        div()
                            .id(("compare_pick_row", row_idx))
                            .px_3()
                            .py_1p5()
                            .text_xs()
                            .text_color(c_secondary)
                            .cursor_pointer()
                            .hover(|h| h.bg(c_hover).text_color(c_primary))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().flex_1().min_w_0().truncate().child(display_name))
                            .child(
                                div()
                                    .text_size(px(9.0))
                                    .text_color(c_muted)
                                    .child(pid.clone()),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::AddCompareKit {
                                        person_id: pid.clone(),
                                        name: name_for_msg.clone(),
                                    },
                                    cx,
                                );
                            })),
                    );
                }
            }

            picker_div.into_any_element()
        } else {
            div().into_any_element()
        };

        // ── Empty state ───────────────────────────────────────────────────────
        if kits.is_empty() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_bg)
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .bg(c_panel)
                        .border_b_1()
                        .border_color(c_border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(kit_strip)
                        .child(picker),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .max_w(px(400.0))
                                .text_sm()
                                .text_color(c_muted)
                                .text_center()
                                .child(t.dna_compare_no_kits),
                        ),
                )
                .into_any_element();
        }

        // ── Summary cards (total cM + segment count per kit) ──────────────────
        let mut summary_strip = div().flex().flex_wrap().gap_3();
        for (idx, name) in kit_names.iter().enumerate() {
            let color = gpui::Hsla::from(kit_color(idx));
            let (total_cm, seg_count) = if loading {
                (0.0f64, 0usize)
            } else {
                let pid = &kits[idx];
                self.dna
                    .compare_ui
                    .segments
                    .iter()
                    .filter(|s| &s.person_id == pid)
                    .fold((0.0f64, 0usize), |(cm, n), s| (cm + s.centimorgans, n + 1))
            };

            summary_strip = summary_strip.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .px_3()
                    .py_2()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(c_border)
                    .bg(c_surface)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(color))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_primary)
                                    .max_w(px(120.0))
                                    .truncate()
                                    .child(name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(c_muted)
                                            .child(t.dna_compare_summary_total_cm),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(c_primary)
                                            .child(if loading {
                                                "…".to_string()
                                            } else {
                                                format!("{:.0}", total_cm)
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(c_muted)
                                            .child(t.dna_compare_summary_segments),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(c_primary)
                                            .child(if loading {
                                                "…".to_string()
                                            } else {
                                                seg_count.to_string()
                                            }),
                                    ),
                            ),
                    ),
            );
        }

        // ── Chromosome filter pills ───────────────────────────────────────────
        let chrs_present: std::collections::HashSet<String> = self
            .dna
            .compare_ui
            .segments
            .iter()
            .map(|s| s.chromosome.clone())
            .collect();

        let mut chr_bar = div().flex().flex_wrap().gap_1();
        // "Todos"
        let all_active = chr_filter.is_none();
        chr_bar = chr_bar.child(
            div()
                .id("compare_chr_all")
                .px_2()
                .py_0p5()
                .rounded(px(4.0))
                .text_xs()
                .cursor_pointer()
                .when(all_active, |d| d.bg(c_accent).text_color(gpui::white()))
                .when(!all_active, |d| {
                    d.text_color(c_secondary).hover(|h| h.bg(c_hover))
                })
                .child(t.dna_compare_all_chrs)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(AppMessage::SetCompareChrFilter(None), cx);
                })),
        );

        for (chr_idx, chr_label) in CHROM_ORDER.iter().enumerate() {
            let chr_str = chr_label.to_string();
            if !chrs_present.contains(&chr_str) {
                continue;
            }
            let is_active = chr_filter.as_deref() == Some(*chr_label);
            let chr_owned = chr_str.clone();
            chr_bar = chr_bar.child(
                div()
                    .id(("compare_chr", chr_idx))
                    .px_2()
                    .py_0p5()
                    .rounded(px(4.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(is_active, |d| d.bg(c_accent).text_color(gpui::white()))
                    .when(!is_active, |d| {
                        d.text_color(c_secondary).hover(|h| h.bg(c_hover))
                    })
                    .child(chr_str)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            AppMessage::SetCompareChrFilter(Some(chr_owned.clone())),
                            cx,
                        );
                    })),
            );
        }

        // ── Segment table ─────────────────────────────────────────────────────
        let visible_segs: Vec<_> = self
            .dna
            .compare_ui
            .segments
            .iter()
            .filter(|s| {
                chr_filter
                    .as_deref()
                    .map(|c| s.chromosome == c)
                    .unwrap_or(true)
            })
            .collect();

        // Header row
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .child(
                div()
                    .w(px(40.0))
                    .text_size(px(10.0))
                    .text_color(c_muted)
                    .child(t.dna_compare_col_chr),
            )
            .child(
                div()
                    .w(px(80.0))
                    .text_size(px(10.0))
                    .text_color(c_muted)
                    .child(t.dna_compare_col_start),
            )
            .child(
                div()
                    .w(px(80.0))
                    .text_size(px(10.0))
                    .text_color(c_muted)
                    .child(t.dna_compare_col_end),
            )
            .child(
                div()
                    .w(px(60.0))
                    .text_size(px(10.0))
                    .text_color(c_muted)
                    .child(t.dna_compare_col_cm),
            );

        for (idx, name) in kit_names.iter().enumerate() {
            let color = gpui::Hsla::from(kit_color(idx));
            header = header.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(color))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c_muted)
                            .truncate()
                            .child(name.clone()),
                    ),
            );
        }

        let mut table_rows = div().flex().flex_col();
        if loading {
            table_rows = table_rows.child(
                div()
                    .px_3()
                    .py_4()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_compare_loading),
            );
        } else if visible_segs.is_empty() {
            table_rows = table_rows.child(
                div()
                    .px_3()
                    .py_4()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_compare_no_data),
            );
        } else {
            for (row_idx, seg) in visible_segs.iter().enumerate().take(500) {
                let bg = if row_idx % 2 == 1 {
                    c_surface
                } else {
                    c_bg
                };
                let kit_idx = kits.iter().position(|k| k == &seg.person_id);
                let row_accent = kit_idx
                    .map(|i| gpui::Hsla::from(kit_color(i)))
                    .unwrap_or(c_muted);
                let _ = row_accent;

                let start_mb = seg.start_pos as f64 / 1_000_000.0;
                let end_mb = seg.end_pos as f64 / 1_000_000.0;

                let mut row = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_0p5()
                    .bg(bg)
                    .text_xs()
                    .child(
                        div()
                            .w(px(40.0))
                            .text_color(c_secondary)
                            .child(seg.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_color(c_muted)
                            .child(format!("{:.2}", start_mb)),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_color(c_muted)
                            .child(format!("{:.2}", end_mb)),
                    )
                    .child(
                        div()
                            .w(px(60.0))
                            .text_color(c_secondary)
                            .child(format!("{:.1}", seg.centimorgans)),
                    );

                // Kit columns: dot if this kit owns the segment, dash otherwise
                for (idx, pid) in kits.iter().enumerate() {
                    let has_seg = &seg.person_id == pid;
                    let color = gpui::Hsla::from(kit_color(idx));
                    row = row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .child(if has_seg {
                                div()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .rounded_full()
                                    .bg(color)
                                    .into_any_element()
                            } else {
                                div()
                                    .text_size(px(10.0))
                                    .text_color(c_muted)
                                    .child("–")
                                    .into_any_element()
                            }),
                    );
                }

                table_rows = table_rows.child(row);
            }

            if visible_segs.len() > 500 {
                table_rows = table_rows.child(
                    div()
                        .px_3()
                        .py_2()
                        .text_size(px(10.0))
                        .text_color(c_muted)
                        .child(format!(
                            "Mostrando 500 de {} segmentos",
                            visible_segs.len()
                        )),
                );
            }
        }

        // ── Assemble ──────────────────────────────────────────────────────────
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_bg)
            // Top toolbar
            .child(
                div()
                    .px_4()
                    .py_3()
                    .bg(c_panel)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(kit_strip)
                    .child(picker),
            )
            // Summary cards
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(c_border)
                    .child(summary_strip),
            )
            // Chr filter
            .child(
                div()
                    .px_4()
                    .py_2()
                    .bg(c_panel)
                    .border_b_1()
                    .border_color(c_border)
                    .child(chr_bar),
            )
            // Table
            .child(
                div()
                    .id("compare-table-scroll")
                    .flex_1()
                    .overflow_scroll()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(table_rows),
            )
            .into_any_element()
    }
}
