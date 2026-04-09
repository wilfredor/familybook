use super::*;

pub fn render_results_table(
    root: &GpuiRoot,
    cx: &mut Context<GpuiRoot>,
    selected_idx: Option<usize>,
    rows: Vec<familybook::db::snp_library::SnpLibraryEntry>,
    c_border: gpui::Hsla,
    c_bg_hover: gpui::Hsla,
    c_primary: gpui::Hsla,
    c_muted: gpui::Hsla,
    c_disabled: gpui::Hsla,
) -> gpui::AnyElement {
    let theme = &root.theme;
    let t = i18n::t(root.lang);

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
                this.handle_message(DnaMsg::SelectSnpLibEntry(Some(idx)), cx);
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
                    .rounded(theme.corner(2.0))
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

    list.into_any_element()
}
