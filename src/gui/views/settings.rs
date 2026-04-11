use gpui::{App, Entity, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

use crate::gui::theme::{ThemeMode, w95_raised_bevel_wrap};
use crate::gui::ui::indicators::section_header;
use crate::gui::ui::primitives::divider;
use crate::gui::{GpuiRoot, SettingsSection, i18n};

impl GpuiRoot {
    pub(crate) fn settings_search_query(&self, cx: &App) -> String {
        self.settings_search_input
            .read(cx)
            .content()
            .trim()
            .to_string()
    }

    pub(crate) fn settings_matches_query(&self, query: &str, fields: &[&str]) -> bool {
        if query.trim().is_empty() {
            return true;
        }

        let query = query.to_lowercase();
        fields
            .iter()
            .any(|field| field.to_lowercase().contains(&query))
    }

    pub(crate) fn settings_section_has_results(
        &self,
        section: SettingsSection,
        query: &str,
    ) -> bool {
        let t = i18n::t(self.lang);
        match section {
            SettingsSection::General => self.settings_matches_query(
                query,
                &[
                    t.settings_general,
                    t.db_config,
                    t.db_path_label,
                    t.settings_db_path_desc,
                    t.tree_root_label,
                    t.settings_tree_root_desc,
                    t.settings_startup,
                    t.setting_reopen_last_project,
                    t.setting_reopen_last_project_desc,
                ],
            ),
            SettingsSection::Tree => self.settings_matches_query(
                query,
                &[
                    t.family_tree,
                    t.pedigree_depth,
                    t.settings_pedigree_depth_desc,
                    t.root_person_id_label,
                    t.settings_root_person_desc,
                ],
            ),
            SettingsSection::Appearance => self.settings_matches_query(
                query,
                &[
                    t.appearance,
                    t.app_theme,
                    t.settings_app_theme_desc,
                    t.language_label,
                    t.settings_language_desc,
                ],
            ),
            SettingsSection::FamilySearch => self.settings_matches_query(
                query,
                &[
                    t.fs_integration,
                    t.settings_fs_status,
                    t.settings_fs_status_desc,
                    t.fs_client_id,
                    t.settings_fs_client_id_desc,
                    t.fs_auth_url,
                    t.settings_fs_auth_url_desc,
                    t.fs_token_url,
                    t.settings_fs_token_url_desc,
                    t.fs_redirect_uri,
                    t.settings_fs_redirect_uri_desc,
                    t.fs_callback_manual,
                    t.settings_fs_callback_manual_desc,
                    t.settings_fs_actions,
                    t.settings_fs_actions_desc,
                ],
            ),
            SettingsSection::Actions => self.settings_matches_query(
                query,
                &[
                    t.section_actions,
                    t.reload_people_list,
                    t.settings_reload_people_desc,
                    t.settings_open_db_in_finder,
                    t.settings_open_db_in_finder_desc,
                    t.settings_go_to_tree,
                    t.settings_go_to_tree_desc,
                ],
            ),
            SettingsSection::Events => self.settings_matches_query(
                query,
                &[
                    t.section_events,
                    t.wiki_lang_label,
                    t.events_wiki_lang_desc,
                    t.events_wiki_domain_label,
                    t.events_wiki_domain_desc,
                ],
            ),
        }
    }

    pub(crate) fn render_settings_section_header(
        &self,
        label: impl Into<SharedString>,
    ) -> impl gpui::IntoElement {
        section_header(&self.theme, label)
    }

    pub(crate) fn render_settings_value(&self, value: impl Into<SharedString>) -> gpui::AnyElement {
        let theme = &self.theme;

        // Read-only informational value — styled as plain code text, NOT as
        // an input field, so users don't expect to edit it.
        div()
            .w_full()
            .py_0p5()
            .font_family(theme.tokens.typography.family.mono)
            .text_xs()
            .text_color(theme.tokens.colors.text.secondary)
            .flex()
            .items_center()
            .overflow_hidden()
            .child(div().truncate().child(value.into()))
            .into_any_element()
    }

    #[allow(dead_code)]
    pub(crate) fn render_settings_input_control(
        &self,
        input: Entity<crate::gui::GpuiTextInput>,
    ) -> gpui::AnyElement {
        div()
            .w(px(320.0))
            .max_w_full()
            .child(input)
            .into_any_element()
    }

    /// Full-width variant — use in stacked rows where the input should span the
    /// entire content area (e.g. long URLs, paths).
    pub(crate) fn render_settings_input_control_full(
        &self,
        input: Entity<crate::gui::GpuiTextInput>,
    ) -> gpui::AnyElement {
        div().w_full().child(input).into_any_element()
    }

    pub(crate) fn render_settings_status_badge(
        &self,
        label: impl Into<SharedString>,
        bg: gpui::Hsla,
        fg: gpui::Hsla,
    ) -> gpui::AnyElement {
        div()
            .px_2()
            .py_0p5()
            .rounded(self.theme.corner(999.0))
            .bg(bg)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(label.into())
            .into_any_element()
    }

    pub(crate) fn render_settings_row(
        &self,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        control: gpui::AnyElement,
        show_divider: bool,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        // Left column: fixed width so the right column always gets the
        // remaining space without overflow. Right column: flex_1 + min_w_0
        // ensures it shrinks instead of spilling outside the panel.
        let mut row = div().flex().flex_col().gap_1().py(px(10.0)).child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .w(px(240.0))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.tokens.colors.text.primary)
                                .child(title.into()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(description.into()),
                        ),
                )
                .child(div().flex_1().min_w_0().flex().justify_end().child(control)),
        );

        if show_divider {
            row = row.child(divider(theme));
        }

        row.into_any_element()
    }

    /// Like `render_settings_row` but places the control on the line below the
    /// label/description instead of to the right. Use this for rows with long
    /// text inputs (URLs, paths) where horizontal space is tight.
    pub(crate) fn render_settings_row_stacked(
        &self,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        control: gpui::AnyElement,
        show_divider: bool,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let mut row = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .py(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.tokens.colors.text.primary)
                            .child(title.into()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(description.into()),
                    ),
            )
            .child(div().w_full().child(control));

        if show_divider {
            row = row.child(divider(theme));
        }

        row.into_any_element()
    }

    fn render_settings_nav_item(
        &self,
        root: &Entity<Self>,
        section: SettingsSection,
        window: &mut Window,
        search_active: bool,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let label = section.label(i18n::t(self.lang));
        let is_selected = !search_active && self.layout.settings_section == section;
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        let (selected_bg, selected_text, accent_indicator) = if is_win95 && is_selected {
            (
                theme.tokens.colors.tech.list_row_selected,
                theme.tokens.colors.text.inverse,
                theme.tokens.colors.text.inverse,
            )
        } else if is_selected {
            (
                theme.tokens.colors.bg.selected.opacity(0.44),
                theme.tokens.colors.text.primary,
                theme.tokens.colors.accent.default,
            )
        } else {
            (
                theme.tokens.colors.bg.panel.opacity(0.0),
                theme.tokens.colors.text.secondary,
                theme.tokens.colors.border.muted.opacity(0.0),
            )
        };

        let row = div()
            .id(("settings_nav", section.index()))
            .h(px(30.0))
            .w_full()
            .px_2()
            .rounded(theme.corner(6.0))
            .border_1()
            .border_color(if is_selected && !is_win95 {
                theme.tokens.colors.border.selected.opacity(0.55)
            } else {
                theme.tokens.colors.border.muted.opacity(0.0)
            })
            .bg(selected_bg)
            .text_xs()
            .text_color(selected_text)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(|this| {
                this.bg(theme.tokens.colors.bg.hover)
                    .text_color(theme.tokens.colors.text.primary)
            });

        let indicator = if is_win95 {
            div().w(px(2.0)).h(px(14.0)).bg(accent_indicator)
        } else {
            div().w(px(2.0)).h(px(14.0)).rounded_full().bg(accent_indicator)
        };

        row.child(indicator)
            .child(div().min_w_0().child(label))
            .on_click(window.listener_for(root, move |this, _, _, cx| {
                this.layout.settings_section = section;
                this.dismiss_settings_popovers(cx);
                cx.notify();
            }))
            .into_any_element()
    }

    fn render_settings_content(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let query_raw = self.settings_search_query(cx);
        let query = query_raw.to_lowercase();
        let query_active = !query.is_empty();
        let t = i18n::t(self.lang);
        let mut content_inner = div()
            .w_full()
            .max_w(px(920.0))
            .flex()
            .flex_col()
            .gap_6()
            .px_6()
            .pb_6();

        if query_active {
            let matching_sections: Vec<SettingsSection> = [
                SettingsSection::General,
                SettingsSection::Tree,
                SettingsSection::Appearance,
                SettingsSection::FamilySearch,
                SettingsSection::Actions,
                SettingsSection::Events,
            ]
            .into_iter()
            .filter(|section| self.settings_section_has_results(*section, &query))
            .collect();

            if matching_sections.is_empty() {
                content_inner = content_inner.child(
                    div()
                        .py_8()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .text_color(self.theme.tokens.colors.text.primary)
                                .child(t.settings_search_results),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(self.theme.tokens.colors.text.muted)
                                .child(format!(
                                    "{} \"{}\"",
                                    t.settings_search_no_results, query_raw
                                )),
                        ),
                );
            } else {
                for section in matching_sections {
                    let panel = match section {
                        SettingsSection::General => div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .children(
                                self.render_settings_db_panel(&query).into_iter().chain(
                                    self.render_settings_startup_panel(root, window, &query)
                                        .into_iter(),
                                ),
                            )
                            .into_any_element(),
                        SettingsSection::Tree => self
                            .render_settings_tree_panel(root, window, &query)
                            .unwrap_or_else(|| div().into_any_element()),
                        SettingsSection::Appearance => self
                            .render_settings_appearance_panel(root, window, &query)
                            .unwrap_or_else(|| div().into_any_element()),
                        SettingsSection::FamilySearch => self
                            .render_settings_fs_panel(root, window, &query)
                            .unwrap_or_else(|| div().into_any_element()),
                        SettingsSection::Actions => self
                            .render_settings_actions_panel(root, window, &query)
                            .unwrap_or_else(|| div().into_any_element()),
                        SettingsSection::Events => self
                            .render_settings_events_panel(root, window, &query)
                            .unwrap_or_else(|| div().into_any_element()),
                    };
                    content_inner = content_inner.child(panel);
                }
            }
        } else {
            content_inner = content_inner.child(match self.layout.settings_section {
                SettingsSection::General => div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .children(
                        self.render_settings_db_panel("").into_iter().chain(
                            self.render_settings_startup_panel(root, window, "")
                                .into_iter(),
                        ),
                    )
                    .into_any_element(),
                SettingsSection::Tree => self
                    .render_settings_tree_panel(root, window, "")
                    .unwrap_or_else(|| div().into_any_element()),
                SettingsSection::Appearance => self
                    .render_settings_appearance_panel(root, window, "")
                    .unwrap_or_else(|| div().into_any_element()),
                SettingsSection::FamilySearch => self
                    .render_settings_fs_panel(root, window, "")
                    .unwrap_or_else(|| div().into_any_element()),
                SettingsSection::Actions => self
                    .render_settings_actions_panel(root, window, "")
                    .unwrap_or_else(|| div().into_any_element()),
                SettingsSection::Events => self
                    .render_settings_events_panel(root, window, "")
                    .unwrap_or_else(|| div().into_any_element()),
            });
        }

        let content = div()
            .w_full()
            .flex()
            .justify_center()
            .child(div().w_full().child(content_inner));

        content.into_any_element()
    }

    pub(crate) fn render_settings_overlay(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;

        let c_overlay = gpui::Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.5,
        };

        let backdrop = div()
            .id("settings_backdrop")
            .absolute()
            .inset_0()
            .bg(c_overlay)
            .on_click(window.listener_for(root, |this, _, window, cx| {
                this.close_settings_window(cx);
                window.remove_window();
            }))
            .on_scroll_wheel(|_, _, cx| {
                cx.stop_propagation();
            });

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let bevel = theme.tokens.colors.bevel.clone();

        // Create window listeners BEFORE calling render_settings (which also borrows window)
        let click_stop = window.listener_for(root, |_: &mut Self, _, _, cx| {
            cx.stop_propagation();
        });
        let click_stop2 = window.listener_for(root, |_: &mut Self, _, _, cx| {
            cx.stop_propagation();
        });

        let settings_content = self.render_settings(root, window, cx);

        let panel: gpui::AnyElement = if is_win95 {
            w95_raised_bevel_wrap(
                div()
                    .id("settings_panel")
                    .relative()
                    .w_full()
                    .h_full()
                    .overflow_hidden()
                    .on_click(click_stop)
                    .on_scroll_wheel(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(settings_content),
                &bevel,
            )
            .w(px(900.0))
            .h(px(640.0))
            .flex_shrink_0()
            .into_any_element()
        } else {
            div()
                .id("settings_panel")
                .relative()
                .w(px(900.0))
                .h(px(640.0))
                .overflow_hidden()
                .rounded(theme.corner(8.0))
                .border_1()
                .border_color(theme.tokens.colors.border.strong)
                .on_click(click_stop2)
                .on_scroll_wheel(|_, _, cx| {
                    cx.stop_propagation();
                })
                .when(!reduce_fx, |d| d.shadow_lg())
                .child(settings_content)
                .into_any_element()
        };

        // Get current drag position
        let drag_pos = self.layout.settings_drag.pos;

        // Create mouse tracking listeners for drag
        let on_move = window.listener_for(root, |this, event: &gpui::MouseMoveEvent, _window, cx| {
            if this.layout.settings_drag.dragging {
                let (ox, oy) = this.layout.settings_drag.drag_offset;
                let new_x = f32::from(event.position.x) - ox;
                let new_y = f32::from(event.position.y) - oy;
                this.layout.settings_drag.pos = Some((new_x, new_y));
                cx.notify();
            }
        });
        let on_up = window.listener_for(root, |this, _event: &gpui::MouseUpEvent, _window, cx| {
            if this.layout.settings_drag.dragging {
                this.layout.settings_drag.dragging = false;
                cx.notify();
            }
        });

        // suppress unused variable warning

        let outer = div()
            .absolute()
            .inset_0()
            .on_mouse_move(on_move)
            .on_mouse_up(gpui::MouseButton::Left, on_up)
            .child(backdrop);

        if let Some((px_val, py_val)) = drag_pos {
            // Positioned mode: panel at absolute coordinates
            outer
                .child(
                    div()
                        .absolute()
                        .left(px(px_val))
                        .top(px(py_val))
                        .child(panel),
                )
                .into_any_element()
        } else {
            // Default centered mode
            outer
                .flex()
                .justify_center()
                .items_center()
                .child(panel)
                .into_any_element()
        }
    }

    pub(crate) fn render_settings(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let search_query = self.settings_search_query(cx);
        let search_active = !search_query.trim().is_empty();
        let matching_sections: Vec<SettingsSection> = [
            SettingsSection::General,
            SettingsSection::Tree,
            SettingsSection::Appearance,
            SettingsSection::FamilySearch,
            SettingsSection::Actions,
            SettingsSection::Events,
        ]
        .into_iter()
        .filter(|section| self.settings_section_has_results(*section, &search_query))
        .collect();
        let settings_search_input = self.settings_search_input.clone();
        let is_win95 = theme.mode == ThemeMode::Win95;

        // ── Header: Win95 title bar or modern slim strip ───────────────────
        let header: gpui::AnyElement = if is_win95 {
            use crate::gui::views::explorer_dialogs::w95_titlebar_close_btn;
            let close_btn = w95_titlebar_close_btn(theme)
                .id("settings_close_btn")
                .cursor_pointer()
                .on_click(window.listener_for(root, |this, _, window, cx| {
                    this.close_settings_window(cx);
                    window.remove_window();
                }));
            div()
                .w_full()
                .h(px(18.0))
                .px(px(2.0))
                .bg(theme.tokens.colors.accent.default)
                .flex()
                .items_center()
                .justify_between()
                .cursor_grab()
                .on_mouse_down(gpui::MouseButton::Left, window.listener_for(root, |this, event: &gpui::MouseDownEvent, window, cx| {
                    let panel_w = 900.0_f32;
                    let panel_h = 640.0_f32;
                    let drag = &mut this.layout.settings_drag;
                    if drag.pos.is_none() {
                        let vp = window.viewport_size();
                        let px_ = (f32::from(vp.width) - panel_w) / 2.0;
                        let py_ = (f32::from(vp.height) - panel_h) / 2.0;
                        drag.pos = Some((px_, py_));
                    }
                    let (panel_x, panel_y) = drag.pos.unwrap();
                    drag.drag_offset = (
                        f32::from(event.position.x) - panel_x,
                        f32::from(event.position.y) - panel_y,
                    );
                    drag.dragging = true;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.tokens.colors.text.inverse)
                        .child(t.settings_title),
                )
                .child(close_btn)
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_5()
                .py_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.muted)
                .cursor_grab()
                .on_mouse_down(gpui::MouseButton::Left, window.listener_for(root, |this, event: &gpui::MouseDownEvent, window, cx| {
                    let panel_w = 900.0_f32;
                    let panel_h = 640.0_f32;
                    let drag = &mut this.layout.settings_drag;
                    if drag.pos.is_none() {
                        let vp = window.viewport_size();
                        let px_ = (f32::from(vp.width) - panel_w) / 2.0;
                        let py_ = (f32::from(vp.height) - panel_h) / 2.0;
                        drag.pos = Some((px_, py_));
                    }
                    let (panel_x, panel_y) = drag.pos.unwrap();
                    drag.drag_offset = (
                        f32::from(event.position.x) - panel_x,
                        f32::from(event.position.y) - panel_y,
                    );
                    drag.dragging = true;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.tokens.colors.text.primary)
                        .child(t.settings_title),
                )
                .child(
                    div()
                        .id("settings_close_btn")
                        .w(px(22.0))
                        .h(px(22.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme.corner(4.0))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.muted)
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .child("✕")
                        .on_click(window.listener_for(root, |this, _, window, cx| {
                            this.close_settings_window(cx);
                            window.remove_window();
                        })),
                )
                .into_any_element()
        };

        // ── Layout: sidebar left (220px) + content right ──────────────────────
        // The sidebar contains the search input at the top and nav items below.
        // The header is a slim strip with just the title + close button.
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.tokens.colors.bg.app)
            .on_key_down(window.listener_for(root, |this, event, window, cx| {
                this.on_settings_key_down(event, window, cx);
            }))
            .child(header)
            .child(
                // ── Body: sidebar + content ────────────────────────────────
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        // ── Left sidebar ──────────────────────────────────
                        div()
                            .flex()
                            .flex_col()
                            .w(px(220.0))
                            .flex_none()
                            .min_h_0()
                            .bg(theme.tokens.colors.bg.panel)
                            .border_r_1()
                            .border_color(theme.tokens.colors.border.muted)
                            // Search input at the top of the sidebar
                            .child(
                                div()
                                    .px_3()
                                    .pt_3()
                                    .pb_2()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(settings_search_input)
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme.tokens.colors.text.disabled)
                                            .child("🔍"),
                                    )
                            )
                            .child(div().h_px().mx_3().bg(theme.tokens.colors.border.muted))
                            // Nav items — label only shown when searching
                            .when(search_active, |d| {
                                d.child(
                                    div()
                                        .px_3()
                                        .pt_2()
                                        .pb_1()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.tokens.colors.text.disabled)
                                        .child(t.settings_search_results),
                                )
                            })
                            .child(
                                div()
                                    .id("settings-nav-scroll")
                                    .flex_grow()
                                    .overflow_scroll()
                                    .scrollbar_width(px(if theme.mode == crate::gui::theme::ThemeMode::Win95 { 16.0 } else { 8.0 }))
                                    .px_2()
                                    .pt_1()
                                    .pb_3()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(matching_sections.iter().copied().map(|section| {
                                        self.render_settings_nav_item(
                                            root,
                                            section,
                                            window,
                                            search_active,
                                        )
                                    })),
                            ),
                    )
                    .child(
                        // ── Right content ─────────────────────────────────
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px_6()
                                    .pt_4()
                                    .pb_3()
                                    .border_b_1()
                                    .border_color(theme.tokens.colors.border.muted)
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.tokens.colors.text.primary)
                                            .child(if search_active {
                                                format!("\"{}\"", search_query)
                                            } else {
                                                self.layout.settings_section.label(t).to_string()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-scroll")
                                    .flex_grow()
                                    .overflow_scroll()
                                    .scrollbar_width(px(if theme.mode == crate::gui::theme::ThemeMode::Win95 { 16.0 } else { 8.0 }))
                                    .pt_5()
                                    .child(self.render_settings_content(root, window, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }
}
