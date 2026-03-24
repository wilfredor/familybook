use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use crate::gui::GpuiRoot;
use crate::gui::views::tree::find_person_lookup_matches;

pub(crate) fn dna_flag_row(label: &str, value: bool) -> impl IntoElement {
    let (text, color) = if value {
        ("Disponible", rgb(0x98C379))
    } else {
        ("No disponible", rgb(0x9CA3AF))
    };
    div()
        .flex()
        .gap_2()
        .text_xs()
        .child(
            div()
                .w(px(180.0))
                .text_color(rgb(0x828997))
                .child(label.to_string()),
        )
        .child(div().text_color(color).child(text))
}

impl GpuiRoot {
    pub(crate) fn render_dna(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let loaded = self.dna_loaded;
        let loading = self.dna_loading;
        let picker_open = self.dna_person_picker_open;
        let can_load = self.person_detail.is_some();
        let person_name = self
            .dna_person_id
            .as_ref()
            .and_then(|pid| self.person_lookup.iter().find(|p| &p.person_id == pid))
            .and_then(|p| p.name.clone())
            .or_else(|| self.dna_person_id.clone())
            .unwrap_or_else(|| "Ninguna".to_string());

        // Living-only lookup for picker
        let living_people: Vec<_> = self
            .person_lookup
            .iter()
            .filter(|p| p.death_date.is_none())
            .cloned()
            .collect();

        let search_query = self.dna_person_search.read(cx).content().trim().to_string();
        let search_matches = if picker_open && !search_query.is_empty() {
            find_person_lookup_matches(&living_people, &search_query, 8)
        } else {
            Vec::new()
        };
        let dna_search_input = self.dna_person_search.clone();

        let mut header_col = div()
            .p_3()
            .bg(rgb(0x21252B))
            .border_color(rgb(0x3E4451))
            .flex()
            .flex_col()
            .gap_2();

        // Top row: label + current name + Cambiar button
        header_col = header_col.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_sm().text_color(rgb(0x828997)).child("Persona:"))
                .child(div().text_sm().text_color(rgb(0xABB2BF)).child(person_name))
                .child(
                    div()
                        .id("dna_change_person_btn")
                        .px_2()
                        .py_1()
                        .border_1()
                        .border_color(rgb(0x3E4451))
                        .bg(if picker_open {
                            rgb(0x2C313C)
                        } else {
                            rgb(0x21252B)
                        })
                        .text_xs()
                        .text_color(rgb(0x61AFEF))
                        .cursor_pointer()
                        .hover(|h| h.bg(rgb(0x2C313C)))
                        .child(if picker_open { "✕ Cerrar" } else { "Cambiar" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dna_person_picker_open = !this.dna_person_picker_open;
                            if !this.dna_person_picker_open {
                                this.dna_person_search.update(cx, |i, _| i.set_content(""));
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
                .bg(rgb(0x282C34))
                .border_1()
                .border_color(rgb(0x3E4451))
                .rounded(px(4.0))
                .child(dna_search_input.clone());

            if search_query.is_empty() {
                picker = picker.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x5C6370))
                        .child("Escribe un nombre para buscar personas vivas..."),
                );
            } else if search_matches.is_empty() {
                picker = picker.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x5C6370))
                        .child("Sin coincidencias entre personas vivas."),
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
                            .text_color(rgb(0xABB2BF))
                            .cursor_pointer()
                            .hover(|h| h.bg(rgb(0x2C313C)).text_color(rgb(0x61AFEF)))
                            .child(cname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dna_person_picker_open = false;
                                this.dna_person_search.update(cx, |i, _| i.set_content(""));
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
            .bg(rgb(0x21252B))
            .border_color(rgb(0x3E4451))
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .child(div().text_xs().text_color(rgb(0x828997)).child("Importar:"))
            .child(
                div()
                    .id("dna_import_segments_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(rgb(0x3E4451))
                    .bg(rgb(0x21252B))
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| d.text_color(rgb(0x5C6370)))
                    .when(can_load && !loading, |d| {
                        d.text_color(rgb(0x61AFEF)).hover(|h| h.bg(rgb(0x2C313C)))
                    })
                    .child("Segmentos")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna_loading || this.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_segments(cx) {
                            this.set_error(format!("importar segmentos ADN: {err:#}"));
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
                    .border_color(rgb(0x3E4451))
                    .bg(rgb(0x21252B))
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| d.text_color(rgb(0x5C6370)))
                    .when(can_load && !loading, |d| {
                        d.text_color(rgb(0x61AFEF)).hover(|h| h.bg(rgb(0x2C313C)))
                    })
                    .child("SNPs raw")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna_loading || this.person_detail.is_none() {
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
                    .border_color(rgb(0x3E4451))
                    .bg(rgb(0x21252B))
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| d.text_color(rgb(0x5C6370)))
                    .when(can_load && !loading, |d| {
                        d.text_color(rgb(0x61AFEF)).hover(|h| h.bg(rgb(0x2C313C)))
                    })
                    .child("Etnicidad")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna_loading || this.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_ethnicity(cx) {
                            this.set_error(format!("importar etnicidad ADN: {err:#}"));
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
                    .border_color(rgb(0x3E4451))
                    .bg(rgb(0x21252B))
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| d.text_color(rgb(0x5C6370)))
                    .when(can_load && !loading, |d| {
                        d.text_color(rgb(0x61AFEF)).hover(|h| h.bg(rgb(0x2C313C)))
                    })
                    .child("Haplogrupos")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna_loading || this.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_haplogroups(cx) {
                            this.set_error(format!("importar haplogrupos ADN: {err:#}"));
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
                    .border_color(rgb(0x3E4451))
                    .bg(rgb(0x21252B))
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| d.text_color(rgb(0x5C6370)))
                    .when(can_load && !loading, |d| {
                        d.text_color(rgb(0x61AFEF)).hover(|h| h.bg(rgb(0x2C313C)))
                    })
                    .child("Matches")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna_loading || this.person_detail.is_none() {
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
                .bg(rgb(0x282C34))
                .child(header)
                .child(import_row)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(rgb(0x5C6370)).child(if loading {
                            "Cargando datos de ADN..."
                        } else {
                            "No hay datos de ADN cargados. Selecciona una persona en Personas y pulsa 'Cargar ADN'."
                        })),
                )
                .into_any_element();
        }

        let tab = self.dna_tab;
        let tabs: [(u8, &str); 6] = [
            (0u8, "Resumen"),
            (1u8, "Etnicidad"),
            (2u8, "Coincidencias"),
            (3u8, "Pintor"),
            (4u8, "Haplogrupos"),
            (5u8, "Rasgos"),
        ];
        let mut tab_bar = div()
            .flex()
            .flex_row()
            .gap_1()
            .px_3()
            .py_1()
            .bg(rgb(0x282C34))
            .border_color(rgb(0x3E4451));
        for (idx, label) in tabs {
            let is_active = tab == idx;
            tab_bar = tab_bar.child(
                div()
                    .id(("dna_tab", idx as usize))
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .when(is_active, |d| d.bg(rgb(0x61AFEF)).text_color(rgb(0x1D2126)))
                    .when(!is_active, |d| {
                        d.bg(rgb(0x21252B))
                            .text_color(rgb(0x9DA5B4))
                            .border_1()
                            .border_color(rgb(0x3E4451))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dna_tab = idx;
                        cx.notify();
                    })),
            );
        }

        let content: gpui::AnyElement = match self.dna_tab {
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
            .bg(rgb(0x282C34))
            .child(header)
            .child(import_row)
            .child(tab_bar)
            .child(div().flex_grow().overflow_hidden().child(content))
            .into_any_element()
    }

    pub(crate) fn render_dna_summary(&self) -> impl IntoElement {
        let summary = self.dna_summary.as_ref();
        let mut col = div()
            .size_full()
            .id("dna_summary_scroll")
            .overflow_scroll()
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
                        .text_color(rgb(0x9DA5B4))
                        .child(format!("Fuente: {source_str}")),
                )
                .child(dna_flag_row("Segmentos de ADN", s.has_segments))
                .child(dna_flag_row("SNPs raw", s.has_raw_snps))
                .child(dna_flag_row("Etnicidad", s.has_ethnicity))
                .child(dna_flag_row("Haplogrupos", s.has_haplogroups))
                .child(dna_flag_row("Coincidencias", s.has_matches));
        } else {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin datos de resumen."),
            );
        }

        col
    }

    pub(crate) fn render_dna_ethnicity(&self) -> impl IntoElement {
        let mut col = div()
            .size_full()
            .id("dna_eth_scroll")
            .overflow_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_1();

        let Some(eth) = self.dna_ethnicity.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin datos de etnicidad."),
            );
        };

        if eth.items.is_empty() {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin datos de etnicidad."),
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
                            .text_color(rgb(0x9DA5B4))
                            .child(item.region.clone()),
                    )
                    .child(div().h(px(12.0)).w(px(bar_w)).bg(rgb(0x61AFEF)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x828997))
                            .child(format!("{:.1}%", item.percentage)),
                    ),
            );
        }

        col
    }

    pub(crate) fn render_dna_matches(&self) -> impl IntoElement {
        let mut col = div()
            .size_full()
            .id("dna_matches_scroll")
            .overflow_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_1();

        let Some(matches) = self.dna_matches.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin datos de coincidencias."),
            );
        };

        if matches.items.is_empty() {
            return col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin coincidencias de ADN."),
            );
        }

        col = col.child(
            div()
                .text_sm()
                .text_color(rgb(0x9DA5B4))
                .child(format!("{} coincidencias", matches.items.len())),
        );

        for m in matches.items.iter().take(100) {
            let cm = m.total_cm.map(|v| format!("{v:.1} cM")).unwrap_or_default();
            let rel = m.predicted_relationship.clone().unwrap_or_default();
            let side = m.side.clone().unwrap_or_default();
            col = col.child(
                div()
                    .p_2()
                    .bg(rgb(0x21252B))
                    .border_1()
                    .border_color(rgb(0x3E4451))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0xABB2BF))
                            .child(m.match_name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .text_xs()
                            .text_color(rgb(0x828997))
                            .when(!cm.is_empty(), |d| d.child(cm))
                            .when(!rel.is_empty(), |d| d.child(format!("· {rel}")))
                            .when(!side.is_empty(), |d| d.child(format!("· {side}"))),
                    ),
            );
        }

        col
    }

    pub(crate) fn render_dna_painter(&self) -> impl IntoElement {
        let Some(painter) = self.dna_painter.as_ref() else {
            return div()
                .p_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x5C6370))
                        .child("Sin datos de segmentos."),
                )
                .into_any_element();
        };

        if painter.segments.is_empty() {
            return div()
                .p_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x5C6370))
                        .child("Sin segmentos de ADN para pintar."),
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
                            .text_color(rgb(0x9DA5B4))
                            .child(entry.label.clone()),
                    ),
            );
        }
        rows = rows.child(legend_row);
        rows = rows.child(
            div()
                .text_xs()
                .text_color(rgb(0x828997))
                .mb_2()
                .child(format!("{} segmentos totales", painter.segments.len())),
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

            let chrom_bar = canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    // background
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: bounds.origin,
                            size: gpui::size(px(bar_w), px(BAR_H)),
                        },
                        rgb(0x3E4451),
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
                            .text_color(rgb(0x828997))
                            .child(*chrom),
                    )
                    .child(chrom_bar),
            );
        }

        rows.into_any_element()
    }

    pub(crate) fn render_dna_haplogroups(&self) -> impl IntoElement {
        let mut col = div()
            .size_full()
            .id("dna_haplo_scroll")
            .overflow_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        let Some(haplo) = self.dna_haplogroups.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin datos de haplogrupos."),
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
                            .child("Haplogrupo Y (línea paterna)"),
                    )
                    .child(div().text_2xl().text_color(rgb(0x61AFEF)).child(y)),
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
                            .child("Haplogrupo mt (línea materna)"),
                    )
                    .child(div().text_2xl().text_color(rgb(0xE06C75)).child(mt)),
            );

        if let Some(updated) = &haplo.updated_at {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(rgb(0x5C6370))
                    .child(format!("Actualizado: {updated}")),
            );
        }

        col
    }

    pub(crate) fn render_dna_traits(&self) -> impl IntoElement {
        let mut col = div()
            .size_full()
            .id("dna_traits_scroll")
            .overflow_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        let Some(traits) = self.dna_traits.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("Sin datos de rasgos genéticos."),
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
                        .child(format!("{title} ({})", items.len())),
                );

            if items.is_empty() {
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x5C6370))
                        .child("Sin rasgos detectados."),
                );
            } else {
                for item in items.iter().take(24) {
                    panel = panel.child(
                        div()
                            .py_0p5()
                            .border_b_1()
                            .border_color(rgb(0x2C313C))
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().text_xs().text_color(rgb(0xABB2BF)).child(format!(
                                "{} · {} ({})",
                                item.trait_name, item.effect, item.rsid
                            )))
                            .child(div().text_xs().text_color(rgb(0x828997)).child(format!(
                                "Genotipo {} · copias {}",
                                item.genotype, item.copies
                            ))),
                    );
                }
            }

            col = col.child(panel);
        }

        col = col
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0x5C6370))
                    .child(format!("Aviso salud: {}", traits.disclaimers.health)),
            )
            .child(div().text_xs().text_color(rgb(0x5C6370)).child(format!(
                "Aviso comportamiento: {}",
                traits.disclaimers.behavior
            )));

        col
    }
}
