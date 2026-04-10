use gpui::{IntoElement, SharedString, div, prelude::*, px};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    #[allow(dead_code)]
    pub(crate) fn render_rels_mini_graph(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let _t = i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let g_fathers = detail
            .grouped_relationships
            .get("father")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_mothers = detail
            .grouped_relationships
            .get("mother")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_gparents = detail
            .grouped_relationships
            .get("parent")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_spouses = detail
            .grouped_relationships
            .get("spouses")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let g_children = detail
            .grouped_relationships
            .get("children")
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        let g_all_parents: Vec<_> = g_fathers
            .iter()
            .chain(g_mothers.iter())
            .chain(g_gparents.iter())
            .collect();

        let current_name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| current_pid.clone());

        // vertical connector (built inline where needed)
        let mk_connector_v = || {
            div().flex().justify_center().child(
                div()
                    .w(px(1.0))
                    .h(px(10.0))
                    .bg(theme.tokens.colors.border.default),
            )
        };

        // ── Parents row ──
        let parents_row: gpui::AnyElement = if g_all_parents.is_empty() {
            div().into_any_element()
        } else {
            let mut row = div().flex().flex_wrap().gap_1().justify_center();
            for (i, r) in g_all_parents.iter().take(4).enumerate() {
                let pid_nav = r.related_person_id.clone();
                let maybe_name = detail
                    .related_people
                    .get(&r.related_person_id)
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let chip_id = format!("gp_chip_{i}");
                if let Some(pname) = maybe_name {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(pname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_person_detail_for_id(pid_nav.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(r.related_person_id.clone()),
                    );
                }
            }
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(row)
                .child(mk_connector_v())
                .into_any_element()
        };

        // ── Center row: [person] — [spouse(s)] ──
        let person_chip = div()
            .px_3()
            .py_1()
            .bg(theme.tokens.colors.bg.hover)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(theme.corner(6.0))
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.tokens.colors.text.primary)
            .child(current_name.chars().take(22).collect::<String>());

        let center_row: gpui::AnyElement = if g_spouses.is_empty() {
            div()
                .flex()
                .justify_center()
                .child(person_chip)
                .into_any_element()
        } else {
            let mut row = div()
                .flex()
                .items_center()
                .justify_center()
                .child(person_chip)
                .child(
                    div()
                        .w(px(10.0))
                        .h(px(1.0))
                        .bg(theme.tokens.colors.border.default),
                );
            for (i, r) in g_spouses.iter().take(2).enumerate() {
                let pid_nav = r.related_person_id.clone();
                let maybe_name = detail
                    .related_people
                    .get(&r.related_person_id)
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let chip_id = format!("gs_chip_{i}");
                if let Some(pname) = maybe_name {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(pname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_person_detail_for_id(pid_nav.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(r.related_person_id.clone()),
                    );
                }
            }
            row.into_any_element()
        };

        // ── Children row ──
        let children_row: gpui::AnyElement = if g_children.is_empty() {
            div().into_any_element()
        } else {
            let mut row = div().flex().flex_wrap().gap_1().justify_center();
            for (i, r) in g_children.iter().take(6).enumerate() {
                let pid_nav = r.related_person_id.clone();
                let maybe_name = detail
                    .related_people
                    .get(&r.related_person_id)
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let chip_id = format!("gc_chip_{i}");
                if let Some(pname) = maybe_name {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(pname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_person_detail_for_id(pid_nav.clone(), cx);
                            })),
                    );
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(chip_id))
                            .px_2()
                            .py_1()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(r.related_person_id.clone()),
                    );
                }
            }
            let extra = g_children.len().saturating_sub(6);
            if extra > 0 {
                row = row.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(theme.corner(4.0))
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(format!("+{extra} more")),
                );
            }
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(mk_connector_v())
                .child(row)
                .into_any_element()
        };

        let graph_box = div()
            .mb_1()
            .p_2()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(theme.corner(4.0))
            .flex()
            .flex_col()
            .items_center()
            .child(parents_row)
            .child(center_row)
            .child(children_row);

        graph_box.into_any_element()
    }
}
