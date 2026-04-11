use super::*;
use crate::gui::{
    i18n,
    messages::{AppMessage, ProjectMsg, SyncMsg, TreeMsg, UiMsg},
};
use gpui::{BoxShadow, Hsla, InteractiveElement, point};

impl Render for GpuiRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace_active = self.workspace_active;
        let tree_empty = self.explorer.person_lookup.is_empty()
            && !self.explorer.people_lookup_loading
            && self.explorer.root_person_id.is_empty();
        let show_wizard = workspace_active
            && tree_empty
            && matches!(
                self.active_view,
                View::Tree | View::Connections | View::Book
            );
        let content: gpui::AnyElement = if !workspace_active || show_wizard {
            self.render_empty_wizard(cx).into_any_element()
        } else {
            match self.active_view {
                View::Tree => self.render_tree_view(window, cx).into_any_element(),
                View::Explorer => {
                    self.ensure_pin_icon_cache();
                    self.render_explorer(window, cx).into_any_element()
                }
                View::Connections => self.render_connections(cx).into_any_element(),
                View::Dna => self.render_dna(cx),
                View::Historical => self.render_historical(cx).into_any_element(),
                View::Dedupe => self.render_dedupe(cx).into_any_element(),
                View::Sync => self.render_sync(cx).into_any_element(),
                View::Data => self.render_data(cx).into_any_element(),
                View::Book => self.render_book(cx).into_any_element(),
                View::Info => self.render_info(cx).into_any_element(),
                View::Settings => div().size_full().into_any_element(), // unreachable — Settings is now an overlay
                View::Map => self.render_map_view(window, cx).into_any_element(),
                View::Anniversaries => self.render_anniversaries(cx).into_any_element(),
            }
        };
        let has_modal = self.explorer.person_form.is_some();
        let sync_running = self.sync.running;

        let t = &self.theme;
        let content_row = div()
            .id("workspace-body")
            .flex_grow()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .font_family(t.tokens.typography.family.ui)
            .line_height(px(18.0))
            .text_color(t.tokens.colors.text.primary)
            .child(
                div()
                    .flex_grow()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .child(content),
            );

        let mut root = div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.0))
            .relative()
            .bg(t.tokens.colors.bg.app)
            .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                let had_tooltip = this.layout.person_id_tooltip.take().is_some();
                let had_copied = this.layout.person_id_tooltip_copied.take().is_some();
                let had_overlay_pid = this.layout.person_id_overlay_pid.take().is_some();
                let had_overlay_anchor = this.layout.person_id_overlay_anchor.take().is_some();
                let had_overlay_copied = this.layout.person_id_overlay_copied_pid.take().is_some();
                let had_overlay_hovered = this.layout.person_id_overlay_hovered;
                let had_overlay_trigger_hovered = this.layout.person_id_overlay_trigger_hovered;
                this.layout.person_id_overlay_hovered = false;
                this.layout.person_id_overlay_trigger_hovered = false;
                let had_wizard_menu = std::mem::take(&mut this.layout.wizard_import_menu_open);
                if had_tooltip
                    || had_copied
                    || had_overlay_pid
                    || had_overlay_anchor
                    || had_overlay_copied
                    || had_overlay_hovered
                    || had_overlay_trigger_hovered
                    || had_wizard_menu
                {
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::on_global_key_down));

        if workspace_active && sync_running {
            root = root.child(self.render_sync_status_strip(cx));
        }

        // In-window navigation bar: always on non-macOS; also on macOS in Win95 theme.
        // On non-macOS, always show the bar (even without a project) so the user
        // can reach Settings via the gear icon.
        let show_nav_bar = cfg!(not(target_os = "macos"))
            || (workspace_active && self.theme.mode == crate::gui::theme::ThemeMode::Win95);
        if show_nav_bar {
            root = root.child(self.render_in_app_nav_bar(cx));
        }

        root = root.child(content_row);
        if workspace_active {
            root = root.child(self.render_bottom_status_bar());
        }

        if has_modal {
            let modal = self.render_person_form_modal(cx);
            root = root.child(modal);
        }

        if self.layout.showing_recent_fbooks {
            root = root.child(self.render_recent_fbooks_modal(cx));
        }

        if self.layout.confirm_close_project {
            root = root.child(self.render_confirm_close_modal(cx));
        }

        // Global search palette (Cmd+K)
        if self.layout.global_search_open {
            root = root.child(self.render_global_search_palette(cx));
        }

        // Keyboard shortcuts overlay (?)
        if self.layout.shortcuts_overlay_open {
            root = root.child(self.render_shortcuts_overlay(cx));
        }

        // Menu bar dropdown overlay
        if show_nav_bar {
            if let Some(menu_idx) = self.layout.menu_bar_open {
                let is_win95 = self.theme.mode == crate::gui::theme::ThemeMode::Win95;
                let nav_h: f32 = if is_win95 { 20.0 } else { 28.0 };
                let sync_h: f32 = if workspace_active && sync_running { 24.0 } else { 0.0 };
                let top = sync_h + nav_h;

                // Calculate X offset from cumulative label widths.
                // Each char is ~7px at the small font size, plus 16px padding per trigger.
                let t = i18n::t(self.lang);
                let labels: &[&str] = &["FamilyBook", t.menu_file, t.menu_goto, t.menu_tools, t.menu_help];
                let char_w: f32 = 7.0;
                let pad: f32 = 16.0;
                let bar_pad: f32 = 4.0;
                let x: f32 = bar_pad + labels.iter().take(menu_idx as usize).map(|l| l.len() as f32 * char_w + pad).sum::<f32>();

                // Backdrop: dismiss on click (rendered first = behind dropdown)
                let backdrop = div()
                    .id("menu-bar-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.layout.menu_bar_open = None;
                        cx.notify();
                    }));
                root = root.child(backdrop);

                // Dropdown panel (rendered after backdrop = on top, receives clicks)
                let dropdown = self.render_menu_dropdown(menu_idx, is_win95, cx);
                let panel = div()
                    .absolute()
                    .top(px(top))
                    .left(px(x))
                    .child(dropdown);
                root = root.child(panel);
            }
        }

        if self.layout.settings_open {
            root = root.child(self.render_settings_overlay(&cx.entity(), window, cx));
        }

        if let Some(pending) = self.gedcom_pending_import.clone() {
            let theme = self.theme.clone();
            root = root.child(self.render_gedcom_preview_modal(&pending, &theme, cx));
        }

        if let Some(notice) = self.notice.clone() {
            let t = i18n::t(self.lang);
            let is_error = notice.level == NoticeLevel::Error;
            let is_win95 = self.theme.mode == crate::gui::theme::ThemeMode::Win95;
            let theme = &self.theme;
            let reduce_fx = theme.reduce_effects;

            // Title bar colors
            let titlebar_bg = if is_win95 {
                theme.tokens.colors.accent.default // Navy blue W95 title bar
            } else if is_error {
                theme.tokens.colors.status.error
            } else {
                theme.tokens.colors.accent.default
            };
            let titlebar_text = theme.tokens.colors.text.inverse;

            // Dialog body colors
            let body_bg = if is_win95 {
                theme.tokens.colors.bevel.face
            } else {
                theme.tokens.colors.bg.panel
            };
            let body_border = if is_win95 {
                theme.tokens.colors.bevel.dark_shadow
            } else if is_error {
                theme.tokens.colors.status.error.opacity(0.5)
            } else {
                theme.tokens.colors.border.strong
            };

            let icon = if is_error { "⛔" } else { "ℹ" };
            let title = if is_error {
                t.dialog_error_title
            } else {
                t.dialog_info_title
            };

            // OK button
            let ok_btn = if is_win95 {
                use crate::gui::ui::buttons::{ButtonVariant, ControlSize, button};
                button(theme, t.dialog_ok, ButtonVariant::Secondary, ControlSize::Sm, false)
                    .id("notice_ok_btn")
                    .min_w(px(75.0))
                    .h(px(23.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(UiMsg::DismissNotice, cx);
                    }))
                    .into_any_element()
            } else {
                div()
                    .id("notice_ok_btn")
                    .px_4()
                    .py(px(5.0))
                    .min_w(px(75.0))
                    .border_1()
                    .border_color(body_border)
                    .bg(theme.tokens.colors.bg.app)
                    .rounded(theme.corner(theme.tokens.density.radius.sm))
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(t.dialog_ok)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(UiMsg::DismissNotice, cx);
                    }))
                    .into_any_element()
            };

            // Title bar — SM_CYCAPTION = 18px in Win95
            let titlebar = div()
                .w_full()
                .px_2()
                .when(is_win95, |d| d.h(px(18.0)))
                .when(!is_win95, |d| d.py(px(4.0)))
                .rounded(px(0.0))
                .bg(titlebar_bg)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .when(is_win95, |d| d.text_size(px(11.0)))
                                .when(!is_win95, |d| d.text_sm())
                                .text_color(titlebar_text)
                                .child(icon),
                        )
                        .child(
                            div()
                                .when(is_win95, |d| d.text_size(px(11.0)))
                                .when(!is_win95, |d| d.text_sm())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(titlebar_text)
                                .child(title),
                        ),
                )
                .child(
                    div()
                        .id("notice_title_close")
                        .w(px(16.0))
                        .h(px(14.0))
                        .rounded(px(0.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(!is_win95, |d| d.text_xs().text_color(titlebar_text))
                        .when(is_win95, |d| {
                            use crate::gui::theme::apply_raised_bevel_w95;
                            apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                                .bg(theme.tokens.colors.bevel.face)
                                .text_size(px(8.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme.tokens.colors.text.primary)
                        })
                        .cursor_pointer()
                        .child("✕")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(UiMsg::DismissNotice, cx);
                        })),
                );

            // Dialog box
            let dialog = div()
                .id("notice_dialog")
                .w(px(380.0))
                .flex()
                .flex_col()
                .rounded(theme.corner(theme.tokens.density.radius.md))
                .overflow_hidden()
                .when(!is_win95, |d| d.border_1().border_color(body_border))
                .when(!is_win95 && !reduce_fx, |d| d.shadow_lg())
                .when(is_win95, |d| {
                    use crate::gui::theme::apply_raised_bevel_w95;
                    apply_raised_bevel_w95(d, &theme.tokens.colors.bevel)
                        .bg(theme.tokens.colors.bevel.face)
                })
                .child(titlebar)
                .child(
                    div()
                        .bg(body_bg)
                        .when(is_win95, |d| d.p(px(11.0)))
                        .when(!is_win95, |d| d.px(px(20.0)).py(px(16.0)))
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .when(is_win95, |d| d.text_size(px(11.0)))
                                .when(!is_win95, |d| d.text_sm())
                                .text_color(theme.tokens.colors.text.primary)
                                .child(notice.message.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .child(ok_btn),
                        ),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()));

            // Backdrop + centered dialog
            let backdrop = div()
                .id("notice_backdrop")
                .absolute()
                .inset_0()
                .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: if is_win95 { 0.15 } else { 0.45 } })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(UiMsg::DismissNotice, cx);
                }))
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation());

            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(backdrop)
                    .child(div().relative().child(dialog)),
            );
        }

        if let (Some(pid), Some((anchor_x, anchor_y))) = (
            self.layout.person_id_overlay_pid.clone(),
            self.layout.person_id_overlay_anchor,
        ) {
            let vp = window.viewport_size();
            let mut left = anchor_x + 10.0;
            let mut top = anchor_y + 8.0;
            let max_left = (f32::from(vp.width) - 300.0).max(8.0);
            let max_top = (f32::from(vp.height) - 120.0).max(8.0);
            left = left.clamp(8.0, max_left);
            top = top.clamp(8.0, max_top);

            root = root.child(
                div()
                    .id("person-id-overlay-layer")
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .on_hover(cx.listener(|this, hovered, _, cx| {
                        this.layout.person_id_overlay_hovered = *hovered;
                        if !*hovered && !this.layout.person_id_overlay_trigger_hovered {
                            this.clear_person_id_overlay();
                        }
                        cx.notify();
                    }))
                    .child(self.person_id_overlay_chip(pid, cx)),
            );
        }

        if let Some(menu_el) = self.render_tab_context_menu_overlay(window, cx) {
            root = root.child(menu_el);
        }

        root
    }
}

impl GpuiRoot {
    fn format_recent_meta(
        entry: &crate::gui::recent_files::RecentProjectEntry,
        t: &'static crate::gui::i18n::Translations,
    ) -> Option<String> {
        let preview = entry.preview.as_ref()?;
        let mut parts = Vec::new();

        let saved_at = preview
            .last_saved_at
            .as_deref()
            .unwrap_or(&preview.created_at);
        let saved_date = saved_at.get(..10).unwrap_or(saved_at);
        if !saved_date.is_empty() {
            parts.push(format!("{} {saved_date}", t.recent_saved_label));
        }

        parts.push(format!(
            "{} {}",
            preview.persons_count, t.recent_people_label
        ));

        if preview.media_count > 0 {
            parts.push(format!("{} {}", preview.media_count, t.recent_media_label));
        }

        if preview.includes_dna {
            parts.push("DNA".to_string());
        }

        Some(parts.join(" · "))
    }

    fn status_segment(&self, text: impl Into<SharedString>, accent: bool) -> gpui::Div {
        let t = &self.theme;
        let is_win95 = t.mode == crate::gui::theme::ThemeMode::Win95;

        if is_win95 {
            let bevel = &t.tokens.colors.bevel;
            use crate::gui::theme::apply_sunken_bevel_w95;
            apply_sunken_bevel_w95(
                div()
                    .h(px(14.0))
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .bg(bevel.face)
                    .text_size(px(11.0))
                    .line_height(px(13.0))
                    .text_color(t.tokens.colors.text.primary),
                bevel,
            )
            .child(text.into())
        } else {
            let (bg, border, text_color) = if accent {
                (
                    t.tokens.colors.bg.selected.opacity(0.55),
                    t.tokens.colors.border.selected,
                    t.tokens.colors.text.primary,
                )
            } else {
                (
                    t.tokens.colors.bg.panel_muted.opacity(0.0),
                    t.tokens.colors.border.muted.opacity(0.0),
                    t.tokens.colors.text.muted,
                )
            };

            div()
                .h(t.control_xs())
                .px_2()
                .flex()
                .items_center()
                .rounded(t.corner(t.tokens.density.radius.xs))
                .border_1()
                .border_color(border)
                .bg(bg)
                .text_size(t.text_xs())
                .line_height(t.line_height_tight())
                .text_color(text_color)
                .child(text.into())
        }
    }

    fn status_divider(&self) -> gpui::Div {
        let t = &self.theme;
        let is_win95 = t.mode == crate::gui::theme::ThemeMode::Win95;

        if is_win95 {
            let bevel = &t.tokens.colors.bevel;
            div()
                .h(px(10.0))
                .w(px(2.0))
                .border_l_1()
                .border_color(bevel.dark_shadow)
                .shadow(vec![BoxShadow {
                    color: bevel.white,
                    offset: point(px(1.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(0.0),
                }])
        } else {
            div()
                .h(px(10.0))
                .w(px(1.0))
                .bg(t.tokens.colors.border.muted)
        }
    }

    fn render_bottom_status_bar(&self) -> impl IntoElement {
        let t = &self.theme;
        let person_count = self.explorer.person_lookup.len();
        let is_loading = self.tree.tree_loading || self.explorer.people_lookup_loading;

        // LEFT: person count, loading indicator, sync status, tree zoom
        let mut left = div()
            .flex()
            .items_center()
            .flex_grow()
            .min_h(px(0.0))
            .overflow_hidden()
            .gap_1()
            .child(self.status_segment(format!("{person_count} people"), false));

        if is_loading {
            left = left
                .child(self.status_divider())
                .child(self.status_segment("Loading...", true));
        }

        if self.sync.running {
            let sync_label = if self.sync.queue_count > 0 {
                format!("Active sync - {} in queue", self.sync.queue_count)
            } else {
                "Active sync".to_string()
            };
            left = left
                .child(self.status_divider())
                .child(self.status_segment(sync_label, true));
        } else if self.sync.queue_count > 0 {
            left = left
                .child(self.status_divider())
                .child(self.status_segment(format!("{} in queue", self.sync.queue_count), false));
        }

        if self.active_view == View::Tree {
            let zoom_pct = (self.tree.zoom * 100.0).round() as i32;
            left = left
                .child(self.status_divider())
                .child(self.status_segment(format!("Zoom {zoom_pct}%"), false));
        }

        // Project save state badge — visible for canonical projects and temporary recovered sessions.
        // Rendered as dot + label (no border/bg) to avoid looking like a button.
        if self.current_fbook_path.is_some() || self.workspace_recovery_mode {
            let tr = i18n::t(self.lang);
            let badge = match self.project_save_state {
                ProjectSaveState::Saving => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div().w(px(6.0)).h(px(6.0)).rounded_full().bg(t
                                .tokens
                                .colors
                                .accent
                                .default),
                        )
                        .child(
                            div()
                                .text_size(t.text_xs())
                                .line_height(t.line_height_tight())
                                .text_color(t.tokens.colors.text.muted)
                                .child(tr.data_project_saving),
                        ),
                ),
                ProjectSaveState::Failed => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div().w(px(6.0)).h(px(6.0)).rounded_full().bg(t
                                .tokens
                                .colors
                                .status
                                .error),
                        )
                        .child(
                            div()
                                .text_size(t.text_xs())
                                .line_height(t.line_height_tight())
                                .text_color(t.tokens.colors.status.error)
                                .child(tr.data_project_save_failed),
                        ),
                ),
                ProjectSaveState::Idle if self.project_dirty => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div().w(px(6.0)).h(px(6.0)).rounded_full().bg(t
                                .tokens
                                .colors
                                .status
                                .warning),
                        )
                        .child(
                            div()
                                .text_size(t.text_xs())
                                .line_height(t.line_height_tight())
                                .text_color(t.tokens.colors.text.muted)
                                .child(tr.data_project_unsaved),
                        ),
                ),
                _ => None,
            };

            if let Some(badge) = badge {
                left = left.child(self.status_divider()).child(badge);
            }
        }

        // RIGHT: FamilySearch connection indicator
        let is_win95_bar = t.mode == crate::gui::theme::ThemeMode::Win95;
        let (fs_dot_color, fs_label) = if self.fs.fs_connected {
            (t.tokens.colors.status.success, "FamilySearch")
        } else {
            (t.tokens.colors.text.disabled, "FamilySearch")
        };

        let fs_pill = if is_win95_bar {
            // Win95: flat sunken status segment, no dot
            self.status_segment(fs_label, self.fs.fs_connected)
        } else {
            div()
                .flex()
                .items_center()
                .gap_1()
                .h(t.control_xs())
                .px_2()
                .rounded(t.corner(t.tokens.density.radius.xs))
                .border_1()
                .border_color(t.tokens.colors.border.muted.opacity(0.0))
                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(fs_dot_color))
                .child(
                    div()
                        .text_size(t.text_xs())
                        .line_height(t.line_height_tight())
                        .text_color(if self.fs.fs_connected {
                            t.tokens.colors.text.secondary
                        } else {
                            t.tokens.colors.text.disabled
                        })
                        .child(fs_label),
                )
        };

        let mut status_bar = div()
            .id("global_status_bar")
            .w_full()
            .h(px(t.tokens.density.control_height.sm + 2.0))
            .px_2()
            .border_t_1()
            .border_color(t.tokens.colors.border.muted)
            .bg(t.tokens.colors.bg.panel_muted)
            .flex()
            .items_center()
            .justify_between()
            .child(left)
            .child(fs_pill);

        if t.mode == crate::gui::theme::ThemeMode::Win95 {
            let bevel = &t.tokens.colors.bevel;
            status_bar = status_bar
                .h(px(18.0))
                .border_t_1()
                .border_color(bevel.white)
                .bg(bevel.face);
        }
        status_bar
    }

    fn render_sync_status_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let completed = self.sync.progress_completed;
        let total = self.sync.progress_total;
        let detail = self.sync.progress_detail.clone();
        let queue_count = self.sync.queue_count;

        let mode_label = match self.sync.worker_mode {
            Some(FsWorkerMode::ImportTree) => "Importing tree",
            Some(FsWorkerMode::StubSync) => "Syncing profiles",
            _ => "Syncing",
        };

        let progress_ratio = if total > 0 {
            (completed as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0_f32
        };

        let counter_text = if total > 0 {
            format!("{completed} / {total}")
        } else if queue_count > 0 {
            format!("{queue_count} in queue")
        } else {
            "Iniciando...".to_string()
        };

        let bar_w = 160.0_f32;
        let fill_w = bar_w * progress_ratio;

        let detail_short = if detail.trim().is_empty() {
            "Preparando...".to_string()
        } else {
            detail.chars().take(72).collect::<String>()
        };

        div()
            .w_full()
            .h(px(t.tokens.density.control_height.md + 2.0))
            .bg(t.tokens.colors.bg.surface)
            .border_b_1()
            .border_color(t.tokens.colors.border.muted)
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            // mode label
            .child(
                div()
                    .text_size(t.text_xs())
                    .line_height(t.line_height_tight())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.tokens.colors.status.info)
                    .child(format!("⟳ {mode_label}")),
            )
            // visual progress bar
            .child(
                div()
                    .w(px(bar_w))
                    .h(px(4.0))
                    .rounded(t.corner(t.tokens.density.radius.xs))
                    .bg(t.tokens.colors.border.muted)
                    .flex()
                    .child(
                        div()
                            .h_full()
                            .w(px(fill_w))
                            .rounded(t.corner(t.tokens.density.radius.xs))
                            .bg(t.tokens.colors.status.info),
                    ),
            )
            // counter
            .child(
                div()
                    .text_size(t.text_xs())
                    .line_height(t.line_height_tight())
                    .text_color(t.tokens.colors.text.secondary)
                    .child(counter_text),
            )
            // detail (flex-grow to take remaining space)
            .child(
                div()
                    .flex_1()
                    .text_size(t.text_xs())
                    .line_height(t.line_height_tight())
                    .text_color(t.tokens.colors.text.muted)
                    .child(detail_short),
            )
            // stop button
            .child(
                div()
                    .id("sync_stop_strip_btn")
                    .h(t.control_xs())
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded(t.corner(t.tokens.density.radius.sm))
                    .border_1()
                    .border_color(t.tokens.colors.status.error.opacity(0.6))
                    .bg(t.tokens.colors.status.error.opacity(0.10))
                    .text_size(t.text_xs())
                    .line_height(t.line_height_tight())
                    .text_color(t.tokens.colors.status.error)
                    .cursor_pointer()
                    .hover(|h| h.bg(t.tokens.colors.status.error.opacity(0.20)))
                    .child(i18n::t(self.lang).stop_process_btn)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(SyncMsg::CancelSync, cx);
                    })),
            )
    }

    pub(crate) fn render_recent_fbooks_modal(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let tr = i18n::t(self.lang);
        let recents = crate::gui::recent_files::load_recent_entries();

        let mut list = div().flex().flex_col().gap_1();

        if recents.is_empty() {
            list = list.child(
                div()
                    .px_4()
                    .py_3()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(tr.no_recent_projects),
            );
        } else {
            for entry in &recents {
                let path_clone = entry.path.clone();
                let title = modal_recent_entry_title(entry);
                let file_line = if title != entry.file_name {
                    Some(entry.file_name.clone())
                } else {
                    None
                };
                let meta = modal_recent_entry_meta(entry, tr);
                list = list.child(
                    div()
                        .id(gpui::SharedString::from(format!(
                            "recent-{}",
                            entry.path.display()
                        )))
                        .px_3()
                        .py_2()
                        .rounded(theme.corner(4.0))
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.tokens.colors.text.primary)
                                .child(title),
                        )
                        .when_some(file_line, |col, file_name| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child(file_name),
                            )
                        })
                        .when_some(meta, |col, meta| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(meta),
                            )
                        })
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(entry.dir.clone()),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                ProjectMsg::OpenRecentFbook(path_clone.clone()),
                                cx,
                            );
                        })),
                );
            }
        }

        let panel = div()
            .absolute()
            .top(px(80.0))
            .left_1_2()
            .w(px(560.0))
            .ml(px(-280.0))
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(theme.corner(8.0))
            .when(!reduce_fx, |d| d.shadow_lg())
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                // Header
                div()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.tokens.colors.border.default)
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme.tokens.colors.text.primary)
                            .child(tr.recent_projects_title),
                    )
                    .child(
                        div()
                            .id("close-recent-modal")
                            .px_2()
                            .py_0p5()
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.layout.showing_recent_fbooks = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_grow().overflow_hidden().p_2().child(list))
            .child(
                // Footer: "Abrir otro archivo..."
                div()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(theme.tokens.colors.border.default)
                    .child(
                        div()
                            .id("open-other-fbook")
                            .px_3()
                            .py_1p5()
                            .rounded(theme.corner(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(tr.open_other_fbook)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.layout.showing_recent_fbooks = false;
                                this.handle_message(ProjectMsg::OpenFbook, cx);
                            })),
                    ),
            );

        div()
            .absolute()
            .inset_0()
            .id("recent-fbooks-backdrop")
            .child(div().absolute().inset_0().bg(gpui::rgba(0x00000080)))
            .child(panel)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.layout.showing_recent_fbooks = false;
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    fn render_confirm_close_modal(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let tr = i18n::t(self.lang);
        let is_quit = matches!(
            self.pending_project_action,
            Some(PendingProjectAction::QuitApp)
        );
        let title = if is_quit {
            tr.quit_without_saving_title
        } else {
            tr.close_without_saving_title
        };
        let message = if is_quit {
            tr.quit_without_saving_msg
        } else {
            tr.close_without_saving_msg
        };
        let confirm_label = if is_quit {
            tr.quit_without_saving_btn
        } else {
            tr.close_without_saving_btn
        };

        let is_win95 = self.theme.mode == crate::gui::theme::ThemeMode::Win95;

        let cancel_btn = {
            if is_win95 {
                use crate::gui::theme::w95_raised_bevel_wrap;
                let bevel = &theme.tokens.colors.bevel;
                w95_raised_bevel_wrap(
                    div()
                        .flex().flex_grow().items_center().justify_center()
                        .px_3().py_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(tr.cancel),
                    bevel,
                )
                .id("close-proj-cancel")
                .min_w(px(70.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(ProjectMsg::DismissCloseProjectConfirm, cx);
                }))
            } else {
                div()
                    .id("close-proj-cancel")
                    .px_3().py_1p5().rounded(theme.corner(4.0))
                    .border_1().border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs().text_color(theme.tokens.colors.text.secondary)
                    .cursor_pointer().hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(tr.cancel)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(ProjectMsg::DismissCloseProjectConfirm, cx);
                    }))
            }
        };
        let save_btn = {
            if is_win95 {
                use crate::gui::theme::w95_raised_bevel_wrap;
                let bevel = &theme.tokens.colors.bevel;
                w95_raised_bevel_wrap(
                    div()
                        .flex().flex_grow().items_center().justify_center()
                        .px_3().py_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(tr.save_first),
                    bevel,
                )
                .id("close-proj-save")
                .min_w(px(70.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.layout.confirm_close_project = false;
                    this.continue_pending_project_action_after_save =
                        this.pending_project_action.is_some();
                    cx.notify();
                    this.handle_message(ProjectMsg::SaveProject, cx);
                }))
            } else {
                div()
                    .id("close-proj-save")
                    .px_3().py_1p5().rounded(theme.corner(4.0))
                    .bg(theme.tokens.colors.accent.default)
                    .text_xs().text_color(theme.tokens.colors.text.inverse)
                    .cursor_pointer().hover(|h| h.opacity(0.85))
                    .child(tr.save_first)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.layout.confirm_close_project = false;
                        this.continue_pending_project_action_after_save =
                            this.pending_project_action.is_some();
                        cx.notify();
                        this.handle_message(ProjectMsg::SaveProject, cx);
                    }))
            }
        };
        let confirm_btn = {
            if is_win95 {
                use crate::gui::theme::w95_raised_bevel_wrap;
                let bevel = &theme.tokens.colors.bevel;
                w95_raised_bevel_wrap(
                    div()
                        .flex().flex_grow().items_center().justify_center()
                        .px_3().py_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.status.error)
                        .child(confirm_label),
                    bevel,
                )
                .id("close-proj-confirm")
                .min_w(px(70.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(ProjectMsg::ConfirmCloseProject, cx);
                }))
            } else {
                div()
                    .id("close-proj-confirm")
                    .px_3().py_1p5().rounded(theme.corner(4.0))
                    .bg(theme.tokens.colors.status.error)
                    .text_xs().text_color(theme.tokens.colors.text.inverse)
                    .cursor_pointer().hover(|h| h.opacity(0.85))
                    .child(confirm_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(ProjectMsg::ConfirmCloseProject, cx);
                    }))
            }
        };

        let dialog_panel = if is_win95 {
            use crate::gui::theme::w95_raised_bevel_wrap;
            use crate::gui::views::explorer_dialogs::w95_titlebar_close_btn;
            let bevel = &theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .flex().flex_col()
                    .flex_grow()
                    .overflow_hidden()
                    .child(
                        div()
                            .w_full().h(px(20.0)).px_1()
                            .bg(theme.tokens.colors.accent.default)
                            .flex().items_center().justify_between()
                            .child(
                                div()
                                    .text_xs().font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.tokens.colors.text.inverse)
                                    .child(title),
                            )
                            .child(
                                w95_titlebar_close_btn(&theme)
                                    .id("close-modal-x")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(ProjectMsg::DismissCloseProjectConfirm, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .px_4().py_3().flex().flex_col().gap_4()
                            .child(
                                div()
                                    .text_xs().text_color(theme.tokens.colors.text.primary)
                                    .child(message),
                            )
                            .child(
                                div()
                                    .flex().gap_2().justify_end()
                                    .child(cancel_btn)
                                    .child(save_btn)
                                    .child(confirm_btn),
                        ),
                ),
                bevel,
            )
            .w(px(380.0))
        } else {
            div()
                .w(px(380.0))
                .bg(theme.tokens.colors.bg.app)
                .border_1().border_color(theme.tokens.colors.status.warning)
                .rounded(theme.corner(8.0)).when(!reduce_fx, |d| d.shadow_lg())
                .flex().flex_col().overflow_hidden()
                .child(
                    div()
                        .px_4().py_3()
                        .border_b_1().border_color(theme.tokens.colors.border.default)
                        .text_sm().font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme.tokens.colors.status.warning)
                        .child(title),
                )
                .child(
                    div()
                        .px_4().py_3()
                        .text_sm().text_color(theme.tokens.colors.text.secondary)
                        .child(message),
                )
                .child(
                    div()
                        .px_4().py_3().flex().gap_2().justify_end()
                        .child(cancel_btn)
                        .child(save_btn)
                        .child(confirm_btn),
                )
        };

        div()
            .absolute()
            .inset_0()
            .id("confirm-close-backdrop")
            .bg(gpui::rgba(if is_win95 { 0x00000026 } else { 0x00000088 }))
            .flex()
            .items_center()
            .justify_center()
            .child(dialog_panel)
            .into_any_element()
    }

    fn render_in_app_nav_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        let bar_bg = if is_win95 {
            theme.tokens.colors.bevel.face
        } else {
            theme.tokens.colors.bg.surface
        };
        let bar_border = if is_win95 {
            theme.tokens.colors.bevel.dark_shadow
        } else {
            theme.tokens.colors.border.default
        };

        let open_menu = self.layout.menu_bar_open;

        let bevel_face = theme.tokens.colors.bevel.face;
        let mut bar = div()
            .id("in-app-nav-bar")
            .flex()
            .flex_row()
            .w_full()
            .bg(bar_bg)
            .when(!is_win95, |b| b.border_b_1().border_color(bar_border))
            .flex_shrink_0()
            .relative();

        if is_win95 {
            use crate::gui::theme::apply_raised_bevel_w95;
            bar = apply_raised_bevel_w95(bar.h(px(20.0)).items_center().bg(bevel_face), &theme.tokens.colors.bevel);
        } else {
            bar = bar.py(px(1.0)).px(px(4.0)).gap_x(px(0.0));
        }

        // ── Menu definitions ─────────────────────────────────────────────
        // Each top-level menu: (index, label, items)
        // Items: (label, shortcut_hint, message_or_none)
        //   None message = separator

        // Menu 0: FamilyBook
        let menu_0_label = "FamilyBook";
        // Menu 1: Archivo
        let menu_1_label = t.menu_file;
        // Menu 2: Ir
        let menu_2_label = t.menu_goto;
        // Menu 3: Herramientas
        let menu_3_label = t.menu_tools;
        // Menu 4: Ayuda
        let menu_4_label = t.menu_help;

        let menu_labels: &[&str] = &[menu_0_label, menu_1_label, menu_2_label, menu_3_label, menu_4_label];

        for (idx, label) in menu_labels.iter().enumerate() {
            let menu_idx = idx as u8;
            let is_open = open_menu == Some(menu_idx);

            let trigger = self.render_menu_bar_trigger(
                SharedString::from(format!("menu_trigger_{idx}")),
                label,
                is_open,
                menu_idx,
                bar_bg,
                is_win95,
                cx,
            );

            bar = bar.child(trigger);
        }

        bar
    }

    fn render_menu_bar_trigger(
        &self,
        id: SharedString,
        label: &str,
        is_open: bool,
        menu_idx: u8,
        bar_bg: Hsla,
        is_win95: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        if is_win95 {
            // Capture colors by value so the hover closure is 'static-friendly.
            let c_accent = theme.tokens.colors.accent.default;
            let c_text_sel = theme.tokens.colors.text.inverse;  // white
            let c_text_norm = theme.tokens.colors.text.primary; // black
            let font = theme.tokens.typography.family.ui;
            let fsz = theme.text_sm();
            div()
                .id(id)
                .px(px(8.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .bg(if is_open { c_accent } else { bar_bg })
                .text_color(if is_open { c_text_sel } else { c_text_norm })
                .text_size(fsz)
                .font_family(font)
                .hover(move |s| s.bg(c_accent).text_color(c_text_sel))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.layout.menu_bar_open = if this.layout.menu_bar_open == Some(menu_idx) { None } else { Some(menu_idx) };
                    cx.notify();
                }))
                .child(label.to_string())
                .into_any_element()
        } else {
            let text_color = if is_open {
                theme.tokens.colors.text.primary
            } else {
                theme.tokens.colors.text.secondary
            };
            let item_bg = if is_open {
                theme.tokens.colors.bg.hover
            } else {
                Hsla::transparent_black()
            };
            div()
                .id(id)
                .px(px(8.0))
                .py(px(3.0))
                .rounded(theme.corner(4.0))
                .bg(item_bg)
                .text_color(text_color)
                .text_size(theme.text_sm())
                .font_family(theme.tokens.typography.family.ui)
                .hover(|s| s.bg(theme.tokens.colors.bg.hover))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.layout.menu_bar_open = if this.layout.menu_bar_open == Some(menu_idx) { None } else { Some(menu_idx) };
                    cx.notify();
                }))
                .on_hover(cx.listener(move |this, hovered, _, cx| {
                    if *hovered && this.layout.menu_bar_open.is_some() {
                        this.layout.menu_bar_open = Some(menu_idx);
                        cx.notify();
                    }
                }))
                .child(label.to_string())
                .into_any_element()
        }
    }

    fn render_menu_dropdown(
        &self,
        menu_idx: u8,
        is_win95: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let ws = self.workspace_active;

        // Build items: Vec<MenuDropdownItem>
        enum MenuDropdownItem {
            Action { label: &'static str, shortcut: &'static str, enabled: bool, msg: AppMessage },
            Separator,
            SubHeader { label: &'static str },
        }

        let items: Vec<MenuDropdownItem> = match menu_idx {
            0 => {
                // FamilyBook
                vec![
                    MenuDropdownItem::Action { label: t.menu_about, shortcut: "", enabled: true, msg: UiMsg::NavigateTo(View::Info).into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_settings, shortcut: "Ctrl+,", enabled: true, msg: UiMsg::NavigateTo(View::Settings).into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_quit, shortcut: "Ctrl+Q", enabled: true, msg: ProjectMsg::QuitApp.into() },
                ]
            }
            1 => {
                // Archivo
                let mut v = vec![
                    MenuDropdownItem::Action { label: t.menu_new_project, shortcut: "Ctrl+N", enabled: true, msg: ProjectMsg::NewProject.into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_open_project, shortcut: "Ctrl+O", enabled: true, msg: ProjectMsg::OpenFbook.into() },
                    MenuDropdownItem::Action { label: t.menu_recent_projects, shortcut: "Ctrl+Shift+O", enabled: true, msg: ProjectMsg::ShowRecentFbooks.into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_save, shortcut: "Ctrl+S", enabled: ws, msg: ProjectMsg::SaveProject.into() },
                    MenuDropdownItem::Action { label: t.menu_save_as, shortcut: "Ctrl+Shift+S", enabled: ws, msg: ProjectMsg::ExportFbook.into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::SubHeader { label: t.menu_import },
                    MenuDropdownItem::Action { label: t.menu_import_gedcom, shortcut: "", enabled: true, msg: ProjectMsg::ImportGedcom.into() },
                    MenuDropdownItem::Action { label: t.menu_import_backup, shortcut: "", enabled: true, msg: ProjectMsg::ImportBackup.into() },
                    MenuDropdownItem::Action { label: t.menu_import_from_fs, shortcut: "", enabled: true, msg: ProjectMsg::StartFamilySearchProject.into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::SubHeader { label: t.menu_export },
                ];
                v.push(MenuDropdownItem::Action { label: t.menu_export_tree_svg, shortcut: "", enabled: ws, msg: TreeMsg::ExportTreeSvg.into() });
                v.push(MenuDropdownItem::Action { label: t.menu_export_tree_pdf, shortcut: "", enabled: ws, msg: TreeMsg::ExportTreePdf.into() });
                v.push(MenuDropdownItem::Action { label: t.menu_export_gedcom, shortcut: "", enabled: ws, msg: ProjectMsg::ExportGedcom.into() });
                v.push(MenuDropdownItem::Action { label: t.menu_export_sqlite, shortcut: "", enabled: ws, msg: ProjectMsg::BackupSqlite.into() });
                v.push(MenuDropdownItem::Action { label: t.menu_export_zip, shortcut: "", enabled: ws, msg: ProjectMsg::BackupZip.into() });
                v.push(MenuDropdownItem::Separator);
                v.push(MenuDropdownItem::Action { label: t.menu_close_project, shortcut: "Ctrl+Shift+W", enabled: ws, msg: ProjectMsg::CloseProject.into() });
                v
            }
            2 => {
                // Ir
                vec![
                    MenuDropdownItem::Action { label: t.menu_people, shortcut: "Ctrl+1", enabled: ws, msg: UiMsg::NavigateTo(View::Explorer).into() },
                    MenuDropdownItem::Action { label: t.menu_tree, shortcut: "Ctrl+2", enabled: ws, msg: UiMsg::NavigateTo(View::Tree).into() },
                    MenuDropdownItem::Action { label: t.menu_relationship, shortcut: "Ctrl+3", enabled: ws, msg: UiMsg::NavigateTo(View::Connections).into() },
                    MenuDropdownItem::Action { label: t.menu_events, shortcut: "Ctrl+4", enabled: ws, msg: UiMsg::NavigateTo(View::Historical).into() },
                    MenuDropdownItem::Action { label: t.menu_dna, shortcut: "Ctrl+5", enabled: ws, msg: UiMsg::NavigateTo(View::Dna).into() },
                    MenuDropdownItem::Action { label: t.menu_map, shortcut: "", enabled: ws, msg: UiMsg::NavigateTo(View::Map).into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_book, shortcut: "Ctrl+6", enabled: ws, msg: UiMsg::NavigateTo(View::Book).into() },
                    MenuDropdownItem::Action { label: t.menu_data, shortcut: "Ctrl+8", enabled: ws, msg: UiMsg::NavigateTo(View::Data).into() },
                    MenuDropdownItem::Action { label: t.menu_anniversaries, shortcut: "", enabled: ws, msg: UiMsg::NavigateTo(View::Anniversaries).into() },
                ]
            }
            3 => {
                // Herramientas
                vec![
                    MenuDropdownItem::Action { label: t.menu_sync, shortcut: "Ctrl+7", enabled: ws, msg: UiMsg::NavigateTo(View::Sync).into() },
                    MenuDropdownItem::Action { label: t.menu_duplicates, shortcut: "Ctrl+9", enabled: ws, msg: UiMsg::NavigateTo(View::Dedupe).into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_verify_db, shortcut: "", enabled: ws, msg: UiMsg::ReloadDbStatus.into() },
                ]
            }
            4 => {
                // Ayuda
                vec![
                    MenuDropdownItem::Action { label: t.menu_report_bug, shortcut: "", enabled: true, msg: UiMsg::OpenUrl("https://github.com/wilfredor/familybook/issues/new/choose").into() },
                    MenuDropdownItem::Action { label: t.menu_request_feature, shortcut: "", enabled: true, msg: UiMsg::OpenUrl("https://github.com/wilfredor/familybook/issues/new?labels=enhancement&title=Feature%3A+").into() },
                    MenuDropdownItem::Separator,
                    MenuDropdownItem::Action { label: t.menu_info, shortcut: "", enabled: ws, msg: UiMsg::NavigateTo(View::Info).into() },
                ]
            }
            _ => vec![],
        };

        let dropdown_bg = if is_win95 {
            theme.tokens.colors.bevel.face
        } else {
            theme.tokens.colors.bg.panel
        };
        let dropdown_border = if is_win95 {
            theme.tokens.colors.bevel.dark_shadow
        } else {
            theme.tokens.colors.border.strong
        };

        let mut panel = div()
            .min_w(px(240.0))
            .bg(dropdown_bg)
            .border_1()
            .border_color(dropdown_border)
            .py(px(4.0));

        if !is_win95 {
            panel = panel
                .rounded(theme.corner(6.0))
                .shadow_lg();
        }

        for item in &items {
            match item {
                MenuDropdownItem::Separator => {
                    panel = panel.child(
                        div()
                            .mx(px(8.0))
                            .my(px(4.0))
                            .h_px()
                            .bg(if is_win95 { theme.tokens.colors.bevel.dark_shadow } else { theme.tokens.colors.border.muted }),
                    );
                }
                MenuDropdownItem::SubHeader { label } => {
                    panel = panel.child(
                        div()
                            .px(px(12.0))
                            .py(px(2.0))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(label.to_string()),
                    );
                }
                MenuDropdownItem::Action { label, shortcut, enabled, msg } => {
                    let msg = msg.clone();
                    let enabled = *enabled;
                    let text_color = if enabled {
                        theme.tokens.colors.text.primary
                    } else {
                        theme.tokens.colors.text.disabled
                    };
                    let shortcut_color = theme.tokens.colors.text.muted;

                    let mut row = div()
                        .id(SharedString::from(format!("dd_{label}")))
                        .px(px(12.0))
                        .py(px(3.0))
                        .mx(px(4.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.0))
                        .text_size(theme.text_sm())
                        .font_family(theme.tokens.typography.family.ui)
                        .text_color(text_color)
                        .child(label.to_string());

                    if !shortcut.is_empty() {
                        row = row.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(shortcut_color)
                                .flex_shrink_0()
                                .child(shortcut.to_string()),
                        );
                    }

                    if enabled {
                        if !is_win95 {
                            row = row.rounded(theme.corner(4.0));
                        }
                        row = row
                            .cursor_pointer()
                            .hover(|s| {
                                s.bg(if is_win95 {
                                    theme.tokens.colors.accent.default
                                } else {
                                    theme.tokens.colors.accent.default.opacity(0.12)
                                })
                                .text_color(if is_win95 {
                                    theme.tokens.colors.text.inverse
                                } else {
                                    theme.tokens.colors.accent.default
                                })
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.layout.menu_bar_open = None;
                                this.handle_message(msg.clone(), cx);
                            }));
                    }

                    panel = panel.child(row);
                }
            }
        }

        panel.into_any_element()
    }
}

fn modal_recent_entry_title(entry: &crate::gui::recent_files::RecentProjectEntry) -> String {
    entry
        .preview
        .as_ref()
        .and_then(|preview| preview.project_title.clone())
        .filter(|title| !title.trim().is_empty())
        .or_else(|| {
            entry
                .preview
                .as_ref()
                .and_then(|preview| preview.root_person_name.clone())
                .filter(|name| !name.trim().is_empty())
        })
        .unwrap_or_else(|| entry.file_name.clone())
}

fn modal_recent_entry_meta(
    entry: &crate::gui::recent_files::RecentProjectEntry,
    t: &'static crate::gui::i18n::Translations,
) -> Option<String> {
    GpuiRoot::format_recent_meta(entry, t)
}
