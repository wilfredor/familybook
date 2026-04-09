use gpui::{Context, IntoElement, MouseButton, MouseMoveEvent, div, prelude::*, px};

use crate::gui::messages::HistoricalMsg;
use crate::gui::state::historical_state::{YEAR_SLIDER_MAX, YEAR_SLIDER_MIN, YEAR_SLIDER_WIDTH};
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(crate) fn render_historical(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        // DB-level pagination: events holds only current page
        let total = self.historical.total_count;
        let page_count = self.historical.events.len();
        let _ = page_count;
        let start = self.historical.page * ITEMS_PER_PAGE + 1;
        let end = (self.historical.page * ITEMS_PER_PAGE + self.historical.events.len()).min(total);
        let total_pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        let _current_page = self.historical.page;
        let available_langs = self.historical.available_langs.clone();
        let filter_lang = self.historical.filter_lang.clone();
        let loading = self.historical.loading;
        let form_show = self.historical.form_show;
        let scope_is_global = self.historical.form_scope == "global";
        let sync_loading = self.historical.sync_loading;
        let sync_progress = self.historical.sync_progress;
        let sync_country_input = self.historical.sync_input_country.clone();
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
        let span_years = (year_to - year_from).abs();
        let c_span = if span_years > 80 {
            theme.tokens.colors.status.error
        } else if span_years > 60 {
            theme.tokens.colors.status.warning
        } else {
            theme.tokens.colors.status.success
        };

        let mut col = div()
            .id("historical-scroll")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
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
                                        this.handle_message(
                                            crate::gui::messages::AppMessage::Historical(
                                                HistoricalMsg::PagePrev,
                                            ),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}-{} / {total}", start.min(end), end)),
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(
                                            crate::gui::messages::AppMessage::Historical(
                                                HistoricalMsg::PageNext,
                                            ),
                                            cx,
                                        );
                                    })),
                            )
                        }),
                ),
        );

        // Language filter pills — only when multiple languages exist in DB
        if available_langs.len() > 1 {
            let bg_panel = theme.tokens.colors.bg.panel;
            let bg_selected = theme.tokens.colors.accent.default;
            let c_text = theme.tokens.colors.text.primary;
            let c_text_inv = theme.tokens.colors.text.inverse;
            let c_border = theme.tokens.colors.border.default;
            let filter_lang_clone = filter_lang.clone();
            let mut pills = div().flex().gap_1().flex_wrap().p_1();
            // "All" pill
            {
                let selected = filter_lang.is_none();
                let fl = filter_lang_clone.clone();
                let _ = fl;
                pills = pills.child(
                    div()
                        .id("lang_all")
                        .px_2()
                        .py_1()
                        .text_xs()
                        .border_1()
                        .border_color(c_border)
                        .bg(if selected { bg_selected } else { bg_panel })
                        .text_color(if selected { c_text_inv } else { c_text })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                crate::gui::messages::AppMessage::Historical(
                                    HistoricalMsg::SetLangFilter(None),
                                ),
                                cx,
                            );
                        }))
                        .child("all"),
                );
            }
            for lang_code in &available_langs {
                let selected = filter_lang.as_deref() == Some(lang_code.as_str());
                let lc = lang_code.clone();
                pills = pills.child(
                    div()
                        .id(gpui::ElementId::Name(
                            format!("lang_pill_{lc}").into(),
                        ))
                        .px_2()
                        .py_1()
                        .text_xs()
                        .border_1()
                        .border_color(c_border)
                        .bg(if selected { bg_selected } else { bg_panel })
                        .text_color(if selected { c_text_inv } else { c_text })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                crate::gui::messages::AppMessage::Historical(
                                    HistoricalMsg::SetLangFilter(Some(lc.clone())),
                                ),
                                cx,
                            );
                        }))
                        .child(lang_code.clone()),
                );
            }
            col = col.child(pills);
        }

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
                                )
                                .child(
                                    // Span indicator
                                    div()
                                        .w(px(YEAR_SLIDER_WIDTH + 12.0))
                                        .flex()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(9.0))
                                                .text_color(c_span)
                                                .child(format!("{span_years} años")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(9.0))
                                                .text_color(theme.tokens.colors.text.disabled)
                                                .child("máx. 80"),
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
                                    .rounded(theme.corner(3.0))
                                    .child(
                                        div()
                                            .w(px(fill_w))
                                            .h(px(6.0))
                                            .bg(theme.tokens.colors.accent.default)
                                            .rounded(theme.corner(3.0)),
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
                .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                .flex_grow();

            for event in &self.historical.events {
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
