use gpui::{Context, IntoElement, div, prelude::*, px};

use super::connections_hub_helpers::{
    filter_people, make_col_header, make_list_col_base, make_scrollable_rows, render_hub_result,
};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button, list_row};
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(super) fn render_connections_hub(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let people_loading = self.explorer.people_lookup_loading;
        let hub_loading = self.conn.hub_loading;
        let hub_id = self.conn.hub_id.clone();
        let hub_people = self.conn.hub_people.clone();

        // Read all filter content upfront (avoids multiple &mut cx borrows later)
        let hub_filter = self.conn.hub_person_input.read(cx).content().to_lowercase();
        let add_filter = self.conn.hub_add_input.read(cx).content().to_lowercase();

        // Hub person filtered list
        let filtered_hub: Vec<_> = filter_people(&self.explorer.person_lookup, &hub_filter);
        let hub_total = filtered_hub.len();
        let hub_page = self.conn.hub_person_page;
        let hub_start = hub_page * ITEMS_PER_PAGE;
        let hub_end = (hub_start + ITEMS_PER_PAGE).min(hub_total);
        let hub_items: Vec<_> = filtered_hub[hub_start..hub_end].to_vec();
        let hub_total_pages = hub_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // Add-people filtered list
        let filtered_add: Vec<_> = filter_people(&self.explorer.person_lookup, &add_filter);
        let add_total = filtered_add.len();
        let add_page = self.conn.hub_add_page;
        let add_start = add_page * ITEMS_PER_PAGE;
        let add_end = (add_start + ITEMS_PER_PAGE).min(add_total);
        let add_items: Vec<_> = filtered_add[add_start..add_end].to_vec();
        let add_total_pages = add_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // Build hub person column
        let mut hub_col = make_list_col_base(theme);
        hub_col = hub_col.child(make_col_header(
            theme,
            cx,
            "Hub person",
            "hub_prev",
            "hub_next",
            hub_page,
            hub_total_pages,
            |this, cx| {
                if this.conn.hub_person_page > 0 {
                    this.conn.hub_person_page -= 1;
                }
                cx.notify();
            },
            move |this, cx| {
                if this.conn.hub_person_page + 1 < hub_total_pages {
                    this.conn.hub_person_page += 1;
                }
                cx.notify();
            },
        ));
        hub_col = hub_col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel_muted)
                .child(self.conn.hub_person_input.clone()),
        );
        let mut hub_rows = make_scrollable_rows("hub-person-rows", theme);
        for (idx, person) in hub_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = hub_id.as_deref() == Some(pid.as_str());
            let row = list_row(theme, is_selected, false, false)
                .id(("hub_person_row", hub_start + idx))
                .text_xs()
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.conn.hub_id = Some(pid.clone());
                    this.conn.hub_result = None;
                    cx.notify();
                }));
            hub_rows = hub_rows.child(row);
        }
        hub_col = hub_col.child(hub_rows);

        // Build add-people column
        let mut add_col = make_list_col_base(theme);
        add_col = add_col.child(make_col_header(
            theme,
            cx,
            "Add persons",
            "add_prev",
            "add_next",
            add_page,
            add_total_pages,
            |this, cx| {
                if this.conn.hub_add_page > 0 {
                    this.conn.hub_add_page -= 1;
                }
                cx.notify();
            },
            move |this, cx| {
                if this.conn.hub_add_page + 1 < add_total_pages {
                    this.conn.hub_add_page += 1;
                }
                cx.notify();
            },
        ));
        add_col = add_col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel_muted)
                .child(self.conn.hub_add_input.clone()),
        );
        let mut add_rows = make_scrollable_rows("hub-add-rows", theme);
        for (idx, person) in add_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let already_added = hub_people.contains(&pid);
            let is_hub = hub_id.as_deref() == Some(pid.as_str());
            let row = div()
                .id(("hub_add_row", add_start + idx))
                .px_2()
                .py_1()
                .cursor_pointer()
                .text_xs()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .when(already_added, |d| {
                    d.bg(theme.tokens.colors.status.success.opacity(0.1))
                        .text_color(theme.tokens.colors.status.success)
                })
                .when(!already_added && !is_hub, |d| {
                    d.text_color(theme.tokens.colors.text.secondary)
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                })
                .when(is_hub, |d| d.text_color(theme.tokens.colors.text.disabled))
                .child(name)
                .when(!is_hub, |d| {
                    let pid2 = pid.clone();
                    d.child(
                        div()
                            .id(("hub_add_toggle", add_start + idx))
                            .text_xs()
                            .text_color(if already_added {
                                theme.tokens.colors.status.error
                            } else {
                                theme.tokens.colors.accent.default
                            })
                            .child(if already_added { "✕" } else { "+" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.conn.hub_people.contains(&pid2) {
                                    this.conn.hub_people.retain(|p| p != &pid2);
                                } else {
                                    this.conn.hub_people.push(pid2.clone());
                                }
                                this.conn.hub_result = None;
                                cx.notify();
                            })),
                    )
                });
            add_rows = add_rows.child(row);
        }
        add_col = add_col.child(add_rows);

        // Build selected-people column
        let mut selected_col = div()
            .w(px(180.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(theme.corner(3.0))
            .overflow_hidden();

        selected_col = selected_col.child(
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
                        .child(format!("Selected ({})", hub_people.len())),
                )
                .when(!hub_people.is_empty(), |d| {
                    d.child(
                        div()
                            .id("hub_clear_all")
                            .px_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.status.error)
                            .cursor_pointer()
                            .hover(|h| h.text_color(theme.tokens.colors.status.error.opacity(0.8)))
                            .child(t.hub_clear)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.conn.hub_people.clear();
                                this.conn.hub_result = None;
                                cx.notify();
                            })),
                    )
                }),
        );

        let mut sel_rows = make_scrollable_rows("hub-selected-rows", theme);
        if hub_people.is_empty() {
            sel_rows = sel_rows.child(
                div()
                    .px_2()
                    .py_2()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.hub_no_person),
            );
        } else {
            for (idx, pid) in hub_people.iter().enumerate() {
                let name = self
                    .explorer
                    .person_lookup
                    .iter()
                    .find(|p| &p.person_id == pid)
                    .and_then(|p| p.name.clone())
                    .unwrap_or_else(|| pid.clone());
                let pid2 = pid.clone();
                let row = div()
                    .id(("hub_sel_row", idx))
                    .px_2()
                    .py_1()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.primary)
                    .child(div().flex_grow().overflow_hidden().child(name))
                    .child(
                        div()
                            .id(("hub_remove_row", idx))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.error)
                            .cursor_pointer()
                            .hover(|h| h.text_color(theme.tokens.colors.status.error.opacity(0.8)))
                            .child("✕")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.conn.hub_people.retain(|p| p != &pid2);
                                this.conn.hub_result = None;
                                cx.notify();
                            })),
                    );
                sel_rows = sel_rows.child(row);
            }
        }
        selected_col = selected_col.child(sel_rows);

        // Find button
        let can_search =
            hub_id.is_some() && !hub_people.is_empty() && !hub_loading && !people_loading;
        let find_btn = button(
            theme,
            if hub_loading {
                "Searching..."
            } else if people_loading {
                "Loading people..."
            } else {
                "Find hub relationships"
            },
            ButtonVariant::Primary,
            ControlSize::Sm,
            !can_search,
        )
        .id("find_hub_btn")
        .on_click(cx.listener(|this, _, _, cx| {
            if this.conn.hub_id.is_none()
                || this.conn.hub_people.is_empty()
                || this.conn.hub_loading
                || this.explorer.people_lookup_loading
            {
                return;
            }
            this.find_hub_connections(cx);
        }));

        // Result panel
        let result_panel = render_hub_result(
            theme,
            hub_loading,
            &hub_id,
            &self.explorer.person_lookup,
            self.conn.hub_result.clone(),
            t.hub_searching,
            t.hub_search_hint,
        );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(self.render_conn_tabs(cx))
            .child(
                div()
                    .id("hub-content")
                    .flex()
                    .flex_col()
                    .flex_grow()
                    .overflow_scroll()
                    .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                    .p_2()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(t.hub_hint),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .h(px(280.0))
                            .child(hub_col)
                            .child(add_col)
                            .child(selected_col),
                    )
                    .child(find_btn)
                    .child(result_panel),
            )
    }
}
