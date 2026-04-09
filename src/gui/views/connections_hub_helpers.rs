use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::GpuiRoot;
use crate::gui::theme::{AppTheme, ThemeMode};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use familybook::db::people::PersonLookupRow;

pub(super) fn filter_people(list: &[PersonLookupRow], filter: &str) -> Vec<PersonLookupRow> {
    if filter.is_empty() {
        list.to_vec()
    } else {
        list.iter()
            .filter(|p| {
                p.name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(filter)
                    || p.person_id.to_lowercase().contains(filter)
            })
            .cloned()
            .collect()
    }
}

pub(super) fn make_list_col_base(theme: &AppTheme) -> gpui::Div {
    div()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.tokens.colors.bg.panel_muted)
        .rounded(theme.corner(3.0))
        .overflow_hidden()
}

pub(super) fn make_scrollable_rows(id: &'static str, theme: &AppTheme) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .overflow_scroll()
        .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
        .flex_grow()
}

pub(super) fn make_col_header(
    theme: &AppTheme,
    cx: &mut gpui::Context<GpuiRoot>,
    label: &'static str,
    prev_id: &'static str,
    next_id: &'static str,
    page: usize,
    total_pages: usize,
    on_prev: impl Fn(&mut GpuiRoot, &mut gpui::Context<GpuiRoot>) + 'static,
    on_next: impl Fn(&mut GpuiRoot, &mut gpui::Context<GpuiRoot>) + 'static,
) -> impl IntoElement {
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
                .child(label),
        )
        .when(total_pages > 1, |d| {
            d.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        button(theme, "<", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id(prev_id)
                            .on_click(cx.listener(move |this, _, _, cx| on_prev(this, cx))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{}/{}", page + 1, total_pages)),
                    )
                    .child(
                        button(theme, ">", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id(next_id)
                            .on_click(cx.listener(move |this, _, _, cx| on_next(this, cx))),
                    ),
            )
        })
}

pub(super) fn render_hub_result(
    theme: &AppTheme,
    hub_loading: bool,
    hub_id: &Option<String>,
    person_lookup: &[PersonLookupRow],
    hub_result: Option<std::sync::Arc<Vec<familybook::db::connection::MultiConnectionEntry>>>,
    hub_searching: &'static str,
    hub_search_hint: &'static str,
) -> gpui::AnyElement {
    if hub_loading {
        return div()
            .text_xs()
            .text_color(theme.tokens.colors.text.disabled)
            .child(hub_searching)
            .into_any_element();
    }

    let Some(entries) = hub_result else {
        return div()
            .text_xs()
            .text_color(theme.tokens.colors.text.disabled)
            .child(hub_search_hint)
            .into_any_element();
    };

    let hub_name = hub_id
        .as_ref()
        .and_then(|hid| {
            person_lookup
                .iter()
                .find(|p| &p.person_id == hid)
                .and_then(|p| p.name.clone())
        })
        .unwrap_or_else(|| hub_id.clone().unwrap_or_default());

    let mut results_div = div().flex().flex_col().gap_1().child(
        div()
            .text_xs()
            .text_color(theme.tokens.colors.text.secondary)
            .child(format!("Relationships with {}:", hub_name)),
    );

    for entry in entries.iter() {
        let tgt_name = entry
            .target
            .name
            .clone()
            .unwrap_or_else(|| entry.target.person_id.clone());

        let (accent, status_text) = if entry.found {
            let rel = entry
                .relationship
                .clone()
                .unwrap_or_else(|| "relationship".to_string());
            (theme.tokens.colors.status.success, rel)
        } else {
            (
                theme.tokens.colors.status.warning,
                "no relationship".to_string(),
            )
        };

        let mut entry_div = div()
            .flex()
            .flex_row()
            .gap_2()
            .items_start()
            .child(div().w(px(2.0)).h_full().bg(accent));

        let mut inner = div()
            .py_1()
            .px_2()
            .flex_1()
            .bg(theme.tokens.colors.bg.panel)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(tgt_name),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(accent)
                            .child(format!("({status_text})")),
                    ),
            );

        if entry.found {
            if let Some(first_path) = entry.paths.first() {
                let mut path_div = div().flex().flex_row().flex_wrap().gap_1().items_center();

                for (step_idx, step) in first_path.steps.iter().enumerate() {
                    let step_name = step
                        .person
                        .name
                        .clone()
                        .unwrap_or_else(|| step.person.person_id.clone());
                    if step_idx > 0 {
                        path_div = path_div.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child("›"),
                        );
                    }
                    path_div = path_div.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(step_name),
                    );
                    if let Some(edge) = &step.edge_to_next {
                        path_div = path_div.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.tech.code_inline)
                                .child(format!("[{edge}]")),
                        );
                    }
                }
                inner = inner.child(path_div);
            }
        }

        entry_div = entry_div.child(inner);
        results_div = results_div.child(entry_div);
    }

    results_div.into_any_element()
}
