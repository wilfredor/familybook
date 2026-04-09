/// SNP Reference Library tab (tab index 12).
///
/// A global, person-independent visual browser for the `dna_traits` reference
/// database joined with `dna_snp_annotations`.  Layout:
///
///   Left 40% — Paginated list (rsid, gene, category pills, trait count).
///   Right 60% — Detail panel: genomic metadata (gene, consequence, MAF bar,
///               clinical significance) + all traits grouped by category.
///
/// This tab does NOT require a person to be loaded.
use gpui::{Context, Entity, IntoElement, SharedString, div, prelude::*, px, rgb};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, GpuiTextInput, i18n};

mod search_filter;
mod results_table;

pub use search_filter::*;
pub use results_table::*;

const PAGE_SIZE: usize = 40;

// ── Colour helpers ─────────────────────────────────────────────────────────────

pub fn category_color(cat: &str) -> gpui::Rgba {
    match cat {
        "health" => rgb(0xEF4444),
        "physical" => rgb(0x8B5CF6),
        "behavior" => rgb(0xF59E0B),
        _ => rgb(0x6B7280),
    }
}

pub fn category_label(cat: &str) -> &'static str {
    match cat {
        "health" => "Salud",
        "physical" => "Físico",
        "behavior" => "Conducta",
        _ => "Otro",
    }
}

/// Color for genomic consequence severity.
pub fn consequence_color(cons: &str) -> gpui::Rgba {
    let c = cons.to_lowercase();
    if c.contains("stop_gained") || c.contains("frameshift") || c.contains("splice") {
        rgb(0xEF4444) // red — high impact
    } else if c.contains("missense") || c.contains("inframe") {
        rgb(0xF59E0B) // amber — moderate impact
    } else if c.contains("synonymous") || c.contains("intron") || c.contains("utr") {
        rgb(0x22C55E) // green — low / modifier
    } else {
        rgb(0x6B7280) // gray — unknown
    }
}

pub fn clinical_color(sig: &str) -> gpui::Rgba {
    let s = sig.to_lowercase();
    if s.contains("pathogenic") {
        rgb(0xEF4444)
    } else if s.contains("benign") {
        rgb(0x22C55E)
    } else {
        rgb(0x6B7280)
    }
}

impl GpuiRoot {
    pub(crate) fn render_dna_snp_library(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let total = self.dna.snp_lib_ui.total;
        let page = self.dna.snp_lib_ui.page;
        let loading = self.dna.snp_lib_ui.loading;

        let c_border = theme.tokens.colors.border.default;
        let _c_bg_panel = theme.tokens.colors.bg.panel;
        let c_bg_hover = theme.tokens.colors.bg.hover;
        let _c_accent = theme.tokens.colors.accent.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_disabled = theme.tokens.colors.text.disabled;
        let c_primary = theme.tokens.colors.text.primary;
        let bg_app = theme.tokens.colors.bg.app;

        let total_pages = if total == 0 {
            1
        } else {
            total.div_ceil(PAGE_SIZE)
        };
        let page_label = format!("pág {} / {}", page + 1, total_pages);
        let count_label = if loading {
            "Cargando...".to_string()
        } else {
            format!("{total} SNPs")
        };

        let search_input = self.dna.snp_lib_ui.search.clone();
        let cur_cat = self.dna.snp_lib_ui.category.clone();

        // ── Toolbar ───────────────────────────────────────────────────────────
        let toolbar = render_search_filter(
            self,
            cx,
            search_input,
            cur_cat,
            page,
            total_pages,
            loading,
            page_label,
            count_label,
        );

        // ── Empty state ───────────────────────────────────────────────────────
        if self.dna.snp_lib_ui.rows.is_empty() && !loading {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(toolbar)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(c_disabled)
                                        .child(t.dna_snp_lib_empty),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_disabled)
                                        .child(t.dna_snp_lib_empty_hint),
                                ),
                        ),
                )
                .into_any_element();
        }

        // ── Split layout ──────────────────────────────────────────────────────
        let selected_idx = self.dna.snp_lib_ui.selected;
        let rows = self.dna.snp_lib_ui.rows.clone();

        // ── Left panel: list ──────────────────────────────────────────────────
        let list = render_results_table(
            self,
            cx,
            selected_idx,
            rows,
            c_border,
            c_bg_hover,
            c_primary,
            c_muted,
            c_disabled,
        );

        // ── Right panel: detail ───────────────────────────────────────────────
        let detail: gpui::AnyElement = if let Some(idx) = selected_idx {
            if let Some(entry) = self.dna.snp_lib_ui.rows.get(idx) {
                self.render_snp_lib_detail(entry, cx)
            } else {
                div()
                    .flex_grow()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(c_disabled)
                            .child(t.dna_snp_select),
                    )
                    .into_any_element()
            }
        } else {
            div()
                .flex_grow()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_disabled)
                        .child(t.dna_snp_select_hint),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(toolbar)
            .child(
                div()
                    .flex_grow()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    // Left 40%
                    .child(
                        div()
                            .w(gpui::relative(0.40))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(list),
                    )
                    // Right 60%
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(detail),
                    ),
            )
            .into_any_element()
    }

    fn render_snp_lib_detail(
        &self,
        entry: &familybook::db::snp_library::SnpLibraryEntry,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_disabled = theme.tokens.colors.text.disabled;
        let c_bg_panel = theme.tokens.colors.bg.panel;
        let c_accent = theme.tokens.colors.accent.default;

        let mut panel = div().p_4().flex().flex_col().gap_3();

        // ── Header: rsid ──────────────────────────────────────────────────────
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_lg()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c_primary)
                        .child(entry.rsid.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_muted)
                        .child(
                            entry
                                .gene
                                .clone()
                                .unwrap_or_else(|| "—".to_string()),
                        ),
                ),
        );

        // ── Genomic metadata ──────────────────────────────────────────────────
        panel = panel.child(
            div()
                .border_t_1()
                .border_color(c_border)
                .pt_3(),
        );

        if let Some(ref consequence) = entry.consequence {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(format!("{}: ", t.dna_snp_consequence)),
            );
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(consequence_color(consequence))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(consequence.clone()),
            );
        }

        if let Some(ref maf) = entry.maf {
            let maf_val: f32 = *maf as f32;
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(format!("{}: {}", t.dna_snp_maf, maf)),
                    )
                    .child(
                        div()
                            .h(px(8.0))
                            .bg(rgb(0xE5E7EB))
                            .rounded(theme.corner(2.0))
                            .child(
                                div()
                                    .h(px(8.0))
                                    .bg(rgb(0x3B82F6))
                                    .w(gpui::relative((maf_val * 100.0).min(100.0)))
                                    .rounded(theme.corner(2.0)),
                            ),
                    ),
            );
        }

        if let Some(ref clinical) = entry.clinical_significance {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(format!("{}: ", t.dna_snp_clinical)),
            );
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(clinical_color(clinical))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(clinical.clone()),
            );
        }

        // ── Traits grouped by category ────────────────────────────────────────
        if !entry.traits_json.is_empty() {
            let traits_json_str = &entry.traits_json;
            panel = panel.child(
                div()
                    .border_t_1()
                    .border_color(c_border)
                    .pt_3(),
            );

            panel = panel.child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(c_primary)
                    .child(t.dna_tab_traits),
            );

            if let Ok(traits_array) = serde_json::from_str::<Vec<serde_json::Value>>(traits_json_str)
            {
                let mut current_cat = String::new();

                for trait_obj in &traits_array {
                    if let Some(trait_cat) = trait_obj.get("category").and_then(|c| c.as_str()) {
                        if trait_cat != current_cat {
                            panel = panel.child(
                                div()
                                    .mt_2()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c_accent)
                                    .child(category_label(trait_cat).to_string()),
                            );
                            current_cat = trait_cat.to_string();
                        }

                        if let Some(trait_name) = trait_obj.get("name").and_then(|n| n.as_str()) {
                            panel = panel.child(
                                div()
                                    .text_xs()
                                    .text_color(c_primary)
                                    .child(trait_name.to_string()),
                            );
                        }
                    }
                }
            }
        }

        // ── SNPedia button ────────────────────────────────────────────────────
        let rsid_for_fetch = entry.rsid.clone();
        let snpedia_loading = self.dna.snp_lib_ui.snpedia_loading;

        if snpedia_loading {
            panel = panel.child(
                div()
                    .border_t_1()
                    .border_color(c_border)
                    .pt_3()
                    .mt_2()
                    .text_xs()
                    .text_color(c_disabled)
                    .child(t.dna_snpedia_search),
            );
        } else {
            panel = panel.child(
                div()
                    .border_t_1()
                    .border_color(c_border)
                    .pt_3()
                    .mt_2()
                    .child(
                        div()
                            .id("snplib_snpedia_btn")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(c_border)
                            .bg(c_bg_panel)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(if snpedia_loading {
                                c_disabled
                            } else {
                                c_accent
                            })
                            .hover(move |h| h.bg(rgb(0xEFF6FF)))
                            .child(if snpedia_loading {
                                t.loading
                            } else {
                                t.dna_snpedia_search
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.dna.snp_lib_ui.snpedia_loading {
                                    return;
                                }
                                this.handle_message(
                                    DnaMsg::FetchSnpediaPage(rsid_for_fetch.clone()),
                                    cx,
                                );
                            })),
                    ),
            );
        }

        div()
            .flex_grow()
            .overflow_hidden()
            .child(panel)
            .into_any_element()
    }
}
