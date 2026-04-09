use super::*;

pub fn render_search_filter(
    root: &GpuiRoot,
    cx: &mut Context<GpuiRoot>,
    search_input: Entity<GpuiTextInput>,
    cur_cat: String,
    page: usize,
    total_pages: usize,
    loading: bool,
    page_label: String,
    count_label: String,
) -> gpui::AnyElement {
    let theme = &root.theme;
    let t = i18n::t(root.lang);
    let c_border = theme.tokens.colors.border.default;
    let c_bg_panel = theme.tokens.colors.bg.panel;
    let c_bg_hover = theme.tokens.colors.bg.hover;
    let c_accent = theme.tokens.colors.accent.default;
    let c_muted = theme.tokens.colors.text.muted;
    let c_disabled = theme.tokens.colors.text.disabled;

    let cat_all = cur_cat.is_empty();
    let cat_health = cur_cat == "health";
    let cat_physical = cur_cat == "physical";
    let cat_behavior = cur_cat == "behavior";
    let total = root.dna.snp_lib_ui.total;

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
                        DnaMsg::LoadSnpLibrary {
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
                        .rounded(theme.corner(3.0))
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
                            this.handle_message(DnaMsg::SetSnpLibCategory(String::new()), cx);
                        })),
                )
                .child(
                    div()
                        .id("snplib_cat_health")
                        .px_2()
                        .py_1()
                        .rounded(theme.corner(3.0))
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
                            this.handle_message(DnaMsg::SetSnpLibCategory("health".into()), cx);
                        })),
                )
                .child(
                    div()
                        .id("snplib_cat_physical")
                        .px_2()
                        .py_1()
                        .rounded(theme.corner(3.0))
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
                                DnaMsg::SetSnpLibCategory("physical".into()),
                                cx,
                            );
                        })),
                )
                .child(
                    div()
                        .id("snplib_cat_behavior")
                        .px_2()
                        .py_1()
                        .rounded(theme.corner(3.0))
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
                                DnaMsg::SetSnpLibCategory("behavior".into()),
                                cx,
                            );
                        })),
                ),
        )
        .child(div().text_xs().text_color(c_muted).child(count_label));

    // Pagination controls
    if total > super::PAGE_SIZE {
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
                                DnaMsg::SetSnpLibPage(this.dna.snp_lib_ui.page - 1),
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
                                DnaMsg::SetSnpLibPage(this.dna.snp_lib_ui.page + 1),
                                cx,
                            );
                        }))
                        .child("→"),
                ),
        );
    }

    toolbar.into_any_element()
}
