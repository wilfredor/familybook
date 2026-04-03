use gpui::{Context, IntoElement, div, prelude::*, px};

use super::connections_pair_helpers::{
    filter_by_name, make_person_col_base, make_scrollable_rows, render_pair_result,
};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button, list_row};
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};

impl GpuiRoot {
    pub(super) fn render_connections_pair(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let people_loading = self.explorer.people_lookup_loading;

        // Read all filters upfront (avoids repeated &mut cx borrows)
        let src_filter = self.conn.source_input.read(cx).content().to_lowercase();
        let tgt_filter = self.conn.target_input.read(cx).content().to_lowercase();

        let filtered_src: Vec<_> = filter_by_name(&self.explorer.person_lookup, &src_filter);
        let filtered_tgt: Vec<_> = filter_by_name(&self.explorer.person_lookup, &tgt_filter);

        let src_total = filtered_src.len();
        let tgt_total = filtered_tgt.len();

        let src_page = self.conn.source_page;
        let src_start = src_page * ITEMS_PER_PAGE;
        let src_end = (src_start + ITEMS_PER_PAGE).min(src_total);
        let src_items: Vec<_> = filtered_src[src_start..src_end].to_vec();
        let src_id = self.conn.source_id.clone();
        let src_total_pages = src_total.div_ceil(ITEMS_PER_PAGE).max(1);

        let tgt_page = self.conn.target_page;
        let tgt_start = tgt_page * ITEMS_PER_PAGE;
        let tgt_end = (tgt_start + ITEMS_PER_PAGE).min(tgt_total);
        let tgt_items: Vec<_> = filtered_tgt[tgt_start..tgt_end].to_vec();
        let tgt_id = self.conn.target_id.clone();
        let tgt_total_pages = tgt_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // ── Source column ─────────────────────────────────────────────────
        let mut src_col = make_person_col_base(theme);
        src_col = src_col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.app)
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.conn_source),
                )
                .when(src_total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                button(theme, "<", ButtonVariant::Subtle, ControlSize::Xs, false)
                                    .id("src_prev")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.conn.source_page > 0 {
                                            this.conn.source_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}/{}", src_page + 1, src_total_pages)),
                            )
                            .child(
                                button(theme, ">", ButtonVariant::Subtle, ControlSize::Xs, false)
                                    .id("src_next")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.conn.source_page + 1 < src_total_pages {
                                            this.conn.source_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                }),
        );
        src_col = src_col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel_muted)
                .child(self.conn.source_input.clone()),
        );
        let mut src_rows = make_scrollable_rows("src-rows");
        for (idx, person) in src_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = src_id.as_deref() == Some(pid.as_str());
            let row = list_row(theme, is_selected, false, false)
                .id(("src_row", src_start + idx))
                .text_xs()
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.conn.source_id = Some(pid.clone());
                    cx.notify();
                }));
            src_rows = src_rows.child(row);
        }
        src_col = src_col.child(src_rows);

        // ── Target column ─────────────────────────────────────────────────
        let mut tgt_col = make_person_col_base(theme);
        tgt_col = tgt_col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.app)
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.conn_destination),
                )
                .when(tgt_total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                button(theme, "<", ButtonVariant::Subtle, ControlSize::Xs, false)
                                    .id("tgt_prev")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.conn.target_page > 0 {
                                            this.conn.target_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}/{}", tgt_page + 1, tgt_total_pages)),
                            )
                            .child(
                                button(theme, ">", ButtonVariant::Subtle, ControlSize::Xs, false)
                                    .id("tgt_next")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.conn.target_page + 1 < tgt_total_pages {
                                            this.conn.target_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                }),
        );
        tgt_col = tgt_col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel_muted)
                .child(self.conn.target_input.clone()),
        );
        let mut tgt_rows = make_scrollable_rows("tgt-rows");
        for (idx, person) in tgt_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = tgt_id.as_deref() == Some(pid.as_str());
            let row = list_row(theme, is_selected, false, false)
                .id(("tgt_row", tgt_start + idx))
                .text_xs()
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.conn.target_id = Some(pid.clone());
                    cx.notify();
                }));
            tgt_rows = tgt_rows.child(row);
        }
        tgt_col = tgt_col.child(tgt_rows);

        // ── Find button ───────────────────────────────────────────────────
        let loading = self.conn.loading;
        let can_search = self.conn.source_id.is_some()
            && self.conn.target_id.is_some()
            && !loading
            && !people_loading;
        let find_btn = button(
            theme,
            if loading {
                t.conn_searching
            } else if people_loading {
                t.conn_loading_people
            } else {
                t.conn_find_btn
            },
            ButtonVariant::Primary,
            ControlSize::Sm,
            !can_search,
        )
        .id("find_conn_btn")
        .on_click(cx.listener(|this, _, _, cx| {
            if this.conn.source_id.is_none()
                || this.conn.target_id.is_none()
                || this.conn.loading
                || this.explorer.people_lookup_loading
            {
                return;
            }
            this.find_connection(cx);
        }));

        // ── Result panel ──────────────────────────────────────────────────
        let result_panel = render_pair_result(
            theme,
            loading,
            people_loading,
            self.conn.result.as_deref(),
            t.pair_searching,
            t.pair_loading,
            t.pair_select_hint,
            t.pair_not_found,
        );

        // ── "Ver en árbol" button — only when a path was found ─────────────
        let path_ids: Vec<String> = self
            .conn
            .result
            .as_ref()
            .filter(|r| r.found && !r.paths.is_empty())
            .map(|r| {
                r.paths[0]
                    .steps
                    .iter()
                    .map(|s| s.person.person_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let has_path = !path_ids.is_empty();
        let show_tree_btn = has_path;

        let tree_btn_row: gpui::AnyElement = if show_tree_btn {
            let theme2 = &self.theme;
            let already_highlighted = !self.tree.highlighted_path_ids.is_empty();
            div()
                .flex()
                .flex_row()
                .gap_2()
                .items_center()
                .child(
                    button(
                        theme2,
                        t.conn_view_tree,
                        ButtonVariant::Subtle,
                        ControlSize::Sm,
                        false,
                    )
                    .id("conn_view_in_tree_btn")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            crate::gui::messages::AppMessage::HighlightPathInTree(path_ids.clone()),
                            cx,
                        );
                    })),
                )
                .when(already_highlighted, |d| {
                    d.child(
                        button(
                            theme2,
                            t.conn_clear_highlight,
                            ButtonVariant::Subtle,
                            ControlSize::Xs,
                            false,
                        )
                        .id("conn_clear_highlight_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                crate::gui::messages::AppMessage::ClearTreePathHighlight,
                                cx,
                            );
                        })),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(self.render_conn_tabs(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow()
                    .p_2()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(t.conn_find_hint),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .h(px(320.0))
                            .child(src_col)
                            .child(tgt_col),
                    )
                    .child(find_btn)
                    .child(result_panel)
                    .child(tree_btn_row),
            )
    }
}
