use gpui::{Context, IntoElement, SharedString, div, prelude::*, px, rgb};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;
use super::helpers::{genotype_color, category_badge_color, consequence_color};

impl GpuiRoot {
    // ── SNP table (paginated) ─────────────────────────────────────────────────

    pub(super) fn render_snp_table(
        &self,
        chr_filter: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        if self.dna.chr_ui.loading {
            return div()
                .size_full()
                .id("snp_loading")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_markers_loading),
                )
                .into_any_element();
        }

        // When a chromosome is selected, delegate to the chromosome SNP list.
        if let Some(chr) = chr_filter {
            return self.render_chr_snp_list(chr, cx);
        }

        if self.dna.chr_ui.rows.is_empty() {
            return div()
                .size_full()
                .id("snp_empty")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_markers_no_results),
                )
                .into_any_element();
        }

        let mut col = div()
            .size_full()
            .id("snp_table_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col();

        // Header
        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(110.0)).child(t.col_rsid))
                .child(div().w(px(30.0)).child(t.col_chr))
                .child(div().w(px(80.0)).child(t.col_position))
                .child(div().w(px(50.0)).child(t.col_genotype))
                .child(div().w(px(70.0)).child(t.col_gene))
                .child(div().w(px(50.0)).child(t.col_maf))
                .child(div().flex_1().child(t.col_consequence_trait)),
        );

        for (i, snp) in self.dna.chr_ui.rows.iter().enumerate() {
            let selected = self.dna.chr_ui.selected_snp_idx == Some(i);
            let row_bg = if selected {
                theme.tokens.colors.bg.hover
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let gt_color = genotype_color(&snp.genotype);
            let pos_label = format!("{:.3} Mbp", snp.position as f64 / 1_000_000.0);

            // Gene cell (from annotation)
            let gene_cell: gpui::AnyElement = match snp.gene.as_deref() {
                Some(g) => div()
                    .w(px(70.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.accent.default)
                    .child(g.to_string())
                    .into_any_element(),
                None => div()
                    .w(px(70.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("—")
                    .into_any_element(),
            };

            // MAF cell
            let maf_cell: gpui::AnyElement = match snp.maf {
                Some(m) => div()
                    .w(px(50.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(format!("{:.4}", m))
                    .into_any_element(),
                None => div()
                    .w(px(50.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("—")
                    .into_any_element(),
            };

            // Consequence / Trait cell — prefer trait annotation, fall back to Ensembl consequence
            let info_cell: gpui::AnyElement =
                if let (Some(tn), Some(eff)) = (&snp.trait_name, &snp.effect) {
                    let cat_color = snp
                        .category
                        .as_deref()
                        .map(category_badge_color)
                        .unwrap_or(0x6B7280);
                    let badge_letter = snp
                        .category
                        .clone()
                        .unwrap_or_default()
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default();
                    div()
                        .flex_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .px_1()
                                .rounded(theme.corner(2.0))
                                .bg(rgb(cat_color))
                                .text_color(rgb(0xFFFFFF))
                                .text_xs()
                                .child(badge_letter),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.primary)
                                .child(format!("{tn} — {eff}")),
                        )
                        .into_any_element()
                } else if let Some(cons) = snp.consequence.as_deref() {
                    let cons_color = consequence_color(cons);
                    div()
                        .flex_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .px_1()
                                .rounded(theme.corner(2.0))
                                .bg(rgb(cons_color))
                                .text_color(rgb(0xFFFFFF))
                                .text_xs()
                                .child(cons.replace('_', " ")),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child("—")
                        .into_any_element()
                };

            let hover_bg = theme.tokens.colors.bg.hover;
            col = col.child(
                div()
                    .id(SharedString::from(format!("snp_row_{i}")))
                    .px_2()
                    .py_0p5()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |h| h.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new_idx = if this.dna.chr_ui.selected_snp_idx == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        this.handle_message(DnaMsg::SelectSnpRow(new_idx), cx);
                    }))
                    .child(
                        div()
                            .w(px(110.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(snp.rsid.clone()),
                    )
                    .child(
                        div()
                            .w(px(30.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(snp.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pos_label),
                    )
                    .child(
                        div().w(px(50.0)).flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(theme.corner(2.0))
                                .bg(rgb(gt_color))
                                .text_xs()
                                .text_color(rgb(0xFFFFFF))
                                .child(snp.genotype.clone()),
                        ),
                    )
                    .child(gene_cell)
                    .child(maf_cell)
                    .child(info_cell),
            );
        }

        col.into_any_element()
    }

    // ── Chr SNP list (when chromosome is selected) ────────────────────────────

    pub(super) fn render_chr_snp_list(&self, chr: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;

        let t = i18n::t(self.lang);
        if self.dna.chr_ui.chr_snps_loading {
            return div()
                .size_full()
                .id("chr_loading")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.markers_chr_loading.replacen("{}", chr, 1)),
                )
                .into_any_element();
        }

        if self.dna.chr_ui.chr_snps.is_empty() {
            return div()
                .size_full()
                .id("chr_empty")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.markers_chr_no_snps.replacen("{}", chr, 1)),
                )
                .into_any_element();
        }

        let mut col = div()
            .size_full()
            .id("chr_snp_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col();

        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(110.0)).child(t.col_rsid_short))
                .child(div().w(px(85.0)).child(t.col_pos_bp))
                .child(div().w(px(55.0)).child(t.col_genotype))
                .child(div().flex_1().child(t.col_trait)),
        );

        for (i, snp) in self.dna.chr_ui.chr_snps.iter().enumerate() {
            let selected = self.dna.chr_ui.selected_snp_idx == Some(i);
            let row_bg = if selected {
                theme.tokens.colors.bg.hover
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let gt_color = genotype_color(&snp.genotype);
            let pos_label = format!("{:.3} Mbp", snp.position as f64 / 1_000_000.0);
            let trait_text = snp.trait_name.clone().unwrap_or_else(|| "—".to_string());
            let hover_bg = theme.tokens.colors.bg.hover;

            col = col.child(
                div()
                    .id(SharedString::from(format!("csnp_{i}")))
                    .px_2()
                    .py_0p5()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |h| h.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new_idx = if this.dna.chr_ui.selected_snp_idx == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        this.handle_message(DnaMsg::SelectSnpRow(new_idx), cx);
                    }))
                    .child(
                        div()
                            .w(px(110.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(snp.rsid.clone()),
                    )
                    .child(
                        div()
                            .w(px(85.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pos_label),
                    )
                    .child(
                        div().w(px(55.0)).flex().items_center().child(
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
                            .flex_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(trait_text),
                    ),
            );
        }

        col.into_any_element()
    }
}
