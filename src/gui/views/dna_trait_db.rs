/// Trait Database manager tab (tab index 7).
///
/// A full CRUD interface for the `dna_traits` reference table:
///   Left 60%  — Paginated, searchable table of all trait definitions.
///   Right 40% — Add / Edit form panel (or empty state with legend).
///
/// Each row in `dna_traits` maps (rsid, category, trait_name, allele) → effect.
/// This table is the backbone of the per-person "Rasgos" (Traits) tab.
use gpui::{Context, IntoElement, SharedString, div, prelude::*, px, rgb};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

const PAGE_SIZE: usize = 80;

fn category_color(cat: &str) -> u32 {
    match cat {
        "health" => 0xEF4444,
        "physical" => 0x8B5CF6,
        "behavior" => 0xF59E0B,
        _ => 0x6B7280,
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

impl GpuiRoot {
    pub(crate) fn render_dna_trait_db(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let total = self.dna.trait_ui.total;
        let page = self.dna.trait_ui.page;
        let loading = self.dna.trait_ui.loading;
        let has_rows = !self.dna.trait_ui.rows.is_empty();
        let form_open = self.dna.trait_ui.form_open;

        let total_pages = if total == 0 {
            1
        } else {
            total.div_ceil(PAGE_SIZE)
        };
        let page_label = format!("pág {} / {}", page + 1, total_pages);
        let count_label = if loading {
            "Cargando...".to_string()
        } else {
            format!("{total} definiciones")
        };

        let c_border = theme.tokens.colors.border.default;
        let c_bg_panel = theme.tokens.colors.bg.panel;
        let c_bg_hover = theme.tokens.colors.bg.hover;
        let c_accent = theme.tokens.colors.accent.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_disabled = theme.tokens.colors.text.disabled;
        let bg_app = theme.tokens.colors.bg.app;

        let search_input = self.dna.trait_ui.search.clone();

        // ── Toolbar ───────────────────────────────────────────────────────────
        let mut toolbar = div()
            .px_3()
            .py_2()
            .bg(c_bg_panel)
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w(px(180.0)).child(search_input))
            .child(
                div()
                    .id("trait_search_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(t.dna_trait_db_search)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.trait_ui.loading {
                            return;
                        }
                        let q = this
                            .dna
                            .trait_ui
                            .search
                            .read(cx)
                            .content()
                            .trim()
                            .to_string();
                        this.handle_message(AppMessage::LoadTraitDb { filter: q, page: 0 }, cx);
                    })),
            )
            .child(div().text_xs().text_color(c_muted).child(count_label))
            .child(
                div()
                    .id("trait_add_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(t.dna_trait_db_new)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::OpenTraitForm(None), cx);
                    })),
            )
            .child(
                div()
                    .id("trait_csv_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_muted)
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(t.dna_trait_db_import_csv)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::ImportTraitsCsv, cx);
                    })),
            );

        if total > PAGE_SIZE {
            toolbar = toolbar.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("trait_prev_btn")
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
                                if this.dna.trait_ui.page == 0 || this.dna.trait_ui.loading {
                                    return;
                                }
                                this.handle_message(
                                    AppMessage::SetTraitDbPage(this.dna.trait_ui.page - 1),
                                    cx,
                                );
                            }))
                            .child("←"),
                    )
                    .child(div().text_xs().text_color(c_muted).child(page_label))
                    .child(
                        div()
                            .id("trait_next_btn")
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
                                if this.dna.trait_ui.page + 1 >= total_pages
                                    || this.dna.trait_ui.loading
                                {
                                    return;
                                }
                                this.handle_message(
                                    AppMessage::SetTraitDbPage(this.dna.trait_ui.page + 1),
                                    cx,
                                );
                            }))
                            .child("→"),
                    ),
            );
        }

        // ── Empty state ───────────────────────────────────────────────────────
        if !has_rows && !loading {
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
                                        .child(t.dna_trait_db_empty),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_disabled)
                                        .child(t.dna_trait_db_empty_hint),
                                ),
                        ),
                )
                .into_any_element();
        }

        // ── Import result banner ──────────────────────────────────────────────
        let import_banner: Option<gpui::AnyElement> =
            self.dna.trait_ui.import_result.clone().map(|msg| {
                div()
                    .px_3()
                    .py_1()
                    .bg(gpui::rgb(0xD1FAE5))
                    .border_b_1()
                    .border_color(gpui::rgb(0x6EE7B7))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(gpui::rgb(0x065F46))
                            .child(msg),
                    )
                    .child(
                        div()
                            .id("trait_imp_dismiss")
                            .px_1()
                            .text_xs()
                            .cursor_pointer()
                            .text_color(gpui::rgb(0x065F46))
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(AppMessage::DismissTraitImportResult, cx);
                            })),
                    )
                    .into_any_element()
            });

        // ── Body ──────────────────────────────────────────────────────────────
        let table_panel = self.render_trait_table(cx);
        let right_panel = self.render_trait_form_or_info(cx);

        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(toolbar);
        if let Some(banner) = import_banner {
            root = root.child(banner);
        }
        root.child(
            div()
                .flex_grow()
                .overflow_hidden()
                .flex()
                .flex_row()
                .child(
                    div()
                        .w(gpui::relative(if form_open { 0.60 } else { 1.0 }))
                        .h_full()
                        .when(form_open, |d| d.border_r_1().border_color(c_border))
                        .child(table_panel),
                )
                .when(form_open, |d| {
                    d.child(div().flex_1().h_full().child(right_panel))
                }),
        )
        .into_any_element()
    }

    // ── Trait table ───────────────────────────────────────────────────────────

    fn render_trait_table(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        if self.dna.trait_ui.loading {
            return div()
                .size_full()
                .id("trait_loading")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_trait_db_loading),
                )
                .into_any_element();
        }

        if self.dna.trait_ui.rows.is_empty() {
            return div()
                .size_full()
                .id("trait_empty")
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_trait_db_no_results),
                )
                .into_any_element();
        }

        let mut col = div()
            .size_full()
            .id("trait_table_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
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
                .child(div().w(px(65.0)).child(t.col_category))
                .child(div().w(px(160.0)).child(t.col_trait))
                .child(div().w(px(30.0)).child(t.col_allele))
                .child(div().flex_1().child(t.col_effect))
                .child(div().w(px(55.0)).child(t.col_confidence))
                .child(div().w(px(50.0)).child(t.col_actions)),
        );

        for (i, row) in self.dna.trait_ui.rows.iter().enumerate() {
            let selected = self.dna.trait_ui.selected == Some(i);
            let row_bg = if selected {
                theme.tokens.colors.bg.hover
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let cat_color = category_color(&row.category);
            let cat_label = category_label(&row.category);
            let conf_color = match row.confidence.as_deref() {
                Some("high") => 0x10B981u32,
                Some("moderate") => 0xF59E0Bu32,
                Some("low") => 0xEF4444u32,
                _ => 0x6B7280u32,
            };
            let conf_text = row.confidence.clone().unwrap_or_else(|| "—".to_string());
            let hover_bg = theme.tokens.colors.bg.hover;

            let rsid_clone = row.rsid.clone();
            let category_clone = row.category.clone();
            let trait_name_clone = row.trait_name.clone();
            let allele_clone = row.allele.clone();

            let del_rsid = row.rsid.clone();
            let del_category = row.category.clone();
            let del_trait_name = row.trait_name.clone();
            let del_allele = row.allele.clone();

            col = col.child(
                div()
                    .id(SharedString::from(format!("trow_{i}")))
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
                        let new = if this.dna.trait_ui.selected == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        this.handle_message(AppMessage::SelectTraitRow(new), cx);
                    }))
                    // rsID
                    .child(
                        div()
                            .w(px(110.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(row.rsid.clone()),
                    )
                    // Category badge
                    .child(
                        div().w(px(65.0)).flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(rgb(cat_color))
                                .text_xs()
                                .text_color(rgb(0xFFFFFF))
                                .child(cat_label),
                        ),
                    )
                    // Trait name
                    .child(
                        div()
                            .w(px(160.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(row.trait_name.clone()),
                    )
                    // Allele
                    .child(
                        div()
                            .w(px(30.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(row.allele.clone()),
                    )
                    // Effect (truncated)
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(row.effect.clone()),
                    )
                    // Confidence badge
                    .child(
                        div().w(px(55.0)).flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(rgb(conf_color))
                                .text_xs()
                                .text_color(rgb(0xFFFFFF))
                                .child(conf_text),
                        ),
                    )
                    // Actions (Edit / Delete)
                    .child(
                        div()
                            .w(px(50.0))
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(
                                div()
                                    .id(SharedString::from(format!("edit_{i}")))
                                    .px_1()
                                    .text_xs()
                                    .cursor_pointer()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .hover(move |h| h.bg(rgb(0x3B82F6)).text_color(rgb(0xFFFFFF)))
                                    .child("✏")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = (
                                            &rsid_clone,
                                            &category_clone,
                                            &trait_name_clone,
                                            &allele_clone,
                                        );
                                        this.handle_message(AppMessage::OpenTraitForm(Some(i)), cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("del_{i}")))
                                    .px_1()
                                    .text_xs()
                                    .cursor_pointer()
                                    .text_color(rgb(0xEF4444))
                                    .hover(move |h| h.bg(rgb(0xEF4444)).text_color(rgb(0xFFFFFF)))
                                    .child("✕")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::DeleteTrait {
                                                rsid: del_rsid.clone(),
                                                category: del_category.clone(),
                                                trait_name: del_trait_name.clone(),
                                                allele: del_allele.clone(),
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            );
        }

        col.into_any_element()
    }

    // ── Add / Edit form ───────────────────────────────────────────────────────

    fn render_trait_form_or_info(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.dna.trait_ui.form_open {
            return div().into_any_element();
        }

        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let category = self.dna.trait_ui.form_category.clone();
        let is_edit = self.dna.trait_ui.selected.is_some();
        let form_err = self.dna.trait_ui.form_error.clone();

        let c_border = theme.tokens.colors.border.default;
        let c_bg_panel = theme.tokens.colors.bg.panel;
        let c_bg_hover = theme.tokens.colors.bg.hover;
        let c_accent = theme.tokens.colors.accent.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_err = theme.tokens.colors.status.error;

        let rsid_inp = self.dna.trait_ui.form_rsid.clone();
        let name_inp = self.dna.trait_ui.form_name.clone();
        let allele_inp = self.dna.trait_ui.form_allele.clone();
        let effect_inp = self.dna.trait_ui.form_effect.clone();
        let conf_inp = self.dna.trait_ui.form_confidence.clone();
        let url_inp = self.dna.trait_ui.form_source_url.clone();

        let title = if is_edit {
            t.dna_trait_edit_title
        } else {
            t.dna_trait_new_title
        };

        let form_field = |label: &str,
                          input: gpui::Entity<crate::gui::GpuiTextInput>,
                          theme: &crate::gui::theme::AppTheme| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .border_1()
                        .border_color(theme.tokens.colors.border.default)
                        .bg(theme.tokens.colors.bg.app)
                        .child(input),
                )
        };

        let cat_active_health = category == "health";
        let cat_active_physical = category == "physical";
        let cat_active_behavior = category == "behavior";

        div()
            .size_full()
            .id("trait_form_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            // Header
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("trait_form_close")
                            .px_2()
                            .py_0p5()
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_bg_hover))
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(AppMessage::CloseTraitForm, cx);
                            })),
                    ),
            )
            // Error
            .when_some(form_err, |d, err| {
                d.child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(rgb(0xFEF2F2))
                        .border_1()
                        .border_color(rgb(0xFCA5A5))
                        .text_xs()
                        .text_color(c_err)
                        .child(err),
                )
            })
            // rsID
            .child(form_field("rsID *", rsid_inp, theme))
            // Category selector
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.dna_trait_category_label),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(
                                div()
                                    .id("cat_health")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .rounded(px(2.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .bg(if cat_active_health {
                                        c_accent
                                    } else {
                                        c_bg_panel
                                    })
                                    .text_color(if cat_active_health {
                                        gpui::Hsla::from(rgb(0xFFFFFF))
                                    } else {
                                        c_accent
                                    })
                                    .hover(move |h| h.bg(c_bg_hover))
                                    .child(t.trait_cat_health)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::SetTraitFormCategory("health".to_string()),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .id("cat_physical")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .rounded(px(2.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .bg(if cat_active_physical {
                                        c_accent
                                    } else {
                                        c_bg_panel
                                    })
                                    .text_color(if cat_active_physical {
                                        gpui::Hsla::from(rgb(0xFFFFFF))
                                    } else {
                                        c_accent
                                    })
                                    .hover(move |h| h.bg(c_bg_hover))
                                    .child(t.trait_cat_physical)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::SetTraitFormCategory(
                                                "physical".to_string(),
                                            ),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .id("cat_behavior")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .rounded(px(2.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .bg(if cat_active_behavior {
                                        c_accent
                                    } else {
                                        c_bg_panel
                                    })
                                    .text_color(if cat_active_behavior {
                                        gpui::Hsla::from(rgb(0xFFFFFF))
                                    } else {
                                        c_accent
                                    })
                                    .hover(move |h| h.bg(c_bg_hover))
                                    .child(t.trait_cat_behavior)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::SetTraitFormCategory(
                                                "behavior".to_string(),
                                            ),
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            // Trait name
            .child(form_field("Nombre del rasgo *", name_inp, theme))
            // Allele
            .child(form_field("Alelo *  (ej: A, T, CC…)", allele_inp, theme))
            // Effect
            .child(form_field("Efecto *", effect_inp, theme))
            // Confidence
            .child(form_field(t.dna_trait_confidence_label, conf_inp, theme))
            // Source URL
            .child(form_field("URL de fuente", url_inp, theme))
            // Save / Cancel buttons
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .pt_1()
                    .child(
                        div()
                            .id("trait_save_btn")
                            .px_3()
                            .py_1()
                            .border_1()
                            .border_color(c_border)
                            .bg(c_accent)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(rgb(0xFFFFFF))
                            .hover(move |h| h.bg(c_bg_hover))
                            .child(if is_edit {
                                t.dna_trait_save
                            } else {
                                t.dna_trait_add
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(AppMessage::SaveTraitForm, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("trait_cancel_btn")
                            .px_3()
                            .py_1()
                            .border_1()
                            .border_color(c_border)
                            .bg(c_bg_panel)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_bg_hover))
                            .child(t.cancel)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(AppMessage::CloseTraitForm, cx);
                            })),
                    ),
            )
            // Info box
            .child(
                div()
                    .mt_2()
                    .p_2()
                    .bg(c_bg_panel)
                    .border_1()
                    .border_color(c_border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.dna_trait_guide),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.trait_guide_health),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.trait_guide_physical),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.trait_guide_behavior),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .mt_1()
                            .child(t.trait_guide_pk),
                    ),
            )
            .into_any_element()
    }
}
