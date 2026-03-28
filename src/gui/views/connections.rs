use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::{GpuiRoot, ITEMS_PER_PAGE};

impl GpuiRoot {
    pub(crate) fn render_connections(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.conn_hub_mode {
            self.render_connections_hub(cx).into_any_element()
        } else {
            self.render_connections_pair(cx).into_any_element()
        }
    }

    // -----------------------------------------------------------------------
    // Tab bar shared between both modes
    // -----------------------------------------------------------------------

    fn render_conn_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let hub_mode = self.conn_hub_mode;
        div()
            .flex()
            .flex_row()
            .gap_px()
            .bg(theme.tokens.colors.bg.panel)
            .border_b_1()
            .border_color(theme.tokens.colors.border.default)
            .child(
                div()
                    .id("tab_pair")
                    .px_3()
                    .py_1()
                    .cursor_pointer()
                    .text_xs()
                    .when(!hub_mode, |d| {
                        d.bg(theme.tokens.colors.bg.app)
                            .text_color(theme.tokens.colors.text.primary)
                            .border_b_2()
                            .border_color(theme.tokens.colors.accent.default)
                    })
                    .when(hub_mode, |d| {
                        d.bg(theme.tokens.colors.bg.panel)
                            .text_color(theme.tokens.colors.text.disabled)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Parentesco")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.conn_hub_mode = false;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("tab_hub")
                    .px_3()
                    .py_1()
                    .cursor_pointer()
                    .text_xs()
                    .when(hub_mode, |d| {
                        d.bg(theme.tokens.colors.bg.app)
                            .text_color(theme.tokens.colors.text.primary)
                            .border_b_2()
                            .border_color(theme.tokens.colors.accent.default)
                    })
                    .when(!hub_mode, |d| {
                        d.bg(theme.tokens.colors.bg.panel)
                            .text_color(theme.tokens.colors.text.disabled)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Hub multipersona")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.conn_hub_mode = true;
                        cx.notify();
                    })),
            )
    }

    // -----------------------------------------------------------------------
    // Pair (original two-person) mode
    // -----------------------------------------------------------------------

    fn render_connections_pair(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let people_loading = self.people_lookup_loading;
        // Source filter
        let src_filter = self.conn_source_input.read(cx).content().to_lowercase();
        let filtered_src: Vec<_> = if src_filter.is_empty() {
            self.person_lookup.clone()
        } else {
            self.person_lookup
                .iter()
                .filter(|p| {
                    p.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&src_filter)
                        || p.person_id.to_lowercase().contains(&src_filter)
                })
                .cloned()
                .collect()
        };

        // Target filter
        let tgt_filter = self.conn_target_input.read(cx).content().to_lowercase();
        let filtered_tgt: Vec<_> = if tgt_filter.is_empty() {
            self.person_lookup.clone()
        } else {
            self.person_lookup
                .iter()
                .filter(|p| {
                    p.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&tgt_filter)
                        || p.person_id.to_lowercase().contains(&tgt_filter)
                })
                .cloned()
                .collect()
        };

        let src_total = filtered_src.len();
        let tgt_total = filtered_tgt.len();

        // Source selector
        let src_page = self.conn_source_page;
        let src_start = src_page * ITEMS_PER_PAGE;
        let src_end = (src_start + ITEMS_PER_PAGE).min(src_total);
        let src_items: Vec<_> = filtered_src[src_start..src_end].to_vec();
        let src_id = self.conn_source_id.clone();
        let src_total_pages = src_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // Target selector
        let tgt_page = self.conn_target_page;
        let tgt_start = tgt_page * ITEMS_PER_PAGE;
        let tgt_end = (tgt_start + ITEMS_PER_PAGE).min(tgt_total);
        let tgt_items: Vec<_> = filtered_tgt[tgt_start..tgt_end].to_vec();
        let tgt_id = self.conn_target_id.clone();
        let tgt_total_pages = tgt_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // Build source list column
        let mut src_col = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .overflow_hidden();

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
                        .child("Origen"),
                )
                .when(src_total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .id("src_prev")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child("<")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.conn_source_page > 0 {
                                            this.conn_source_page -= 1;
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
                                div()
                                    .id("src_next")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child(">")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.conn_source_page + 1 < src_total_pages {
                                            this.conn_source_page += 1;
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
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .child(self.conn_source_input.clone()),
        );

        let mut src_rows = div()
            .id("src-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(12.0))
            .flex_grow();
        for (idx, person) in src_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = src_id.as_deref() == Some(pid.as_str());
            let row = div()
                .id(("src_row", src_start + idx))
                .px_2()
                .py_1()
                .cursor_pointer()
                .text_xs()
                .when(is_selected, |d| {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.accent.default)
                })
                .when(!is_selected, |d| {
                    d.text_color(theme.tokens.colors.text.secondary)
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                })
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.conn_source_id = Some(pid.clone());
                    cx.notify();
                }));
            src_rows = src_rows.child(row);
        }
        src_col = src_col.child(src_rows);

        // Build target list column
        let mut tgt_col = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .overflow_hidden();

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
                        .child("Destino"),
                )
                .when(tgt_total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .id("tgt_prev")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child("<")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.conn_target_page > 0 {
                                            this.conn_target_page -= 1;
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
                                div()
                                    .id("tgt_next")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child(">")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.conn_target_page + 1 < tgt_total_pages {
                                            this.conn_target_page += 1;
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
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .child(self.conn_target_input.clone()),
        );

        let mut tgt_rows = div()
            .id("tgt-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(12.0))
            .flex_grow();
        for (idx, person) in tgt_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = tgt_id.as_deref() == Some(pid.as_str());
            let row = div()
                .id(("tgt_row", tgt_start + idx))
                .px_2()
                .py_1()
                .cursor_pointer()
                .text_xs()
                .when(is_selected, |d| {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.accent.default)
                })
                .when(!is_selected, |d| {
                    d.text_color(theme.tokens.colors.text.secondary)
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                })
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.conn_target_id = Some(pid.clone());
                    cx.notify();
                }));
            tgt_rows = tgt_rows.child(row);
        }
        tgt_col = tgt_col.child(tgt_rows);

        // Find button
        let loading = self.conn_loading;
        let can_search = self.conn_source_id.is_some()
            && self.conn_target_id.is_some()
            && !loading
            && !people_loading;
        let find_btn = div()
            .id("find_conn_btn")
            .px_3()
            .py_1()
            .cursor_pointer()
            .text_sm()
            .when(can_search, |d| {
                d.bg(theme.tokens.colors.accent.default)
                    .text_color(theme.tokens.colors.text.inverse)
                    .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.find_connection(cx);
                    }))
            })
            .when(!can_search, |d| {
                d.bg(theme.tokens.colors.border.default)
                    .text_color(theme.tokens.colors.text.disabled)
            })
            .child(if loading {
                "Buscando..."
            } else if people_loading {
                "Cargando personas..."
            } else {
                "Buscar parentesco"
            });

        // Result panel
        let result_panel: gpui::AnyElement = if loading {
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Buscando parentesco...")
                .into_any_element()
        } else if people_loading {
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Cargando personas para parentesco...")
                .into_any_element()
        } else if let Some(result) = self.conn_result.as_ref() {
            if !result.found || result.paths.is_empty() {
                div()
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
                            .child("Sin parentesco encontrado entre estas personas."),
                    )
                    .into_any_element()
            } else {
                let rel_label = result
                    .relationship
                    .clone()
                    .unwrap_or_else(|| "Parentesco encontrado".to_string());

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
        } else {
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Selecciona origen y destino y pulsa Buscar parentesco.")
                .into_any_element()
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
                            .child("Buscar parentesco entre dos personas"),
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
                    .child(result_panel),
            )
    }

    // -----------------------------------------------------------------------
    // Hub (multi-person) mode
    // -----------------------------------------------------------------------

    fn render_connections_hub(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let people_loading = self.people_lookup_loading;
        let hub_loading = self.conn_hub_loading;
        let hub_id = self.conn_hub_id.clone();
        let hub_people = self.conn_hub_people.clone();

        // --- Hub person selector ---
        let hub_filter = self.conn_hub_person_input.read(cx).content().to_lowercase();
        let filtered_hub_candidates: Vec<_> = if hub_filter.is_empty() {
            self.person_lookup.clone()
        } else {
            self.person_lookup
                .iter()
                .filter(|p| {
                    p.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&hub_filter)
                        || p.person_id.to_lowercase().contains(&hub_filter)
                })
                .cloned()
                .collect()
        };
        let hub_total = filtered_hub_candidates.len();
        let hub_page = self.conn_hub_person_page;
        let hub_start = hub_page * ITEMS_PER_PAGE;
        let hub_end = (hub_start + ITEMS_PER_PAGE).min(hub_total);
        let hub_items: Vec<_> = filtered_hub_candidates[hub_start..hub_end].to_vec();
        let hub_total_pages = hub_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // --- Add-people selector ---
        let add_filter = self.conn_hub_add_input.read(cx).content().to_lowercase();
        let filtered_add: Vec<_> = if add_filter.is_empty() {
            self.person_lookup.clone()
        } else {
            self.person_lookup
                .iter()
                .filter(|p| {
                    p.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&add_filter)
                        || p.person_id.to_lowercase().contains(&add_filter)
                })
                .cloned()
                .collect()
        };
        let add_total = filtered_add.len();
        let add_page = self.conn_hub_add_page;
        let add_start = add_page * ITEMS_PER_PAGE;
        let add_end = (add_start + ITEMS_PER_PAGE).min(add_total);
        let add_items: Vec<_> = filtered_add[add_start..add_end].to_vec();
        let add_total_pages = add_total.div_ceil(ITEMS_PER_PAGE).max(1);

        // --- Hub person column ---
        let mut hub_col = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .overflow_hidden();

        hub_col = hub_col.child(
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
                        .child("Persona hub"),
                )
                .when(hub_total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .id("hub_prev")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child("<")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.conn_hub_person_page > 0 {
                                            this.conn_hub_person_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}/{}", hub_page + 1, hub_total_pages)),
                            )
                            .child(
                                div()
                                    .id("hub_next")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child(">")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.conn_hub_person_page + 1 < hub_total_pages {
                                            this.conn_hub_person_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                }),
        );

        hub_col = hub_col.child(
            div()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .child(self.conn_hub_person_input.clone()),
        );

        let mut hub_rows = div()
            .id("hub-person-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(12.0))
            .flex_grow();
        for (idx, person) in hub_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = hub_id.as_deref() == Some(pid.as_str());
            let row = div()
                .id(("hub_person_row", hub_start + idx))
                .px_2()
                .py_1()
                .cursor_pointer()
                .text_xs()
                .when(is_selected, |d| {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.accent.default)
                })
                .when(!is_selected, |d| {
                    d.text_color(theme.tokens.colors.text.secondary)
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                })
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.conn_hub_id = Some(pid.clone());
                    this.conn_hub_result = None;
                    cx.notify();
                }));
            hub_rows = hub_rows.child(row);
        }
        hub_col = hub_col.child(hub_rows);

        // --- Add-people column ---
        let mut add_col = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .overflow_hidden();

        add_col = add_col.child(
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
                        .child("Agregar personas"),
                )
                .when(add_total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .id("add_prev")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child("<")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.conn_hub_add_page > 0 {
                                            this.conn_hub_add_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}/{}", add_page + 1, add_total_pages)),
                            )
                            .child(
                                div()
                                    .id("add_next")
                                    .px_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child(">")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.conn_hub_add_page + 1 < add_total_pages {
                                            this.conn_hub_add_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                }),
        );

        add_col = add_col.child(
            div()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .child(self.conn_hub_add_input.clone()),
        );

        let mut add_rows = div()
            .id("hub-add-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(12.0))
            .flex_grow();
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
                                if this.conn_hub_people.contains(&pid2) {
                                    this.conn_hub_people.retain(|p| p != &pid2);
                                } else {
                                    this.conn_hub_people.push(pid2.clone());
                                }
                                this.conn_hub_result = None;
                                cx.notify();
                            })),
                    )
                });
            add_rows = add_rows.child(row);
        }
        add_col = add_col.child(add_rows);

        // --- Selected people list column ---
        let mut selected_col = div()
            .w(px(180.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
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
                        .child(format!("Seleccionadas ({})", hub_people.len())),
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
                            .child("Limpiar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.conn_hub_people.clear();
                                this.conn_hub_result = None;
                                cx.notify();
                            })),
                    )
                }),
        );

        let mut selected_rows = div()
            .id("hub-selected-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(12.0))
            .flex_grow();

        if hub_people.is_empty() {
            selected_rows = selected_rows.child(
                div()
                    .px_2()
                    .py_2()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("Ninguna persona agregada"),
            );
        } else {
            for (idx, pid) in hub_people.iter().enumerate() {
                let name = self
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
                                this.conn_hub_people.retain(|p| p != &pid2);
                                this.conn_hub_result = None;
                                cx.notify();
                            })),
                    );
                selected_rows = selected_rows.child(row);
            }
        }
        selected_col = selected_col.child(selected_rows);

        // --- Find button ---
        let can_search =
            hub_id.is_some() && !hub_people.is_empty() && !hub_loading && !people_loading;
        let find_btn = div()
            .id("find_hub_btn")
            .px_3()
            .py_1()
            .cursor_pointer()
            .text_sm()
            .when(can_search, |d| {
                d.bg(theme.tokens.colors.accent.default)
                    .text_color(theme.tokens.colors.text.inverse)
                    .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.find_hub_connections(cx);
                    }))
            })
            .when(!can_search, |d| {
                d.bg(theme.tokens.colors.border.default)
                    .text_color(theme.tokens.colors.text.disabled)
            })
            .child(if hub_loading {
                "Buscando..."
            } else if people_loading {
                "Cargando personas..."
            } else {
                "Buscar parentescos hub"
            });

        // --- Results ---
        let hub_result = self.conn_hub_result.clone();
        let result_panel: gpui::AnyElement = if hub_loading {
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Buscando parentescos...")
                .into_any_element()
        } else if let Some(entries) = hub_result {
            let hub_name = hub_id
                .as_ref()
                .and_then(|hid| {
                    self.person_lookup
                        .iter()
                        .find(|p| &p.person_id == hid)
                        .and_then(|p| p.name.clone())
                })
                .unwrap_or_else(|| hub_id.clone().unwrap_or_default());

            let mut results_div = div().flex().flex_col().gap_1().child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(format!("Parentescos con {}:", hub_name)),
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
                        .unwrap_or_else(|| "parentesco".to_string());
                    (theme.tokens.colors.status.success, rel)
                } else {
                    (
                        theme.tokens.colors.status.warning,
                        "sin parentesco".to_string(),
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
                        let mut path_div =
                            div().flex().flex_row().flex_wrap().gap_1().items_center();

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
        } else {
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child("Selecciona persona hub, agrega personas y pulsa Buscar.")
                .into_any_element()
        };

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
                    .scrollbar_width(gpui::px(12.0))
                    .p_2()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .child("Parentesco de múltiples personas respecto a un hub"),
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
