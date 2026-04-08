use gpui::{Context, IntoElement, MouseButton, MouseMoveEvent, SharedString, div, prelude::*, px};

use crate::gui::messages::HistoricalMsg;
use crate::gui::state::historical_state::{YEAR_SLIDER_MAX, YEAR_SLIDER_MIN, YEAR_SLIDER_WIDTH};
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};

impl GpuiRoot {
    pub(crate) fn render_historical(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let total = self.historical.events.len();
        let start = self.historical.page * ITEMS_PER_PAGE;
        let end = (start + ITEMS_PER_PAGE).min(total);
        let total_pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        let current_page = self.historical.page;
        let loading = self.historical.loading;
        let form_show = self.historical.form_show;
        let scope_is_global = self.historical.form_scope == "global";
        let sync_loading = self.historical.sync_loading;
        let sync_progress = self.historical.sync_progress;
        let sync_country_input = self.historical.sync_input_country.clone();
        let current_wiki_lang = self.historical.wiki_lang.clone();
        let year_from = self.historical.year_from;
        let year_to = self.historical.year_to;
        let year_range = (YEAR_SLIDER_MAX - YEAR_SLIDER_MIN) as f32;
        let frac_from = (year_from - YEAR_SLIDER_MIN) as f32 / year_range;
        let frac_to = (year_to - YEAR_SLIDER_MIN) as f32 / year_range;
        let thumb_from_x = frac_from * YEAR_SLIDER_WIDTH;
        let thumb_to_x = frac_to * YEAR_SLIDER_WIDTH;
        let c_track = theme.tokens.colors.border.default;
        let c_range = theme.tokens.colors.accent.default;
        let c_thumb = theme.tokens.colors.text.primary;
        let c_label = theme.tokens.colors.text.secondary;

        let mut col = div()
            .id("historical-scroll")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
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
                        .child(format!("Historical events ({total})")),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .items_center()
                        .child(
                            div()
                                .id("hist_nuevo")
                                .px_2()
                                .py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.status.success)
                                .bg(if form_show {
                                    theme.tokens.colors.status.success.opacity(0.15)
                                } else {
                                    theme.tokens.colors.bg.panel
                                })
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .text_xs()
                                .text_color(theme.tokens.colors.status.success)
                                .child(t.new_event)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.historical.form_show = !this.historical.form_show;
                                    cx.notify();
                                })),
                        )
                        .when(total_pages > 1, |d| {
                            d.child(
                                div()
                                    .id("hist_prev")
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
                                        if this.historical.page > 0 {
                                            this.historical.page -= 1;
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
                                    .id("hist_next")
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
                                        if this.historical.page + 1 < total_pages {
                                            this.historical.page += 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        );

        col = col.child(
            div()
                .p_2()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.sync_from_wikipedia),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_end()
                        .child(
                            // ── Dual-thumb year range slider ────────────────────
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    // Year labels row
                                    div()
                                        .w(px(YEAR_SLIDER_WIDTH + 12.0))
                                        .relative()
                                        .h(px(14.0))
                                        .child(
                                            div()
                                                .absolute()
                                                .left(px(thumb_from_x))
                                                .text_size(px(9.0))
                                                .text_color(c_label)
                                                .child(year_from.to_string()),
                                        )
                                        .child(
                                            div()
                                                .absolute()
                                                .left(px(thumb_to_x))
                                                .text_size(px(9.0))
                                                .text_color(c_label)
                                                .child(year_to.to_string()),
                                        ),
                                )
                                .child(
                                    // Track + thumbs container
                                    div()
                                        .id("year_slider_bar")
                                        .w(px(YEAR_SLIDER_WIDTH + 12.0))
                                        .h(px(18.0))
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .on_mouse_move(cx.listener(
                                            |this, event: &MouseMoveEvent, _, cx| {
                                                if this.historical.year_slider_dragging.is_some() {
                                                    this.handle_message(
                                                        HistoricalMsg::YearSliderMouseMove {
                                                            screen_x: f32::from(event.position.x),
                                                        },
                                                        cx,
                                                    );
                                                }
                                            },
                                        ))
                                        .on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(
                                                    HistoricalMsg::YearSliderMouseUp,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(
                                            // Track background
                                            div()
                                                .absolute()
                                                .left(px(6.0))
                                                .w(px(YEAR_SLIDER_WIDTH))
                                                .h(px(3.0))
                                                .rounded_full()
                                                .bg(c_track),
                                        )
                                        .child(
                                            // Highlighted range (drag to pan whole range)
                                            div()
                                                .id("year_slider_range")
                                                .absolute()
                                                .left(px(6.0 + thumb_from_x))
                                                .w(px((thumb_to_x - thumb_from_x).max(0.0)))
                                                .h(px(3.0))
                                                .rounded_full()
                                                .bg(c_range)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                                        this.handle_message(
                                                            HistoricalMsg::YearSliderMouseDown {
                                                                thumb: 2,
                                                                screen_x: f32::from(event.position.x),
                                                            },
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        )
                                        .child(
                                            // "From" thumb
                                            div()
                                                .id("year_slider_from_thumb")
                                                .absolute()
                                                .left(px(thumb_from_x))
                                                .w(px(12.0))
                                                .h(px(12.0))
                                                .rounded_full()
                                                .bg(c_thumb)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                                        this.handle_message(
                                                            HistoricalMsg::YearSliderMouseDown {
                                                                thumb: 0,
                                                                screen_x: f32::from(
                                                                    event.position.x,
                                                                ),
                                                            },
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        )
                                        .child(
                                            // "To" thumb
                                            div()
                                                .id("year_slider_to_thumb")
                                                .absolute()
                                                .left(px(thumb_to_x))
                                                .w(px(12.0))
                                                .h(px(12.0))
                                                .rounded_full()
                                                .bg(c_thumb)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                                        this.handle_message(
                                                            HistoricalMsg::YearSliderMouseDown {
                                                                thumb: 1,
                                                                screen_x: f32::from(
                                                                    event.position.x,
                                                                ),
                                                            },
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(120.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.local_country),
                                )
                                .child(sync_country_input.clone()),
                        )
                        .child(
                            // Wikipedia language picker
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.wiki_lang_label),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .children(
                                            ["en", "es", "fr", "pt", "de"].map(|lang| {
                                                let is_active = current_wiki_lang == lang;
                                                let lang_str = lang.to_string();
                                                div()
                                                    .id(SharedString::from(format!("wiki_lang_{lang}")))
                                                    .px_2()
                                                    .py_1()
                                                    .text_size(px(10.0))
                                                    .border_1()
                                                    .border_color(if is_active {
                                                        theme.tokens.colors.accent.default
                                                    } else {
                                                        theme.tokens.colors.border.default
                                                    })
                                                    .bg(if is_active {
                                                        theme.tokens.colors.accent.default.opacity(0.15)
                                                    } else {
                                                        theme.tokens.colors.bg.panel
                                                    })
                                                    .text_color(if is_active {
                                                        theme.tokens.colors.accent.default
                                                    } else {
                                                        theme.tokens.colors.text.secondary
                                                    })
                                                    .cursor_pointer()
                                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                    .child(lang)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.handle_message(
                                                            HistoricalMsg::SetWikiLang(lang_str.clone()),
                                                            cx,
                                                        );
                                                    }))
                                            }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("hist_sync_service")
                                .px_3()
                                .py_1()
                                .bg(theme.tokens.colors.accent.default)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                .when(sync_loading, |d| {
                                    d.bg(theme.tokens.colors.bg.selected_inactive)
                                        .text_color(theme.tokens.colors.border.default)
                                })
                                .child(if sync_loading {
                                    t.syncing_label
                                } else {
                                    t.sync_service
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.historical.sync_loading {
                                        return;
                                    }
                                    this.sync_historical_from_service(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.historical_sync_hint),
                )
                .when(sync_loading, |col| {
                    let (processed, total) = sync_progress.unwrap_or((0, 1));
                    let total_f = total.max(1) as f32;
                    let frac = (processed as f32 / total_f).clamp(0.0, 1.0);
                    let bar_w = 340.0_f32;
                    let fill_w = (bar_w * frac).max(4.0);
                    col.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .mt_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("Year {} of {}", processed, total)),
                            )
                            .child(
                                div()
                                    .w(px(bar_w))
                                    .h(px(6.0))
                                    .bg(theme.tokens.colors.border.default)
                                    .rounded(px(3.0))
                                    .child(
                                        div()
                                            .w(px(fill_w))
                                            .h(px(6.0))
                                            .bg(theme.tokens.colors.accent.default)
                                            .rounded(px(3.0)),
                                    ),
                            ),
                    )
                }),
        );

        // Form panel
        if form_show {
            let title_input = self.historical.input_title.clone();
            let start_year_input = self.historical.input_start_year.clone();
            let end_year_input = self.historical.input_end_year.clone();
            let desc_input = self.historical.input_desc.clone();
            let source_url_input = self.historical.input_source_url.clone();
            let match_terms_input = self.historical.input_match_terms.clone();

            let form = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.status.success)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.status.success)
                        .child(t.historical_new_event_title),
                )
                // Title
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.historical_title_label),
                        )
                        .child(title_input.clone()),
                )
                // Start/End year row
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(110.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.historical_start_year),
                                )
                                .child(start_year_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(110.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.historical_end_year),
                                )
                                .child(end_year_input.clone()),
                        ),
                )
                // Scope
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.historical_scope),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(
                                    div()
                                        .id("scope_global")
                                        .px_2()
                                        .py_1()
                                        .border_1()
                                        .border_color(theme.tokens.colors.border.default)
                                        .text_xs()
                                        .cursor_pointer()
                                        .when(scope_is_global, |d| {
                                            d.bg(theme.tokens.colors.accent.default)
                                                .text_color(theme.tokens.colors.text.inverse)
                                        })
                                        .when(!scope_is_global, |d| {
                                            d.bg(theme.tokens.colors.bg.panel)
                                                .text_color(theme.tokens.colors.text.secondary)
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        })
                                        .child(t.historical_global)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.historical.form_scope = "global".to_string();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("scope_local")
                                        .px_2()
                                        .py_1()
                                        .border_1()
                                        .border_color(theme.tokens.colors.border.default)
                                        .text_xs()
                                        .cursor_pointer()
                                        .when(!scope_is_global, |d| {
                                            d.bg(theme.tokens.colors.accent.default)
                                                .text_color(theme.tokens.colors.text.inverse)
                                        })
                                        .when(scope_is_global, |d| {
                                            d.bg(theme.tokens.colors.bg.panel)
                                                .text_color(theme.tokens.colors.text.secondary)
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        })
                                        .child(t.historical_local)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.historical.form_scope = "local".to_string();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                // Description
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.historical_description),
                        )
                        .child(desc_input.clone()),
                )
                // Source URL
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.historical_source_url),
                        )
                        .child(source_url_input.clone()),
                )
                // Match terms
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.historical_match_terms),
                        )
                        .child(match_terms_input.clone()),
                )
                // Buttons
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .mt_1()
                        .child(
                            div()
                                .id("hist_form_save")
                                .px_3()
                                .py_1()
                                .bg(theme.tokens.colors.accent.default)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                .child(t.save)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_historical_form(cx);
                                })),
                        )
                        .child(
                            div()
                                .id("hist_form_cancel")
                                .px_3()
                                .py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(theme.tokens.colors.bg.panel)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child("\u{2715} Cancel")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.historical.form_show = false;
                                    cx.notify();
                                })),
                        ),
                );
            col = col.child(form);
        }

        if loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.historical_loading),
            );
        }

        if total == 0 && !loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.historical_none),
            );
        } else if total > 0 {
            let mut list = div()
                .id("historical-list")
                .flex()
                .flex_col()
                .gap_1()
                .overflow_scroll()
                .scrollbar_width(gpui::px(8.0))
                .flex_grow();

            for event in &self.historical.events[start..end] {
                let years = if event.start_year == event.end_year {
                    format!("{}", event.start_year)
                } else {
                    format!("{} \u{2013} {}", event.start_year, event.end_year)
                };
                let desc = event.description.clone().unwrap_or_default();
                list = list.child(
                    div()
                        .p_2()
                        .bg(theme.tokens.colors.bg.panel)
                        .border_1()
                        .border_color(theme.tokens.colors.border.default)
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
                                        .text_xs()
                                        .text_color(theme.tokens.colors.accent.default)
                                        .child(years),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.tokens.colors.text.primary)
                                        .child(event.title.clone()),
                                ),
                        )
                        .when(!desc.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(desc.chars().take(200).collect::<String>()),
                            )
                        }),
                );
            }
            col = col.child(list);
        }

        col
    }
}
