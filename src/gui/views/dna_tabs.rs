use gpui::{IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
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
                .child(super::dna::dna_flag_row("DNA Segments", s.has_segments, theme, t))
                .child(super::dna::dna_flag_row("SNPs raw", s.has_raw_snps, theme, t))
                .child(super::dna::dna_flag_row("Ethnicity", s.has_ethnicity, theme, t))
                .child(super::dna::dna_flag_row("Haplogroups", s.has_haplogroups, theme, t))
                .child(super::dna::dna_flag_row("Matches", s.has_matches, theme, t));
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
                            .w(gpui::px(180.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(item.region.clone()),
                    )
                    .child(
                        div()
                            .h(gpui::px(12.0))
                            .w(gpui::px(bar_w))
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
}
