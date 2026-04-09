use gpui::{Context, IntoElement, div, prelude::*};

use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, View, i18n};
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(crate) fn render_dedupe(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let total = self.dedupe_candidates.len();
        let start = self.dedupe_page * ITEMS_PER_PAGE;
        let end = (start + ITEMS_PER_PAGE).min(total);
        let total_pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        let current_page = self.dedupe_page;
        let loading = self.dedupe_loading;

        let mut col = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .p_3()
            .gap_2();

        col = col.child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(format!("{} ({total})", t.menu_duplicates)),
                )
                .when(total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .id("dupe_prev")
                                    .px_2()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child("\u{2190}")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.dedupe_page > 0 {
                                            this.dedupe_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}/{}", current_page + 1, total_pages)),
                            )
                            .child(
                                div()
                                    .id("dupe_next")
                                    .px_2()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child("\u{2192}")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.dedupe_page + 1 < total_pages {
                                            this.dedupe_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                }),
        );

        if loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.loading_dupes),
            );
        }

        if total == 0 && !loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.no_dupes),
            );
        } else if total > 0 {
            let mut list = div()
                .id("dedupe-list")
                .flex()
                .flex_col()
                .gap_1()
                .overflow_scroll()
                .scrollbar_width(gpui::px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                .flex_grow();

            for (idx, candidate) in self.dedupe_candidates[start..end].iter().enumerate() {
                let left_name = candidate
                    .left
                    .name
                    .clone()
                    .unwrap_or_else(|| candidate.left.person_id.clone());
                let right_name = candidate
                    .right
                    .name
                    .clone()
                    .unwrap_or_else(|| candidate.right.person_id.clone());
                let left_lifespan = candidate.left.lifespan.clone().unwrap_or_default();
                let right_lifespan = candidate.right.lifespan.clone().unwrap_or_default();
                let reasons = candidate.reasons.join(", ");
                let left_pid = candidate.left.person_id.clone();
                let right_pid = candidate.right.person_id.clone();
                let ignore_left_pid = candidate.left.person_id.clone();
                let ignore_right_pid = candidate.right.person_id.clone();
                list = list.child(
                    div()
                        .id(("dupe", start + idx))
                        .p_2()
                        .bg(theme.tokens.colors.bg.panel)
                        .border_1()
                        .border_color(theme.tokens.colors.status.error.opacity(0.3))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .id(("dupe_left", start + idx))
                                                .text_sm()
                                                .text_color(theme.tokens.colors.accent.default)
                                                .cursor_pointer()
                                                .hover(|h| {
                                                    h.text_color(theme.tokens.colors.accent.hover)
                                                })
                                                .child(left_name)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.active_view = View::Explorer;
                                                    this.load_person_detail_for_id(
                                                        left_pid.clone(),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .when(!left_lifespan.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.tokens.colors.text.disabled)
                                                    .child(left_lifespan.clone()),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("\u{2194}"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .id(("dupe_right", start + idx))
                                                .text_sm()
                                                .text_color(theme.tokens.colors.accent.default)
                                                .cursor_pointer()
                                                .hover(|h| {
                                                    h.text_color(theme.tokens.colors.accent.hover)
                                                })
                                                .child(right_name)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.active_view = View::Explorer;
                                                    this.load_person_detail_for_id(
                                                        right_pid.clone(),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .when(!right_lifespan.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.tokens.colors.text.disabled)
                                                    .child(right_lifespan.clone()),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .px_1()
                                        .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.status.warning)
                                        .child(format!("score {}", candidate.score)),
                                ),
                        )
                        .when(!reasons.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(reasons),
                            )
                        })
                        .child(
                            div().flex().justify_end().mt_1().child(
                                div()
                                    .id(("dupe_ignore", start + idx))
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .when(loading, |d| {
                                        d.text_color(theme.tokens.colors.text.disabled)
                                    })
                                    .when(!loading, |d| {
                                        d.cursor_pointer()
                                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.ignore_dedupe_pair(
                                                    ignore_left_pid.clone(),
                                                    ignore_right_pid.clone(),
                                                    cx,
                                                );
                                            }))
                                    })
                                    .child(t.ignore_pair),
                            ),
                        ),
                );
            }
            col = col.child(list);
        }

        col
    }
}
