use std::time::Duration;

use gpui::{
    ClipboardItem, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    SharedString, Window, div, prelude::*, px,
};

use crate::gui::messages::ExplorerMsg;
use crate::gui::ui::primitives::{
    ButtonVariant, ControlSize, PanelVariant, app_panel, button, list_row,
};
use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE, i18n};

impl GpuiRoot {
    const EXPLORER_LIST_MIN_WIDTH: f32 = 220.0;
    const EXPLORER_DETAIL_MIN_WIDTH: f32 = 320.0;

    fn clamp_explorer_list_width(&self, width: f32, window: &Window) -> f32 {
        let viewport = window.viewport_size();
        let max_width = (f32::from(viewport.width) - Self::EXPLORER_DETAIL_MIN_WIDTH)
            .max(Self::EXPLORER_LIST_MIN_WIDTH);
        width.clamp(Self::EXPLORER_LIST_MIN_WIDTH, max_width)
    }

    pub(crate) fn clear_person_id_overlay(&mut self) {
        self.layout.person_id_overlay_pid = None;
        self.layout.person_id_overlay_anchor = None;
        self.layout.person_id_overlay_copied_pid = None;
        self.layout.person_id_overlay_hovered = false;
        self.layout.person_id_overlay_trigger_hovered = false;
    }

    pub(crate) fn schedule_person_id_overlay_hide(
        &mut self,
        expected_pid: String,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    cx.background_executor()
                        .timer(Duration::from_millis(450))
                        .await;
                    this.update(&mut cx, |this, cx| {
                        let same_pid =
                            this.layout.person_id_overlay_pid.as_deref() == Some(expected_pid.as_str());
                        if same_pid
                            && !this.layout.person_id_overlay_trigger_hovered
                            && !this.layout.person_id_overlay_hovered
                        {
                            this.clear_person_id_overlay();
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    fn on_explorer_splitter_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left {
            return;
        }
        self.explorer.people_list_resizing = true;
        self.explorer.people_list_resize_start_x = f32::from(event.position.x);
        self.explorer.people_list_resize_start_width = self.explorer.people_list_width;
        window.prevent_default();
        cx.notify();
    }

    fn on_explorer_splitter_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.explorer.people_list_resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.explorer.people_list_resizing = false;
            cx.notify();
            return;
        }

        let dx = f32::from(event.position.x) - self.explorer.people_list_resize_start_x;
        let desired = self.explorer.people_list_resize_start_width + dx;
        let clamped = self.clamp_explorer_list_width(desired, window);
        if (clamped - self.explorer.people_list_width).abs() > 0.5 {
            self.explorer.people_list_width = clamped;
            cx.notify();
        }
    }

    fn on_explorer_splitter_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.explorer.people_list_resizing {
            return;
        }
        self.explorer.people_list_resizing = false;
        cx.notify();
    }

    pub(crate) fn person_id_hover_chip(
        &self,
        person_id: impl Into<String>,
        tooltip_key: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let pid = person_id.into();
        let key = tooltip_key.into();
        if self.layout.person_id_tooltip.as_deref() != Some(key.as_str()) {
            return div();
        }

        // Look up the FamilySearch external ID for this person, if any.
        let fs_id: Option<String> = self
            .explorer
            .person_lookup
            .iter()
            .find(|p| p.person_id == pid)
            .and_then(|p| p.fs_id.clone());

        // If the FS ID equals the internal person_id, the person was imported directly
        // from FamilySearch — no need to show it twice.
        let fs_id_differs = fs_id.as_deref().is_some_and(|f| f != pid.as_str());

        let copied = self.layout.person_id_tooltip_copied.as_deref() == Some(key.as_str());
        let copy_symbol = if copied { "✓" } else { "⧉" };
        let copy_color = if copied {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.accent.default
        };

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let chip_bg = if is_win95 {
            theme.tokens.colors.bg.elevated
        } else {
            theme.tokens.colors.bg.selected
        };
        let mut chip = div()
            .px_2()
            .py_1()
            .rounded(px(theme.tokens.density.radius.md))
            .border_2()
            .border_color(theme.tokens.colors.accent.default)
            .bg(chip_bg)
            .shadow_md()
            .flex()
            .flex_col()
            .gap_0p5()
            .text_xs()
            .line_height(theme.line_height_tight());
        if is_win95 {
            chip = chip.rounded(px(0.0));
        }

        // ── FamilySearch row (shown when FS ID exists) ──────────────────────
        let show_fs_row = fs_id.is_some();
        let fs_display = fs_id.clone().unwrap_or_else(|| pid.clone());
        let fs_label = "FS";
        if show_fs_row {
            let fs_val = fs_display.clone();
            let key_fs = key.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(fs_label),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(fs_val.clone()),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .text_color(copy_color)
                            .child(copy_symbol)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        fs_val.clone(),
                                    ));
                                    this.layout.person_id_tooltip_copied = Some(key_fs.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        // ── Internal ID row ─────────────────────────────────────────────────
        // Always shown when FS ID differs or there's no FS ID.
        // Label: "ID" in muted color so users can tell it's the internal/GEDCOM id.
        if !show_fs_row || fs_id_differs {
            let pid_row = pid.clone();
            let key_id = key.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.col_id),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pid_row.clone()),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(copy_symbol)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        pid_row.clone(),
                                    ));
                                    this.layout.person_id_tooltip_copied = Some(key_id.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        chip
    }

    pub(crate) fn person_id_overlay_chip(
        &self,
        person_id: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let pid = person_id.into();

        // Look up the FamilySearch external ID for this person, if any.
        let fs_id: Option<String> = self
            .explorer
            .person_lookup
            .iter()
            .find(|p| p.person_id == pid)
            .and_then(|p| p.fs_id.clone());

        let fs_id_differs = fs_id.as_deref().is_some_and(|f| f != pid.as_str());
        let copied = self.layout.person_id_overlay_copied_pid.as_deref() == Some(pid.as_str());
        let copy_symbol = if copied { "✓" } else { "⧉" };
        let copy_color = if copied {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.accent.default
        };

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let chip_bg = if is_win95 {
            theme.tokens.colors.bg.elevated
        } else {
            theme.tokens.colors.bg.selected
        };
        let mut chip = div()
            .px_2()
            .py_1()
            .rounded(px(theme.tokens.density.radius.md))
            .border_2()
            .border_color(theme.tokens.colors.accent.default)
            .bg(chip_bg)
            .shadow_md()
            .flex()
            .flex_col()
            .gap_0p5()
            .text_xs()
            .line_height(theme.line_height_tight());
        if is_win95 {
            chip = chip.rounded(px(0.0));
        }

        let show_fs_row = fs_id.is_some();
        let fs_display = fs_id.clone().unwrap_or_else(|| pid.clone());
        if show_fs_row {
            let fs_val = fs_display.clone();
            let pid_for_copy = pid.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(theme.tokens.colors.text.muted).child("FS"))
                    .child(
                        div()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(fs_val.clone()),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .text_color(copy_color)
                            .child(copy_symbol)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        fs_val.clone(),
                                    ));
                                    this.layout.person_id_overlay_copied_pid = Some(pid_for_copy.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        if !show_fs_row || fs_id_differs {
            let pid_row = pid.clone();
            let pid_for_copy = pid.clone();
            chip = chip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.col_id),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(pid_row.clone()),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(copy_symbol)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        pid_row.clone(),
                                    ));
                                    this.layout.person_id_overlay_copied_pid = Some(pid_for_copy.clone());
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }

        chip
    }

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
            .scrollbar_width(gpui::px(8.0))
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
                    r.child(
                        div()
                            .w(px(14.0))
                            .h(px(14.0))
                            .rounded(px(2.0))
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
                            }),
                    )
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
                    // Row 2: death place input + apply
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
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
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
                                    },
                                )),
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
                    .id("explorer-detail-scroll")
                    .flex_grow()
                    .h_full()
                    .overflow_y_scroll()
                    .scrollbar_width(gpui::px(8.0))
                    .child(detail_panel),
            )
    }

    pub(crate) fn render_explorer_filter_row(
        &self,
        filter_panel_open: bool,
        has_active_filters: bool,
        filter_gender: Option<&str>,
        filter_deceased: u8,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let _t = i18n::t(self.lang);

        // Toggle button label
        let toggle_label = if filter_panel_open {
            "▲ Filtros"
        } else {
            "▼ Filtros"
        };
        let toggle_variant = if has_active_filters {
            ButtonVariant::Subtle
        } else {
            ButtonVariant::Ghost
        };

        let toggle_btn = button(theme, toggle_label, toggle_variant, ControlSize::Xs, false)
            .id("filter_toggle_btn")
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(ExplorerMsg::ToggleExplorerFilterPanel, cx);
            }));

        let clear_btn = button(
            theme,
            "✕ Limpiar",
            ButtonVariant::Ghost,
            ControlSize::Xs,
            false,
        )
        .id("filter_clear_btn")
        .on_click(cx.listener(|this, _, _, cx| {
            this.handle_message(ExplorerMsg::ClearExplorerFilters, cx);
        }));

        // Header row: toggle + optional clear
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .child(toggle_btn)
            .when(has_active_filters, |d| d.child(clear_btn));

        if !filter_panel_open {
            return header.into_any_element();
        }

        // --- Expanded filter panel ---
        let text_muted = theme.tokens.colors.text.secondary;
        let border_color = theme.tokens.colors.border.default;

        // Gender pills
        let gender_pills = {
            let cur = filter_gender;

            let make_pill = |label: &'static str,
                             value: Option<&'static str>,
                             id: &'static str,
                             cx: &mut gpui::Context<GpuiRoot>| {
                let active = cur == value;
                button(
                    theme,
                    label,
                    if active {
                        ButtonVariant::Subtle
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    active,
                )
                .id(id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(
                        ExplorerMsg::SetFilterGender(value.map(|s| s.to_string())),
                        cx,
                    );
                }))
            };

            div()
                .flex()
                .flex_row()
                .gap_1()
                .items_center()
                .child(div().text_xs().text_color(text_muted).child("Sexo:"))
                .child(make_pill("Todos", None, "fg_all", cx))
                .child(make_pill("M", Some("M"), "fg_male", cx))
                .child(make_pill("F", Some("F"), "fg_female", cx))
        };

        // Deceased status pills
        let status_pills = {
            let make_pill = |label: &'static str,
                             value: u8,
                             id: &'static str,
                             cx: &mut gpui::Context<GpuiRoot>| {
                let active = filter_deceased == value;
                button(
                    theme,
                    label,
                    if active {
                        ButtonVariant::Subtle
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    active,
                )
                .id(id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(ExplorerMsg::SetFilterDeceased(value), cx);
                }))
            };

            div()
                .flex()
                .flex_row()
                .gap_1()
                .items_center()
                .child(div().text_xs().text_color(text_muted).child("Estado:"))
                .child(make_pill("Todos", 0, "fd_all", cx))
                .child(make_pill("Vivos", 1, "fd_living", cx))
                .child(make_pill("Fallecidos", 2, "fd_deceased", cx))
        };

        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .py_2()
                    .mx_2()
                    .mb_1()
                    .rounded_md()
                    .border_1()
                    .border_color(border_color)
                    .child(gender_pills)
                    .child(status_pills),
            )
            .into_any_element()
    }
}
