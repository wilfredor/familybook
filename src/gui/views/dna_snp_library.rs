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
use gpui::{Context, IntoElement, SharedString, div, prelude::*, px, rgb};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

const PAGE_SIZE: usize = 40;

// ── Colour helpers ─────────────────────────────────────────────────────────────

fn category_color(cat: &str) -> gpui::Rgba {
    match cat {
        "health" => rgb(0xEF4444),
        "physical" => rgb(0x8B5CF6),
        "behavior" => rgb(0xF59E0B),
        _ => rgb(0x6B7280),
    }
}

fn category_label(cat: &str) -> &'static str {
    match cat {
        "health" => "Salud",
        "physical" => "Físico",
        "behavior" => "Conducta",
        _ => "Otro",
    }
}

/// Color for genomic consequence severity.
fn consequence_color(cons: &str) -> gpui::Rgba {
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

fn clinical_color(sig: &str) -> gpui::Rgba {
    let s = sig.to_lowercase();
    if s.contains("pathogenic") {
        rgb(0xEF4444)
    } else if s.contains("benign") {
        rgb(0x22C55E)
    } else {
        rgb(0x6B7280)
    }
}

// ── Main renderer ─────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_snp_library(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let total = self.dna.snp_lib_ui.total;
        let page = self.dna.snp_lib_ui.page;
        let loading = self.dna.snp_lib_ui.loading;

        let c_border = theme.tokens.colors.border.default;
        let c_bg_panel = theme.tokens.colors.bg.panel;
        let c_bg_hover = theme.tokens.colors.bg.hover;
        let c_accent = theme.tokens.colors.accent.default;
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
        let cat_all = cur_cat.is_empty();
        let cat_health = cur_cat == "health";
        let cat_physical = cur_cat == "physical";
        let cat_behavior = cur_cat == "behavior";

        let mut toolbar = div()
            .px_3()
            .py_2()
            .bg(c_bg_panel)
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap_2()
            // Search input
            .child(div().flex_1().min_w(px(200.0)).child(search_input))
            // Search button
            .child(
                div()
                    .id("snplib_search_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(t.dna_snp_search)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.snp_lib_ui.loading {
                            return;
                        }
                        let q = this
                            .dna
                            .snp_lib_ui
                            .search
                            .read(cx)
                            .content()
                            .trim()
                            .to_string();
                        let cat = this.dna.snp_lib_ui.category.clone();
                        this.handle_message(
                            AppMessage::LoadSnpLibrary {
                                filter: q,
                                category: cat,
                                page: 0,
                            },
                            cx,
                        );
                    })),
            )
            // Category pills
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .child(
                        div()
                            .id("snplib_cat_all")
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .cursor_pointer()
                            .when(cat_all, |d| {
                                d.bg(c_accent).text_color(theme.tokens.colors.text.inverse)
                            })
                            .when(!cat_all, |d| {
                                d.border_1()
                                    .border_color(c_border)
                                    .text_color(c_muted)
                                    .hover(move |h| h.bg(c_bg_hover))
                            })
                            .child(t.dna_filter_all)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::SetSnpLibCategory(String::new()),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("snplib_cat_health")
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .cursor_pointer()
                            .when(cat_health, |d| {
                                d.bg(rgb(0xEF4444)).text_color(rgb(0xFFFFFF))
                            })
                            .when(!cat_health, |d| {
                                d.border_1()
                                    .border_color(c_border)
                                    .text_color(c_muted)
                                    .hover(move |h| h.bg(c_bg_hover))
                            })
                            .child(t.dna_filter_health)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::SetSnpLibCategory("health".into()),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("snplib_cat_physical")
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .cursor_pointer()
                            .when(cat_physical, |d| {
                                d.bg(rgb(0x8B5CF6)).text_color(rgb(0xFFFFFF))
                            })
                            .when(!cat_physical, |d| {
                                d.border_1()
                                    .border_color(c_border)
                                    .text_color(c_muted)
                                    .hover(move |h| h.bg(c_bg_hover))
                            })
                            .child(t.dna_filter_physical)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::SetSnpLibCategory("physical".into()),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("snplib_cat_behavior")
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .cursor_pointer()
                            .when(cat_behavior, |d| {
                                d.bg(rgb(0xF59E0B)).text_color(rgb(0xFFFFFF))
                            })
                            .when(!cat_behavior, |d| {
                                d.border_1()
                                    .border_color(c_border)
                                    .text_color(c_muted)
                                    .hover(move |h| h.bg(c_bg_hover))
                            })
                            .child(t.dna_filter_behavior)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::SetSnpLibCategory("behavior".into()),
                                    cx,
                                );
                            })),
                    ),
            )
            .child(div().text_xs().text_color(c_muted).child(count_label));

        // Pagination controls
        if total > PAGE_SIZE {
            toolbar = toolbar.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("snplib_prev_btn")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(c_border)
                            .bg(c_bg_panel)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(if page == 0 || loading {
                                c_disabled
                            } else {
                                c_accent
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.dna.snp_lib_ui.page == 0 || this.dna.snp_lib_ui.loading {
                                    return;
                                }
                                this.handle_message(
                                    AppMessage::SetSnpLibPage(this.dna.snp_lib_ui.page - 1),
                                    cx,
                                );
                            }))
                            .child("←"),
                    )
                    .child(div().text_xs().text_color(c_muted).child(page_label))
                    .child(
                        div()
                            .id("snplib_next_btn")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(c_border)
                            .bg(c_bg_panel)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(if page + 1 >= total_pages || loading {
                                c_disabled
                            } else {
                                c_accent
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.dna.snp_lib_ui.page + 1 >= total_pages
                                    || this.dna.snp_lib_ui.loading
                                {
                                    return;
                                }
                                this.handle_message(
                                    AppMessage::SetSnpLibPage(this.dna.snp_lib_ui.page + 1),
                                    cx,
                                );
                            }))
                            .child("→"),
                    ),
            );
        }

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
        let mut list = div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_r_1()
            .border_color(c_border);

        for (idx, entry) in rows.iter().enumerate() {
            let is_sel = selected_idx == Some(idx);
            let rsid = entry.rsid.clone();
            let gene = entry.gene.clone().unwrap_or_default();
            let cats: Vec<&str> = entry
                .categories
                .as_deref()
                .unwrap_or("")
                .split(',')
                .filter(|s| !s.is_empty())
                .collect();
            let count = entry.trait_count;

            let mut row = div()
                .id(SharedString::from(format!("snplib_row_{idx}")))
                .px_3()
                .py_2()
                .cursor_pointer()
                .border_b_1()
                .border_color(c_border)
                .when(is_sel, |d| d.bg(c_bg_hover))
                .when(!is_sel, |d| d.hover(move |h| h.bg(c_bg_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(AppMessage::SelectSnpLibEntry(Some(idx)), cx);
                }));

            // rsid + gene on first line
            let rsid_row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c_primary)
                        .child(rsid),
                )
                .child(div().text_xs().text_color(c_muted).child(gene));

            // Category pills + trait count
            let mut pills = div().flex().flex_row().gap_1().mt_1();
            for cat in &cats {
                pills = pills.child(
                    div()
                        .px_1()
                        .rounded(px(2.0))
                        .text_color(rgb(0xFFFFFF))
                        .bg(category_color(cat))
                        .text_size(px(9.0))
                        .child(category_label(cat)),
                );
            }
            pills = pills.child(
                div()
                    .text_color(c_disabled)
                    .text_size(px(9.0))
                    .child(format!("{count} {}", t.dna_traits_count)),
            );

            row = row.child(rsid_row).child(pills);
            list = list.child(row);
        }

        // ── Right panel: detail ───────────────────────────────────────────────
        let detail: gpui::AnyElement = if let Some(idx) = selected_idx {
            if let Some(entry) = rows.get(idx) {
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
                .when_some(entry.gene.clone(), |d, gene| {
                    d.child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .bg(c_bg_panel)
                            .border_1()
                            .border_color(c_border)
                            .text_xs()
                            .text_color(c_muted)
                            .child(format!("gen: {gene}")),
                    )
                }),
        );

        // ── Genomic annotation block ──────────────────────────────────────────
        let has_annot = entry.consequence.is_some()
            || entry.maf.is_some()
            || entry.clinical_significance.is_some();

        if has_annot {
            let mut annot = div()
                .p_3()
                .rounded(px(4.0))
                .bg(c_bg_panel)
                .border_1()
                .border_color(c_border)
                .flex()
                .flex_col()
                .gap_2();

            // Consequence badge
            if let Some(ref cons) = entry.consequence {
                let col = consequence_color(cons);
                annot = annot.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(t.dna_snp_consequence),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(3.0))
                                .bg(col)
                                .text_color(rgb(0xFFFFFF))
                                .text_size(px(10.0))
                                .child(cons.clone()),
                        ),
                );
            }

            // Minor allele chip
            if let Some(ref allele) = entry.minor_allele {
                annot = annot.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(t.dna_snp_minor_allele),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(3.0))
                                .bg(rgb(0xE0E7FF))
                                .text_color(rgb(0x3730A3))
                                .text_xs()
                                .child(allele.clone()),
                        ),
                );
            }

            // MAF bar (160px filled proportionally)
            if let Some(maf) = entry.maf {
                let fill_w = (maf.clamp(0.0, 1.0) * 160.0) as u32;
                let pct = format!("{:.1}%", maf * 100.0);
                annot = annot.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(c_muted).child(t.dna_snp_maf))
                        .child(
                            div()
                                .w(px(160.0))
                                .h(px(10.0))
                                .rounded(px(5.0))
                                .bg(c_border)
                                .child(
                                    div()
                                        .h_full()
                                        .rounded(px(5.0))
                                        .bg(rgb(0x3B82F6))
                                        .w(px(fill_w as f32)),
                                ),
                        )
                        .child(div().text_xs().text_color(c_muted).child(pct)),
                );
            }

            // Clinical significance
            if let Some(ref sig) = entry.clinical_significance {
                let col = clinical_color(sig);
                annot = annot.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(t.dna_snp_clinical),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(3.0))
                                .bg(col)
                                .text_color(rgb(0xFFFFFF))
                                .text_size(px(10.0))
                                .child(sig.clone()),
                        ),
                );
            }

            panel = panel.child(annot);
        }

        // ── Traits grouped by category ────────────────────────────────────────
        // Parse the traits_json field
        let trait_items: Vec<serde_json::Value> =
            serde_json::from_str(&entry.traits_json).unwrap_or_default();

        if trait_items.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(c_disabled)
                    .child(t.dna_snp_no_traits),
            );
        } else {
            // Group by category
            let categories = ["health", "physical", "behavior"];
            for cat in &categories {
                let items: Vec<&serde_json::Value> = trait_items
                    .iter()
                    .filter(|v| v.get("category").and_then(|c| c.as_str()) == Some(cat))
                    .collect();
                if items.is_empty() {
                    continue;
                }

                let col = category_color(cat);
                let mut section = div().flex().flex_col().gap_1().child(
                    div().flex().flex_row().items_center().gap_2().mb_1().child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .bg(col)
                            .text_color(rgb(0xFFFFFF))
                            .child(category_label(cat)),
                    ),
                );

                for item in &items {
                    let trait_name = item
                        .get("trait_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("-");
                    let allele = item.get("allele").and_then(|v| v.as_str()).unwrap_or("-");
                    let effect = item.get("effect").and_then(|v| v.as_str()).unwrap_or("-");
                    let confidence = item
                        .get("confidence")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    section = section.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(3.0))
                            .bg(c_bg_panel)
                            .border_1()
                            .border_color(c_border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(c_primary)
                                            .child(trait_name.to_string()),
                                    )
                                    .child(
                                        div()
                                            .px_1()
                                            .rounded(px(2.0))
                                            .bg(rgb(0xFEF3C7))
                                            .text_color(rgb(0x92400E))
                                            .text_size(px(10.0))
                                            .child(format!("alelo: {allele}")),
                                    )
                                    .when(!confidence.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_color(c_disabled)
                                                .text_size(px(9.0))
                                                .child(confidence.to_string()),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_muted)
                                    .child(effect.to_string()),
                            ),
                    );
                }

                panel = panel.child(section);
            }
        }

        // ── SNPedia summary block ─────────────────────────────────────────────
        let snpedia_loading = self.dna.snp_lib_ui.snpedia_loading;
        let rsid_for_fetch = entry.rsid.clone();

        if let Some(ref summary) = entry.snpedia_summary {
            // Cached summary available — display it.
            panel = panel.child(
                div()
                    .p_3()
                    .rounded(px(4.0))
                    .bg(c_bg_panel)
                    .border_1()
                    .border_color(c_border)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c_muted)
                                    .child(t.dna_snpedia_label),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded(px(3.0))
                                    .text_size(px(9.0))
                                    .bg(rgb(0xDCFCE7))
                                    .text_color(rgb(0x166534))
                                    .child(t.dna_snpedia_cached),
                            ),
                    )
                    .child(div().text_xs().text_color(c_primary).child(summary.clone())),
            );
        } else {
            // No summary yet — show fetch button.
            panel = panel.child(
                div()
                    .p_3()
                    .rounded(px(4.0))
                    .bg(c_bg_panel)
                    .border_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.dna_snpedia_no_summary),
                    )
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
                                    AppMessage::FetchSnpediaPage(rsid_for_fetch.clone()),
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
