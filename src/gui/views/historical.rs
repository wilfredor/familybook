use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, ITEMS_PER_PAGE};

impl GpuiRoot {
    pub(crate) fn render_historical(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.historical_events.len();
        let start = self.historical_page * ITEMS_PER_PAGE;
        let end = (start + ITEMS_PER_PAGE).min(total);
        let total_pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        let current_page = self.historical_page;
        let loading = self.historical_loading;
        let form_show = self.historical_form_show;
        let scope_is_global = self.historical_form_scope == "global";
        let sync_loading = self.historical_sync_loading;
        let sync_progress = self.historical_sync_progress;
        let sync_year_from_input = self.historical_sync_input_year_from.clone();
        let sync_year_to_input = self.historical_sync_input_year_to.clone();
        let sync_country_input = self.historical_sync_input_country.clone();

        let mut col = div()
            .id("historical-scroll")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x282C34))
            .overflow_scroll()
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
                        .text_color(rgb(0xABB2BF))
                        .child(format!("Eventos históricos ({total})")),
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
                                .border_color(rgb(0x98C379))
                                .bg(if form_show {
                                    rgb(0x1F3A2B)
                                } else {
                                    rgb(0x21252B)
                                })
                                .cursor_pointer()
                                .hover(|h| h.bg(rgb(0x2C313C)))
                                .text_xs()
                                .text_color(rgb(0x98C379))
                                .child("+ Nuevo evento")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.historical_form_show = !this.historical_form_show;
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
                                    .border_color(rgb(0x3E4451))
                                    .bg(rgb(0x21252B))
                                    .cursor_pointer()
                                    .hover(|h| h.bg(rgb(0x2C313C)))
                                    .text_xs()
                                    .child("\u{2190}")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.historical_page > 0 {
                                            this.historical_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(div().text_xs().text_color(rgb(0x828997)).child(format!(
                                "{}/{}",
                                current_page + 1,
                                total_pages
                            )))
                            .child(
                                div()
                                    .id("hist_next")
                                    .px_2()
                                    .py_1()
                                    .border_1()
                                    .border_color(rgb(0x3E4451))
                                    .bg(rgb(0x21252B))
                                    .cursor_pointer()
                                    .hover(|h| h.bg(rgb(0x2C313C)))
                                    .text_xs()
                                    .child("\u{2192}")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.historical_page + 1 < total_pages {
                                            this.historical_page += 1;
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
                .bg(rgb(0x21252B))
                .border_1()
                .border_color(rgb(0x3E4451))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x9DA5B4))
                        .child("Sincronizar desde servicio (Wikipedia)"),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_end()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(88.0))
                                .child(div().text_xs().text_color(rgb(0x828997)).child("Año desde"))
                                .child(sync_year_from_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(88.0))
                                .child(div().text_xs().text_color(rgb(0x828997)).child("Año hasta"))
                                .child(sync_year_to_input.clone()),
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
                                        .text_color(rgb(0x828997))
                                        .child("País local"),
                                )
                                .child(sync_country_input.clone()),
                        )
                        .child(
                            div()
                                .id("hist_sync_service")
                                .px_3()
                                .py_1()
                                .bg(rgb(0x61AFEF))
                                .text_xs()
                                .text_color(rgb(0x1D2126))
                                .cursor_pointer()
                                .hover(|h| h.bg(rgb(0x529AD7)))
                                .when(sync_loading, |d| {
                                    d.bg(rgb(0x5C6370)).text_color(rgb(0x3E4451))
                                })
                                .child(if sync_loading {
                                    "\u{21BA} Sincronizando..."
                                } else {
                                    "\u{21BA} Sync servicio"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.historical_sync_loading {
                                        return;
                                    }
                                    this.sync_historical_from_service(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x5C6370))
                        .child("Importa 1 evento global y 1 local por año (rango máximo 80 años)."),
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
                                    .text_color(rgb(0x828997))
                                    .child(format!("Año {} de {}", processed, total)),
                            )
                            .child(
                                div()
                                    .w(px(bar_w))
                                    .h(px(6.0))
                                    .bg(rgb(0x3E4451))
                                    .rounded(px(3.0))
                                    .child(
                                        div()
                                            .w(px(fill_w))
                                            .h(px(6.0))
                                            .bg(rgb(0x61AFEF))
                                            .rounded(px(3.0)),
                                    ),
                            ),
                    )
                }),
        );

        // Form panel
        if form_show {
            let title_input = self.historical_input_title.clone();
            let start_year_input = self.historical_input_start_year.clone();
            let end_year_input = self.historical_input_end_year.clone();
            let desc_input = self.historical_input_desc.clone();
            let source_url_input = self.historical_input_source_url.clone();
            let match_terms_input = self.historical_input_match_terms.clone();

            let form = div()
                .p_3()
                .bg(rgb(0x21252B))
                .border_1()
                .border_color(rgb(0x98C379))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x98C379))
                        .child("Nuevo evento histórico"),
                )
                // Title
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(rgb(0x828997)).child("Título *"))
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
                                        .text_color(rgb(0x828997))
                                        .child("Año inicio *"),
                                )
                                .child(start_year_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(110.0))
                                .child(div().text_xs().text_color(rgb(0x828997)).child("Año fin"))
                                .child(end_year_input.clone()),
                        ),
                )
                // Scope
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(rgb(0x828997)).child("Alcance"))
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
                                        .border_color(rgb(0x3E4451))
                                        .text_xs()
                                        .cursor_pointer()
                                        .when(scope_is_global, |d| {
                                            d.bg(rgb(0x61AFEF)).text_color(rgb(0x1D2126))
                                        })
                                        .when(!scope_is_global, |d| {
                                            d.bg(rgb(0x21252B))
                                                .text_color(rgb(0x9DA5B4))
                                                .hover(|h| h.bg(rgb(0x2C313C)))
                                        })
                                        .child("Global")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.historical_form_scope = "global".to_string();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("scope_local")
                                        .px_2()
                                        .py_1()
                                        .border_1()
                                        .border_color(rgb(0x3E4451))
                                        .text_xs()
                                        .cursor_pointer()
                                        .when(!scope_is_global, |d| {
                                            d.bg(rgb(0x61AFEF)).text_color(rgb(0x1D2126))
                                        })
                                        .when(scope_is_global, |d| {
                                            d.bg(rgb(0x21252B))
                                                .text_color(rgb(0x9DA5B4))
                                                .hover(|h| h.bg(rgb(0x2C313C)))
                                        })
                                        .child("Local")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.historical_form_scope = "local".to_string();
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
                                .text_color(rgb(0x828997))
                                .child("Descripción"),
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
                                .text_color(rgb(0x828997))
                                .child("URL fuente"),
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
                                .text_color(rgb(0x828997))
                                .child("Términos de coincidencia (separados por coma)"),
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
                                .bg(rgb(0x61AFEF))
                                .text_xs()
                                .text_color(rgb(0x1D2126))
                                .cursor_pointer()
                                .hover(|h| h.bg(rgb(0x529AD7)))
                                .child("Guardar")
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
                                .border_color(rgb(0x3E4451))
                                .bg(rgb(0x21252B))
                                .text_xs()
                                .text_color(rgb(0x9DA5B4))
                                .cursor_pointer()
                                .hover(|h| h.bg(rgb(0x2C313C)))
                                .child("\u{2715} Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.historical_form_show = false;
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
                    .text_color(rgb(0x5C6370))
                    .child("Cargando eventos históricos..."),
            );
        }

        if total == 0 && !loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("No hay eventos históricos cargados."),
            );
        } else if total > 0 {
            let mut list = div()
                .id("historical-list")
                .flex()
                .flex_col()
                .gap_1()
                .overflow_scroll()
                .flex_grow();

            for event in &self.historical_events[start..end] {
                let years = if event.start_year == event.end_year {
                    format!("{}", event.start_year)
                } else {
                    format!("{} \u{2013} {}", event.start_year, event.end_year)
                };
                let desc = event.description.clone().unwrap_or_default();
                list = list.child(
                    div()
                        .p_2()
                        .bg(rgb(0x21252B))
                        .border_1()
                        .border_color(rgb(0x3E4451))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .child(div().text_xs().text_color(rgb(0x61AFEF)).child(years))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(0xABB2BF))
                                        .child(event.title.clone()),
                                ),
                        )
                        .when(!desc.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x828997))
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
