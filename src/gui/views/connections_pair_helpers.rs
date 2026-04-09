use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::theme::{AppTheme, ThemeMode};
use familybook::db::people::PersonLookupRow;

pub(super) fn filter_by_name(list: &[PersonLookupRow], filter: &str) -> Vec<PersonLookupRow> {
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

pub(super) fn make_person_col_base(theme: &AppTheme) -> gpui::Div {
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

pub(super) fn render_pair_result(
    theme: &AppTheme,
    loading: bool,
    people_loading: bool,
    result: Option<&familybook::db::connection::ConnectionView>,
    pair_searching: &'static str,
    pair_loading: &'static str,
    pair_select_hint: &'static str,
    pair_not_found: &'static str,
) -> gpui::AnyElement {
    if loading {
        return div()
            .text_xs()
            .text_color(theme.tokens.colors.text.disabled)
            .child(pair_searching)
            .into_any_element();
    }
    if people_loading {
        return div()
            .text_xs()
            .text_color(theme.tokens.colors.text.disabled)
            .child(pair_loading)
            .into_any_element();
    }

    let Some(result) = result else {
        return div()
            .text_xs()
            .text_color(theme.tokens.colors.text.disabled)
            .child(pair_select_hint)
            .into_any_element();
    };

    if !result.found || result.paths.is_empty() {
        return div()
            .flex()
            .flex_row()
            .gap_2()
            .items_start()
            .child(
                div()
                    .w(px(2.0))
                    .h_full()
                    .bg(theme.tokens.colors.status.warning),
            )
            .child(
                div()
                    .py_2()
                    .px_3()
                    .flex_1()
                    .bg(theme.tokens.colors.bg.panel)
                    .text_sm()
                    .text_color(theme.tokens.colors.status.warning)
                    .child(pair_not_found),
            )
            .into_any_element();
    }

    let rel_label = result
        .relationship
        .clone()
        .unwrap_or_else(|| "Relationship found".to_string());

    let mut result_col = div().flex().flex_row().gap_2().items_start().child(
        div()
            .w(px(2.0))
            .h_full()
            .bg(theme.tokens.colors.status.success),
    );

    let mut inner = div()
        .py_2()
        .px_3()
        .flex_1()
        .bg(theme.tokens.colors.bg.panel)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.status.success)
                .child(rel_label),
        );

    for (path_idx, path_result) in result.paths.iter().take(3).enumerate() {
        let mut path_div = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(format!("{}.", path_idx + 1)),
            );

        for (step_idx, step) in path_result.steps.iter().enumerate() {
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
                    .text_color(theme.tokens.colors.text.primary)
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

    result_col = result_col.child(inner);
    result_col.into_any_element()
}
