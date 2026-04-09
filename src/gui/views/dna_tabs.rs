use gpui::{IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(crate) fn render_dna_haplogroups(&self) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let mut col = div()
            .size_full()
            .id("dna_haplo_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        let Some(haplo) = self.dna.haplogroups.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.dna_no_haplogroup),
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
                            .child(t.dna_y_hap_label),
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
                            .child(t.dna_mt_hap_label),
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
            .scrollbar_width(gpui::px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        let Some(traits) = self.dna.traits.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.dna_no_genetic_traits),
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

    pub(crate) fn render_dna_ethnicity(&self) -> impl IntoElement {
        use super::dna_summary::region_color;

        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let bg_app = theme.tokens.colors.bg.app;

        let col = div().size_full().flex().flex_col().bg(bg_app);

        let Some(eth) = self.dna.ethnicity.as_ref() else {
            return col.child(
                div()
                    .flex_grow()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(c_dis)
                            .child(t.dna_no_ethnicity_data),
                    ),
            );
        };

        if eth.items.is_empty() {
            return col.child(
                div()
                    .flex_grow()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(c_dis)
                            .child(t.dna_no_ethnicity_data),
                    ),
            );
        }

        // ── Stats strip ───────────────────────────────────────────────────────
        let total_pct: f64 = eth.items.iter().map(|i| i.percentage).sum();
        let region_count = eth.items.len();

        let stats = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_3()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(format!("{region_count} regiones")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(format!("Total: {total_pct:.1}%")),
            );

        // ── Table header ──────────────────────────────────────────────────────
        let header = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_2()
            .text_xs()
            .text_color(c_muted)
            .child(div().flex_1().child(t.col_region))
            .child(div().w(gpui::px(200.0)).child(t.col_composition))
            .child(div().w(gpui::px(50.0)).child("%"))
            .child(div().w(gpui::px(60.0)).child(t.col_reference));

        // ── Rows ──────────────────────────────────────────────────────────────
        let max_pct = eth
            .items
            .iter()
            .map(|i| i.percentage)
            .fold(0.0_f64, f64::max)
            .max(1.0);

        let mut rows = div()
            .id("dna_eth_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col();

        for (i, item) in eth.items.iter().enumerate() {
            let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
            let color = region_color(&item.region);
            let bar_w = (item.percentage / max_pct * 190.0).max(2.0) as f32;
            let pct_str = format!("{:.1}%", item.percentage);
            let ref_panel = item.reference_panel.as_deref().unwrap_or("—");
            let ref_disp = if ref_panel.len() > 10 {
                format!("{}…", &ref_panel[..9])
            } else {
                ref_panel.to_string()
            };

            rows = rows.child(
                div()
                    .px_3()
                    .py_1()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    // Region name with colour dot
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .w(gpui::px(10.0))
                                    .h(gpui::px(10.0))
                                    .rounded_full()
                                    .bg(gpui::Rgba::from(gpui::rgb(color))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_primary)
                                    .child(item.region.clone()),
                            ),
                    )
                    // Bar
                    .child(
                        div()
                            .w(gpui::px(200.0))
                            .h(gpui::px(10.0))
                            .rounded(gpui::px(2.0))
                            .bg(gpui::Rgba::from(gpui::rgb(0xE5E7EBu32)))
                            .child(
                                div()
                                    .h(gpui::px(10.0))
                                    .w(gpui::px(bar_w))
                                    .rounded(gpui::px(2.0))
                                    .bg(gpui::Rgba::from(gpui::rgb(color))),
                            ),
                    )
                    // Percentage
                    .child(
                        div()
                            .w(gpui::px(50.0))
                            .text_xs()
                            .text_color(c_accent)
                            .child(pct_str),
                    )
                    // Reference panel
                    .child(
                        div()
                            .w(gpui::px(60.0))
                            .text_xs()
                            .text_color(c_dis)
                            .child(ref_disp),
                    ),
            );
        }

        // ── Legend ────────────────────────────────────────────────────────────
        let legend = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .child(legend_dot(0x3B82F6, "Europa", theme))
            .child(legend_dot(0xF59E0B, "África", theme))
            .child(legend_dot(0x22C55E, "Américas", theme))
            .child(legend_dot(0xEF4444, "Asia Oriental", theme))
            .child(legend_dot(0x8B5CF6, "Medio Oriente", theme))
            .child(legend_dot(0xF97316, "Asia Meridional", theme))
            .child(legend_dot(0x6366F1, "Asia Central", theme))
            .child(legend_dot(0x9CA3AF, "Otro", theme));

        col.child(stats).child(header).child(rows).child(legend)
    }
}

fn legend_dot(
    color: u32,
    label: &'static str,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .w(gpui::px(8.0))
                .h(gpui::px(8.0))
                .rounded_full()
                .bg(gpui::Rgba::from(gpui::rgb(color))),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label),
        )
}
