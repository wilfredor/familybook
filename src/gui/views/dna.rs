use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::AppTheme;
use crate::gui::views::tree::find_person_lookup_matches;

pub(crate) fn dna_flag_row(label: &str, value: bool, theme: &AppTheme, t: &'static i18n::Translations) -> impl IntoElement {
    let (text, color) = if value {
        (t.dna_available, theme.tokens.colors.status.success)
    } else {
        (t.dna_unavailable, theme.tokens.colors.text.secondary)
    };
    div()
        .flex()
        .gap_2()
        .text_xs()
        .child(
            div()
                .w(px(180.0))
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
        .child(div().text_color(color).child(text))
}

impl GpuiRoot {
    pub(crate) fn render_dna(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let loaded = self.dna.loaded;
        let loading = self.dna.loading;
        let picker_open = self.dna.person_picker_open;
        let can_load = self.explorer.person_detail.is_some();
        let person_name = self
            .dna.person_id
            .as_ref()
            .and_then(|pid| self.explorer.person_lookup.iter().find(|p| &p.person_id == pid))
            .and_then(|p| p.name.clone())
            .or_else(|| self.dna.person_id.clone())
            .unwrap_or_else(|| "None".to_string());

        // Living-only lookup for picker
        let living_people: Vec<_> = self
            .explorer.person_lookup
            .iter()
            .filter(|p| p.death_date.is_none())
            .cloned()
            .collect();

        let search_query = self.dna.person_search.read(cx).content().trim().to_string();
        let search_matches = if picker_open && !search_query.is_empty() {
            find_person_lookup_matches(&living_people, &search_query, 8)
        } else {
            Vec::new()
        };
        let dna_search_input = self.dna.person_search.clone();

        let mut header_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_col()
            .gap_2();

        // Top row: label + current name + Cambiar button
        header_col = header_col.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(t.dna_person),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(person_name),
                )
                .child(
                    div()
                        .id("dna_change_person_btn")
                        .px_2()
                        .py_1()
                        .border_1()
                        .border_color(theme.tokens.colors.border.default)
                        .bg(if picker_open {
                            theme.tokens.colors.bg.hover
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .text_xs()
                        .text_color(theme.tokens.colors.accent.default)
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .child(if picker_open { "✕" } else { t.dna_change })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dna.person_picker_open = !this.dna.person_picker_open;
                            if !this.dna.person_picker_open {
                                this.dna.person_search.update(cx, |i, _| i.set_content(""));
                            }
                            cx.notify();
                        })),
                ),
        );

        // Picker panel (only when open)
        if picker_open {
            let mut picker = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .bg(theme.tokens.colors.bg.app)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(px(4.0))
                .child(dna_search_input.clone());

            if search_query.is_empty() {
                picker = picker.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child("Type a name to search living people..."),
                );
            } else if search_matches.is_empty() {
                picker = picker.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_no_matches),
                );
            } else {
                for (i, candidate) in search_matches.iter().enumerate() {
                    let cname = candidate
                        .name
                        .clone()
                        .unwrap_or_else(|| candidate.person_id.clone());
                    let cpid = candidate.person_id.clone();
                    picker = picker.child(
                        div()
                            .id(SharedString::from(format!("dna_pick_{i}")))
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.primary)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.accent.default)
                            })
                            .child(cname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dna.person_picker_open = false;
                                this.dna.person_search.update(cx, |i, _| i.set_content(""));
                                this.load_dna_for_person(cpid.clone(), cx);
                            })),
                    );
                }
            }

            header_col = header_col.child(picker);
        }

        let header = header_col;

        let import_row = div()
            .px_3()
            .py_2()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.dna_import),
            )
            .child(
                div()
                    .id("dna_import_segments_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Segmentos")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_segments(cx) {
                            this.set_error(format!("import DNA segments: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_raw_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("SNPs raw")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_raw_snps(cx) {
                            this.set_error(format!("importar SNPs raw: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_ethnicity_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child(t.dna_ethnicity_section)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_ethnicity(cx) {
                            this.set_error(format!("import DNA ethnicity: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_haplogroups_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Haplogrupos")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_haplogroups(cx) {
                            this.set_error(format!("import DNA haplogroups: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_matches_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Matches")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_matches(cx) {
                            this.set_error(format!("importar matches ADN: {err:#}"));
                        }
                        cx.notify();
                    })),
            );

        if !loaded {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(theme.tokens.colors.bg.app)
                .child(header)
                .child(import_row)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(theme.tokens.colors.text.disabled).child(if loading {
                            "Loading DNA data..."
                        } else {
                            "No DNA data loaded. Select a person in People and click 'Load DNA'."
                        })),
                )
                .into_any_element();
        }

        let tab = self.dna.tab;
        let tabs: [(u8, &str); 6] = [
            (0u8, t.dna_tab_summary),
            (1u8, t.dna_tab_ethnicity),
            (2u8, t.dna_tab_matches),
            (3u8, t.dna_tab_painter),
            (4u8, t.dna_tab_haplogroups),
            (5u8, t.dna_tab_traits),
        ];
        let mut tab_bar = div()
            .flex()
            .flex_row()
            .gap_1()
            .px_3()
            .py_1()
            .bg(theme.tokens.colors.bg.app)
            .border_color(theme.tokens.colors.border.default);
        for (idx, label) in tabs {
            let is_active = tab == idx;
            tab_bar = tab_bar.child(
                div()
                    .id(("dna_tab", idx as usize))
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .when(is_active, |d| {
                        d.bg(theme.tokens.colors.accent.default)
                            .text_color(theme.tokens.colors.text.inverse)
                    })
                    .when(!is_active, |d| {
                        d.bg(theme.tokens.colors.bg.panel)
                            .text_color(theme.tokens.colors.text.secondary)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dna.tab = idx;
                        cx.notify();
                    })),
            );
        }

        let content: gpui::AnyElement = match self.dna.tab {
            0 => self.render_dna_summary().into_any_element(),
            1 => self.render_dna_ethnicity().into_any_element(),
            2 => self.render_dna_matches().into_any_element(),
            3 => self.render_dna_painter().into_any_element(),
            4 => self.render_dna_haplogroups().into_any_element(),
            5 => self.render_dna_traits().into_any_element(),
            _ => div().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(header)
            .child(import_row)
            .child(tab_bar)
            .child(div().flex_grow().overflow_hidden().child(content))
            .into_any_element()
    }

    pub(crate) fn render_dna_summary(&self) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let summary = self.dna.summary.as_ref();
        let mut col = div()
            .size_full()
            .id("dna_summary_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        if let Some(s) = summary {
            let source_str = s
                .source
                .clone()
                .unwrap_or_else(|| "Desconocida".to_string());
            col = col
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(format!("Fuente: {source_str}")),
                )
                .child(dna_flag_row("DNA Segments", s.has_segments, theme, t))
                .child(dna_flag_row("SNPs raw", s.has_raw_snps, theme, t))
                .child(dna_flag_row("Ethnicity", s.has_ethnicity, theme, t))
                .child(dna_flag_row("Haplogroups", s.has_haplogroups, theme, t))
                .child(dna_flag_row("Matches", s.has_matches, theme, t));
        } else {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No summary data."),
            );
        }

        col
    }

    pub(crate) fn render_dna_ethnicity(&self) -> impl IntoElement {
        let theme = &self.theme;
        let mut col = div()
            .size_full()
            .id("dna_eth_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_1();

        let Some(eth) = self.dna.ethnicity.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No ethnicity data."),
            );
        };

        if eth.items.is_empty() {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No ethnicity data."),
            );
            return col;
        }

        for item in &eth.items {
            let bar_w = (item.percentage * 2.5).clamp(2.0, 250.0) as f32;
            col = col.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .py_0p5()
                    .child(
                        div()
                            .w(px(180.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(item.region.clone()),
                    )
                    .child(
                        div()
                            .h(px(12.0))
                            .w(px(bar_w))
                            .bg(theme.tokens.colors.accent.default),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{:.1}%", item.percentage)),
                    ),
            );
        }

        col
    }

    pub(crate) fn render_dna_matches(&self) -> impl IntoElement {
        let theme = &self.theme;
        let mut col = div()
            .size_full()
            .id("dna_matches_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_1();

        let Some(matches) = self.dna.matches.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No match data."),
            );
        };

        if matches.items.is_empty() {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No DNA matches."),
            );
        }

        col = col.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.secondary)
                .child(format!("{} matches", matches.items.len())),
        );

        for m in matches.items.iter().take(100) {
            let cm = m.total_cm.map(|v| format!("{v:.1} cM")).unwrap_or_default();
            let rel = m.predicted_relationship.clone().unwrap_or_default();
            let side = m.side.clone().unwrap_or_default();
            col = col.child(
                div()
                    .p_2()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(m.match_name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .when(!cm.is_empty(), |d| d.child(cm))
                            .when(!rel.is_empty(), |d| d.child(format!("· {rel}")))
                            .when(!side.is_empty(), |d| d.child(format!("· {side}"))),
                    ),
            );
        }

        col
    }

    pub(crate) fn render_dna_painter(&self) -> impl IntoElement {
        let theme = &self.theme;
        let Some(painter) = self.dna.painter.as_ref() else {
            return div()
                .p_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child("No segment data."),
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
                        .child("No DNA segments to render."),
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
            .scrollbar_width(gpui::px(8.0))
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

    pub(crate) fn render_dna_haplogroups(&self) -> impl IntoElement {
        let theme = &self.theme;
        let mut col = div()
            .size_full()
            .id("dna_haplo_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        let Some(haplo) = self.dna.haplogroups.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No haplogroup data."),
            );
        };

        let y = haplo
            .y_haplogroup
            .clone()
            .unwrap_or_else(|| "—".to_string());
        let mt = haplo
            .mt_haplogroup
            .clone()
            .unwrap_or_else(|| "—".to_string());

        col = col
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
                            .child("Y haplogroup (paternal line)"),
                    )
                    .child(
                        div()
                            .text_2xl()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(y),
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
                            .child("mt haplogroup (maternal line)"),
                    )
                    .child(
                        div()
                            .text_2xl()
                            .text_color(theme.tokens.colors.status.error)
                            .child(mt),
                    ),
            );

        if let Some(updated) = &haplo.updated_at {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(format!("Actualizado: {updated}")),
            );
        }

        col
    }

    pub(crate) fn render_dna_traits(&self) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let mut col = div()
            .size_full()
            .id("dna_traits_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        let Some(traits) = self.dna.traits.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No genetic trait data."),
            );
        };

        let sections = [
            ("Salud", &traits.categories.health),
            ("Fisico", &traits.categories.physical),
            ("Comportamiento", &traits.categories.behavior),
        ];

        for (title, items) in sections {
            let mut panel = div()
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
                        .child(format!("{title} ({})", items.len())),
                );

            if items.is_empty() {
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_no_traits),
                );
            } else {
                for item in items.iter().take(24) {
                    panel = panel.child(
                        div()
                            .py_0p5()
                            .border_b_1()
                            .border_color(theme.tokens.colors.bg.hover)
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(format!(
                                        "{} · {} ({})",
                                        item.trait_name, item.effect, item.rsid
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!(
                                        "Genotipo {} · copias {}",
                                        item.genotype, item.copies
                                    )),
                            ),
                    );
                }
            }

            col = col.child(panel);
        }

        col = col
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(format!("Aviso salud: {}", traits.disclaimers.health)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(format!(
                        "Aviso comportamiento: {}",
                        traits.disclaimers.behavior
                    )),
            );

        col
    }
}
