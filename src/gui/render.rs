use super::*;
use crate::gui::{i18n, messages::AppMessage};

impl Render for GpuiRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree_empty = self.explorer.person_lookup.is_empty()
            && !self.explorer.people_lookup_loading
            && self.explorer.root_person_id.is_empty();
        let show_wizard = tree_empty
            && matches!(
                self.active_view,
                View::Tree | View::Connections | View::Book
            );
        let content: gpui::AnyElement = if show_wizard {
            self.render_empty_wizard(cx).into_any_element()
        } else {
            match self.active_view {
                View::Tree => self.render_tree_view(window, cx).into_any_element(),
                View::Explorer => self.render_explorer(cx).into_any_element(),
                View::Connections => self.render_connections(cx).into_any_element(),
                View::Dna => self.render_dna(cx),
                View::Historical => self.render_historical(cx).into_any_element(),
                View::Dedupe => self.render_dedupe(cx).into_any_element(),
                View::Sync => self.render_sync(cx).into_any_element(),
                View::Data => self.render_data(cx).into_any_element(),
                View::Book => self.render_book(cx).into_any_element(),
                View::Info => self.render_info(cx).into_any_element(),
                View::Settings => self.render_settings(cx).into_any_element(),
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
            .font_family(ZED_UI_FONT)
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
                let had_tooltip = this.person_id_tooltip.take().is_some();
                let had_copied = this.person_id_tooltip_copied.take().is_some();
                if had_tooltip || had_copied {
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::on_global_key_down));

        if sync_running {
            root = root.child(self.render_sync_status_strip(cx));
        }

        root = root.child(content_row);
        root = root.child(self.render_bottom_status_bar());

        if has_modal {
            let modal = self.render_person_form_modal(cx);
            root = root.child(modal);
        }

        if self.showing_recent_fbooks {
            root = root.child(self.render_recent_fbooks_modal(cx));
        }

        if self.confirm_close_project {
            root = root.child(self.render_confirm_close_modal(cx));
        }

        // Global search palette (Cmd+K)
        if self.global_search_open {
            root = root.child(self.render_global_search_palette(cx));
        }

        if let Some(notice) = self.notice.clone() {
            let (border, bg) = if notice.level == NoticeLevel::Error {
                (rgb(0xE06C75), rgb(0x2C1E22))
            } else {
                (rgb(0x56B6C2), rgb(0x1F3A5E))
            };
            root = root.child(
                div()
                    .absolute()
                    .left(px(16.0))
                    .right(px(16.0))
                    .bottom(px(16.0))
                    .p_2()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .text_xs()
                    .text_color(rgb(0xE2E8F4))
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(notice.message)
                    .child(
                        div()
                            .id("close_notice_global")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(rgb(0x5C6370))
                            .bg(rgb(0x21252B))
                            .cursor_pointer()
                            .hover(|h| h.bg(rgb(0x2C313C)))
                            .child(i18n::t(self.lang).modal_close)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(AppMessage::DismissNotice, cx);
                            })),
                    ),
            );
        }

        root
    }
}

impl GpuiRoot {
    fn status_segment(&self, text: impl Into<SharedString>, accent: bool) -> gpui::Div {
        let t = &self.theme;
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
            .rounded(px(t.tokens.density.radius.xs))
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_size(t.text_xs())
            .line_height(t.line_height_tight())
            .text_color(text_color)
            .child(text.into())
    }

    fn status_divider(&self) -> gpui::Div {
        let t = &self.theme;
        div()
            .h(px(10.0))
            .w(px(1.0))
            .bg(t.tokens.colors.border.muted)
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

        // RIGHT: FamilySearch connection dot
        let (fs_dot_color, fs_label) = if self.fs.fs_connected {
            (t.tokens.colors.status.success, "FamilySearch")
        } else {
            (t.tokens.colors.text.disabled, "FamilySearch")
        };

        let fs_pill = div()
            .flex()
            .items_center()
            .gap_1()
            .h(t.control_xs())
            .px_2()
            .rounded(px(t.tokens.density.radius.xs))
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
            );

        div()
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
            .child(fs_pill)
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
                    .rounded(px(t.tokens.density.radius.xs))
                    .bg(t.tokens.colors.border.muted)
                    .flex()
                    .child(
                        div()
                            .h_full()
                            .w(px(fill_w))
                            .rounded(px(t.tokens.density.radius.xs))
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
                    .rounded(px(t.tokens.density.radius.sm))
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
                        this.handle_message(AppMessage::CancelSync, cx);
                    })),
            )
    }

    pub(crate) fn render_recent_fbooks_modal(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        use crate::gui::recent_files;
        let theme = &self.theme;
        let tr = i18n::t(self.lang);
        let recents = recent_files::load_recent();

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
            for path in &recents {
                let path_clone = path.clone();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("proyecto.fbook")
                    .to_string();
                let dir = path
                    .parent()
                    .and_then(|p| p.to_str())
                    .unwrap_or("")
                    .to_string();
                list = list.child(
                    div()
                        .id(gpui::SharedString::from(format!(
                            "recent-{}",
                            path.display()
                        )))
                        .px_3()
                        .py_2()
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.tokens.colors.text.primary)
                                .child(name),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(dir),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                AppMessage::OpenRecentFbook(path_clone.clone()),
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
            .w(px(480.0))
            .ml(px(-240.0))
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(px(8.0))
            .shadow_lg()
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
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.showing_recent_fbooks = false;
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
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(tr.open_other_fbook)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.showing_recent_fbooks = false;
                                this.handle_message(AppMessage::OpenFbook, cx);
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
                    this.showing_recent_fbooks = false;
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    fn render_confirm_close_modal(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let tr = i18n::t(self.lang);

        div()
            .absolute()
            .inset_0()
            .id("confirm-close-backdrop")
            .bg(gpui::rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(380.0))
                    .bg(theme.tokens.colors.bg.app)
                    .border_1()
                    .border_color(theme.tokens.colors.status.warning)
                    .rounded(px(8.0))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(theme.tokens.colors.border.default)
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme.tokens.colors.status.warning)
                            .child(tr.close_without_saving_title),
                    )
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(tr.close_without_saving_msg),
                    )
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .flex()
                            .gap_2()
                            .justify_end()
                            .child(
                                div()
                                    .id("close-proj-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child(tr.cancel)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::DismissCloseProjectConfirm,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .id("close-proj-save")
                                    .px_3()
                                    .py_1p5()
                                    .rounded(px(4.0))
                                    .bg(theme.tokens.colors.accent.default)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.inverse)
                                    .cursor_pointer()
                                    .hover(|h| h.opacity(0.85))
                                    .child(tr.save_first)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::DismissCloseProjectConfirm,
                                            cx,
                                        );
                                        this.handle_message(AppMessage::ExportFbook, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("close-proj-confirm")
                                    .px_3()
                                    .py_1p5()
                                    .rounded(px(4.0))
                                    .bg(theme.tokens.colors.status.error)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.inverse)
                                    .cursor_pointer()
                                    .hover(|h| h.opacity(0.85))
                                    .child(tr.close_without_saving_btn)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::ConfirmCloseProject, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
