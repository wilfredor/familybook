use super::*;
use crate::gui::theme::ThemeMode;

impl GpuiRoot {
    pub(crate) fn render_explorer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let filter = self.search_input.read(cx).content().to_lowercase();
        // Reset page to 0 whenever the search filter changes
        if filter != self.explorer.people_last_filter {
            self.explorer.people_last_filter = filter.clone();
            self.explorer.people_page = 0;
        }
        let filter_deceased = self.explorer.filter_deceased;
        let filter_gender = self.explorer.filter_gender.clone();
        let filter_panel_open = self.explorer.filter_panel_open;
        let has_active_filters = filter_deceased != 0 || filter_gender.is_some();
        self.explorer.people_list_width =
            self.clamp_explorer_list_width(self.explorer.people_list_width, window);

        let filtered: Vec<_> = self
            .explorer
            .person_lookup
            .iter()
            .filter(|p| {
                // Text search: name or ID
                if !filter.is_empty()
                    && !p
                        .name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&filter)
                    && !p.person_id.to_lowercase().contains(&filter)
                    && !p
                        .birth_place
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&filter)
                {
                    return false;
                }
                // Deceased filter
                match filter_deceased {
                    1 => {
                        if p.death_date.as_deref().map_or(false, |d| !d.is_empty()) {
                            return false;
                        }
                    }
                    2 => {
                        if p.death_date.as_deref().map_or(true, |d| d.is_empty()) {
                            return false;
                        }
                    }
                    _ => {}
                }
                // Gender filter
                if let Some(ref g) = filter_gender {
                    let pg = p.gender.as_deref().unwrap_or("");
                    let first = pg.chars().next().map(|c| c.to_ascii_uppercase());
                    let want = g.chars().next().map(|c| c.to_ascii_uppercase());
                    if first != want {
                        return false;
                    }
                }
                true
            })
            .collect();
        let total = filtered.len();
        let start = self.explorer.people_page * ITEMS_PER_PAGE;
        // Clamp to valid range in case the current page is beyond the filtered total
        let page_items: Vec<_> = if start < total {
            let end = (start + ITEMS_PER_PAGE).min(total);
            filtered[start..end].iter().map(|p| (*p).clone()).collect()
        } else {
            filtered[0..ITEMS_PER_PAGE.min(total)]
                .iter()
                .map(|p| (*p).clone())
                .collect()
        };
        let total_pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        let current_page = self.explorer.people_page.min(total_pages.saturating_sub(1));
        let has_detail = self.explorer.person_detail.is_some();
        let search_entity = self.search_input.clone();
        let people_loading = self.explorer.people_lookup_loading;
        let batch_mode = self.explorer.batch_mode;
        let batch_selected_count = self.explorer.batch_selected.len();
        let batch_death_place_input = self.explorer.batch_death_place_input.clone();

        let mut list_col = app_panel(theme, PanelVariant::Muted)
            .w(px(self.explorer.people_list_width))
            .h_full()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded(px(0.0))
            .border_l_0()
            .border_t_0()
            .border_b_0()
            .overflow_hidden();

        list_col = list_col.child(
            div()
                .px_3()
                .py_2()
                .bg(theme.tokens.colors.bg.app)
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.primary)
                                .child(if people_loading {
                                    format!("{} ({})", t.menu_people, t.loading)
                                } else {
                                    format!("{} ({total})", t.menu_people)
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    button(
                                        theme,
                                        if batch_mode {
                                            t.batch_cancel
                                        } else {
                                            t.batch_select
                                        },
                                        if batch_mode {
                                            ButtonVariant::Subtle
                                        } else {
                                            ButtonVariant::Ghost
                                        },
                                        ControlSize::Xs,
                                        false,
                                    )
                                    .id("batch_toggle_btn")
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.handle_message(ExplorerMsg::ToggleBatchMode, cx);
                                        },
                                    )),
                                )
                                .when(!batch_mode, |d| {
                                    d.child(
                                        button(
                                            theme,
                                            t.people_new,
                                            ButtonVariant::Primary,
                                            ControlSize::Xs,
                                            false,
                                        )
                                        .id("new_person_btn")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.open_person_form(FormContext::Standalone, cx);
                                            }),
                                        ),
                                    )
                                }),
                        ),
                )
                .child(search_entity.clone())
                .child(self.render_explorer_filter_row(
                    filter_panel_open,
                    has_active_filters,
                    filter_gender.as_deref(),
                    filter_deceased,
                    cx,
                )),
        );

        let mut rows = div()
            .id("explorer-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .h_full();

        for (idx, person) in page_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = self
                .explorer
                .person_detail
                .as_ref()
                .is_some_and(|d| d.person.person_id == pid);
            let is_batch_checked = self.explorer.batch_selected.contains(&pid);
            // Extract birth year for disambiguation
            let birth_year: Option<String> = person.birth_date.as_deref().and_then(|d| {
                let mut buf = String::new();
                for c in d.chars() {
                    if c.is_ascii_digit() {
                        buf.push(c);
                        if buf.len() == 4 {
                            return Some(buf);
                        }
                    } else {
                        buf.clear();
                    }
                }
                None
            });
            let row = list_row(theme, is_selected, false, false)
                .id(("prow", start + idx))
                .px_3()
                .py_1()
                .items_start()
                .rounded(px(0.0))
                .border_l_0()
                .border_r_0()
                .border_t_0()
                .child(div().flex().flex_col().gap_0p5().min_w(px(0.0)).child({
                    let hover_key = format!("person-row-id-{}", start + idx);
                    div()
                        .relative()
                        .min_w(px(0.0))
                        .id(SharedString::from(format!(
                            "person-row-hover-trigger-{}",
                            start + idx
                        )))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .min_w(px(0.0))
                                .id(SharedString::from(format!(
                                    "person-row-name-hitbox-{}",
                                    start + idx
                                )))
                                .on_hover(cx.listener({
                                    let hover_key = hover_key.clone();
                                    move |this, hovered, _, cx| {
                                        if *hovered {
                                            if this.layout.person_id_tooltip.as_deref()
                                                != Some(hover_key.as_str())
                                            {
                                                this.layout.person_id_tooltip = Some(hover_key.clone());
                                                this.layout.person_id_tooltip_copied = None;
                                                cx.notify();
                                            }
                                        } else if this.layout.person_id_tooltip.as_deref()
                                            == Some(hover_key.as_str())
                                        {
                                            this.layout.person_id_tooltip = None;
                                            this.layout.person_id_tooltip_copied = None;
                                            cx.notify();
                                        }
                                    }
                                }))
                                .child(
                                    div()
                                        .text_sm()
                                        .line_height(theme.line_height_tight())
                                        .truncate()
                                        .child(name),
                                )
                                .when_some(birth_year, |d, yr| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .line_height(theme.line_height_tight())
                                            .text_color(theme.tokens.colors.text.muted)
                                            .child(yr),
                                    )
                                }),
                        )
                        .child(
                            self.person_id_hover_chip(pid.clone(), hover_key.clone(), cx)
                                .absolute()
                                .right(px(0.0))
                                .top(px(-1.0)),
                        )
                }))
                .when(batch_mode, |r| {
                    // In batch mode prepend a checkbox and override click behavior.
                    let is_win95 = theme.mode == ThemeMode::Win95;
                    let checkbox = if is_win95 {
                        use crate::gui::theme::appearance::{apply_sunken_bevel_w95, apply_raised_bevel_w95};
                        let bevel = &theme.tokens.colors.bevel;
                        let check_content: gpui::AnyElement = if is_batch_checked {
                            div()
                                .flex_grow()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.0))
                                .line_height(px(10.0))
                                .text_color(theme.tokens.colors.text.primary)
                                .child("✓")
                                .into_any_element()
                        } else {
                            div().flex_grow().into_any_element()
                        };
                        if is_batch_checked {
                            apply_raised_bevel_w95(
                                div()
                                    .w(px(13.0))
                                    .h(px(13.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(bevel.white)
                                    .child(check_content),
                                bevel,
                            )
                            .into_any_element()
                        } else {
                            apply_sunken_bevel_w95(
                                div()
                                    .w(px(13.0))
                                    .h(px(13.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(bevel.white)
                                    .child(check_content),
                                bevel,
                            )
                            .into_any_element()
                        }
                    } else {
                        div()
                            .w(px(14.0))
                            .h(px(14.0))
                            .rounded(theme.corner(2.0))
                            .border_1()
                            .border_color(if is_batch_checked {
                                theme.tokens.colors.accent.default
                            } else {
                                theme.tokens.colors.border.default
                            })
                            .bg(if is_batch_checked {
                                theme.tokens.colors.accent.default
                            } else {
                                theme.tokens.colors.bg.panel
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(is_batch_checked, |d| {
                                d.child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(theme.tokens.colors.text.inverse)
                                        .child("✓"),
                                )
                            })
                            .into_any_element()
                    };
                    r.child(checkbox)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.explorer.batch_mode {
                        this.handle_message(ExplorerMsg::BatchTogglePerson(pid.clone()), cx);
                    } else {
                        this.handle_message(ExplorerMsg::SelectPerson(pid.clone()), cx);
                    }
                }));
            rows = rows.child(row);
        }
        if people_loading && page_items.is_empty() {
            rows = rows.child(
                list_row(theme, false, false, true).child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.people_loading),
                ),
            );
        }
        list_col = list_col.child(rows);

        // Batch action bar — shown at bottom of list when batch_mode is active
        if batch_mode {
            let accent = theme.tokens.colors.accent.default;
            let count_label = format!("{} {}", batch_selected_count, t.batch_selected_count);
            list_col = list_col.child(
                div()
                    .px_2()
                    .py_2()
                    .border_t_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .flex()
                    .flex_col()
                    .gap_1()
                    // Row 1: count + All / Clear
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(count_label),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        button(
                                            theme,
                                            t.batch_select_all,
                                            ButtonVariant::Ghost,
                                            ControlSize::Xs,
                                            false,
                                        )
                                        .id("batch_all_btn")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(
                                                    ExplorerMsg::BatchSelectAll,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                    .child(
                                        button(
                                            theme,
                                            t.batch_clear,
                                            ButtonVariant::Ghost,
                                            ControlSize::Xs,
                                            false,
                                        )
                                        .id("batch_clear_btn")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.handle_message(
                                                    ExplorerMsg::BatchClearSelection,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // Row 2: death place label + input + apply
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(t.death_place),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(batch_death_place_input.into_any_element()),
                                    )
                                    .child(
                                        button(
                                            theme,
                                            t.batch_apply_death_place,
                                            ButtonVariant::Subtle,
                                            ControlSize::Xs,
                                            batch_selected_count == 0,
                                        )
                                        .id("batch_set_death_btn")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let val = this
                                                .explorer
                                                .batch_death_place_input
                                                .read(cx)
                                                .content()
                                                .to_string();
                                            if !val.trim().is_empty() {
                                                this.handle_message(
                                                    ExplorerMsg::BatchApplyDeathPlace(val),
                                                    cx,
                                                );
                                            }
                                        })),
                                    ),
                            ),
                    )
                    // Row 3: mark deceased
                    .child(
                        button(
                            theme,
                            t.batch_mark_deceased,
                            ButtonVariant::Subtle,
                            ControlSize::Xs,
                            batch_selected_count == 0,
                        )
                        .id("batch_mark_deceased_btn")
                        .w_full()
                        .justify_center()
                        .border_color(accent)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ExplorerMsg::BatchMarkDeceased, cx);
                        })),
                    ),
            );
        }

        if total_pages > 1 {
            list_col = list_col.child(
                div()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(theme.tokens.colors.border.muted)
                    .bg(theme.tokens.colors.bg.panel_muted)
                    .flex()
                    .gap_1()
                    .items_center()
                    .justify_between()
                    .child(
                        button(theme, "<", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("people_prev")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.explorer.people_page > 0 {
                                    let prev = this.explorer.people_page - 1;
                                    this.handle_message(ExplorerMsg::SetPeoplePage(prev), cx);
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{}/{}", current_page + 1, total_pages)),
                    )
                    .child(
                        button(theme, ">", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("people_next")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.explorer.people_page + 1 < total_pages {
                                    let next = this.explorer.people_page + 1;
                                    this.handle_message(ExplorerMsg::SetPeoplePage(next), cx);
                                }
                            })),
                    ),
            );
        }

        let tab_bar = self.render_person_tab_bar(cx);

        let detail_panel = if self.explorer.person_detail_loading {
            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .bg(theme.tokens.colors.bg.app)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.loading),
                )
                .into_any_element()
        } else if !has_detail {
            let is_empty_list =
                self.explorer.person_lookup.is_empty() && !self.explorer.people_lookup_loading;
            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .bg(theme.tokens.colors.bg.app)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(if is_empty_list {
                            t.tree_empty
                        } else {
                            t.select_person
                        }),
                )
                .when(is_empty_list, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.explorer_click_new),
                    )
                    .child(
                        div().flex().mt_2().child(
                            button(
                                theme,
                                t.add_first_person,
                                ButtonVariant::Primary,
                                ControlSize::Sm,
                                false,
                            )
                            .id("empty_new_person_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_person_form(FormContext::Standalone, cx);
                            })),
                        ),
                    )
                })
                .into_any_element()
        } else {
            self.render_person_detail(cx).into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme.tokens.colors.bg.app)
            .on_mouse_move(cx.listener(Self::on_explorer_splitter_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(Self::on_explorer_splitter_mouse_up),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(Self::on_explorer_splitter_mouse_up),
            )
            .child(list_col)
            .child(
                div()
                    .id("explorer-splitter")
                    .w(px(8.0))
                    .h_full()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .cursor_ew_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(Self::on_explorer_splitter_mouse_down),
                    )
                    .hover(|this| this.bg(gpui::rgba(0x00000012)))
                    .child(
                        div()
                            .w(px(1.0))
                            .h_full()
                            .bg(if self.explorer.people_list_resizing {
                                theme.tokens.colors.accent.default
                            } else {
                                theme.tokens.colors.border.default
                            }),
                    ),
            )
            .child(
                div()
                    .flex_grow()
                    .h_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(tab_bar)
                    .child(
                        div()
                            .id("explorer-detail-scroll")
                            .flex_grow()
                            .overflow_y_scroll()
                            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                            .child(detail_panel),
                    ),
            )
    }
}
