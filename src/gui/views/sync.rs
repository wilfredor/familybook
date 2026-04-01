use gpui::{Context, IntoElement, div, prelude::*, px, uniform_list};

use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{FsWorkerMode, GpuiRoot, i18n};

pub(crate) fn parse_generation_input(raw: &str, fallback: u32) -> u32 {
    let value = raw.trim();
    if value.is_empty() {
        return fallback;
    }
    value.parse::<u32>().unwrap_or(fallback).clamp(0, 12)
}

impl GpuiRoot {
    pub(crate) fn render_sync(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let queue_count = self.sync.queue_count;
        let stub_count = self.sync.stub_count;
        let runs = self.sync.runs.clone();
        let fs_connected = self.fs.fs_connected;
        let fs_auth_in_progress = self.fs.fs_auth_in_progress;
        let fs_auth_pending = self.fs.fs_pending_auth.is_some();
        let sync_loading = self.sync.loading;
        let sync_running = self.sync.running;
        let worker_status = if sync_running {
            match self.sync.worker_mode {
                Some(FsWorkerMode::ImportTree) => t.import_tree,
                Some(FsWorkerMode::StubSync) => t.sync_missing,
                _ => t.start_sync,
            }
        } else {
            t.fs_inactive
        };
        let worker_badge_bg = if sync_running {
            theme.tokens.colors.bg.selected
        } else {
            theme.tokens.colors.border.default
        };
        let worker_badge_fg = if sync_running {
            theme.tokens.colors.accent.default
        } else {
            theme.tokens.colors.text.secondary
        };
        let auth_badge_bg = if fs_auth_in_progress {
            theme.tokens.colors.status.warning.opacity(0.1)
        } else if fs_auth_pending {
            theme.tokens.colors.bg.selected
        } else if fs_connected {
            theme.tokens.colors.status.success.opacity(0.1)
        } else {
            theme.tokens.colors.border.default
        };
        let auth_badge_fg = if fs_auth_in_progress {
            theme.tokens.colors.status.warning
        } else if fs_auth_pending {
            theme.tokens.colors.status.info
        } else if fs_connected {
            theme.tokens.colors.status.success
        } else {
            theme.tokens.colors.text.secondary
        };
        let auth_text = if fs_auth_in_progress {
            t.fs_connecting.to_string()
        } else if fs_auth_pending {
            t.fs_waiting_callback.to_string()
        } else if fs_connected {
            format!(
                "{}{}",
                t.fs_connected_prefix,
                self.fs.fs_username
                    .as_deref()
                    .map(|name| format!(" ({name})"))
                    .unwrap_or_default()
            )
        } else {
            t.fs_inactive.to_string()
        };
        let auth_action: gpui::AnyElement = if fs_connected {
            button(
                theme,
                t.fs_disconnect,
                ButtonVariant::Danger,
                ControlSize::Sm,
                fs_auth_in_progress,
            )
            .id("sync_fs_disconnect_btn")
            .on_click(cx.listener(|this, _, _, cx| {
                if this.fs.fs_auth_in_progress {
                    return;
                }
                if let Err(err) = this.disconnect_familysearch(cx) {
                    this.set_error(format!("desconectar familysearch: {err:#}"));
                }
                cx.notify();
            }))
            .into_any_element()
        } else {
            button(
                theme,
                if fs_auth_in_progress {
                    t.fs_connecting
                } else if fs_auth_pending {
                    t.fs_complete_callback
                } else {
                    t.fs_connect
                },
                ButtonVariant::Secondary,
                ControlSize::Sm,
                fs_auth_in_progress || fs_auth_pending || sync_running,
            )
            .id("sync_fs_connect_btn")
            .on_click(cx.listener(|this, _, _, cx| {
                if this.fs.fs_auth_in_progress
                    || this.fs.fs_pending_auth.is_some()
                    || this.sync.running
                    || this.fs.fs_connected
                {
                    return;
                }
                if let Err(err) = this.start_fs_auth(cx) {
                    this.set_error(format!("iniciar oauth familysearch: {err:#}"));
                }
                cx.notify();
            }))
            .into_any_element()
        };
        let sync_input_root = self.sync.input_root.clone();
        let sync_input_ancestors = self.sync.input_ancestors.clone();
        let sync_input_collateral = self.sync.input_collateral.clone();
        let sync_input_descendants = self.sync.input_descendants.clone();
        let progress_label = if self.sync.progress_total > 0 {
            format!(
                "{} / {}",
                self.sync.progress_completed, self.sync.progress_total
            )
        } else {
            "No active progress".to_string()
        };
        let progress_detail = if self.sync.progress_detail.trim().is_empty() {
            t.no_progress_detail.to_string()
        } else {
            self.sync.progress_detail.clone()
        };
        let progress_ratio = if self.sync.progress_total > 0 {
            (self.sync.progress_completed as f32 / self.sync.progress_total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let progress_percent = (progress_ratio * 100.0).round() as i32;

        let mut col = div()
            .id("sync-scroll")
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
                        .child(t.sync_title),
                )
                .child(
                    button(
                        theme,
                        if sync_loading {
                            t.sync_reloading
                        } else {
                            t.sync_reload
                        },
                        ButtonVariant::Secondary,
                        ControlSize::Sm,
                        sync_loading,
                    )
                    .id("sync_reload")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.sync.loading {
                            return;
                        }
                        this.sync.loaded = false;
                        this.sync.runs = Vec::new();
                        this.sync.queue_count = 0;
                        this.load_sync_if_needed(cx);
                    })),
                ),
        );

        col = col.child(
            div()
                .p_2()
                .bg(theme.tokens.colors.bg.panel_muted)
                .rounded(px(3.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .bg(auth_badge_bg)
                                .text_xs()
                                .text_color(auth_badge_fg)
                                .child(auth_text),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .bg(worker_badge_bg)
                                .text_xs()
                                .text_color(worker_badge_fg)
                                .child(worker_status),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(format!("Pending people: {queue_count}")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(format!("Missing profiles (stub): {stub_count}")),
                )
                .child(div().flex().items_center().gap_2().child(auth_action)),
        );

        if fs_connected || sync_running {
            col = col.child(
                div()
                    .p_3()
                    .bg(theme.tokens.colors.bg.panel_muted)
                    .rounded(px(3.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.worker_actions),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(
                                    theme,
                                    t.start_sync,
                                    ButtonVariant::Primary,
                                    ControlSize::Sm,
                                    !fs_connected || sync_running,
                                )
                                .id("sync_start_incremental_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.fs.fs_connected || this.sync.running {
                                            return;
                                        }
                                        if let Err(err) =
                                            this.start_sync_worker(FsWorkerMode::Sync, cx)
                                        {
                                            this.set_error(format!(
                                                "iniciar sync incremental: {err:#}"
                                            ));
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                button(
                                    theme,
                                    t.sync_missing,
                                    ButtonVariant::Subtle,
                                    ControlSize::Sm,
                                    !fs_connected || sync_running || stub_count <= 0,
                                )
                                .id("sync_start_stub_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.fs.fs_connected
                                            || this.sync.running
                                            || this.sync.stub_count <= 0
                                        {
                                            return;
                                        }
                                        if let Err(err) =
                                            this.start_sync_worker(FsWorkerMode::StubSync, cx)
                                        {
                                            this.set_error(format!(
                                                "start missing profile sync: {err:#}"
                                            ));
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                button(
                                    theme,
                                    t.stop_process,
                                    ButtonVariant::Danger,
                                    ControlSize::Sm,
                                    !sync_running,
                                )
                                .id("sync_stop_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.sync.running {
                                            return;
                                        }
                                        this.request_stop_sync_worker();
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.import_tree),
                    )
                    .child(div().w(px(280.0)).child(sync_input_root.clone()))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .w(px(88.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .child(t.ancestors),
                                    )
                                    .child(sync_input_ancestors.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .w(px(88.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .child(t.collateral),
                                    )
                                    .child(sync_input_collateral.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .w(px(88.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .child(t.descendants),
                                    )
                                    .child(sync_input_descendants.clone()),
                            ),
                    )
                    .child(
                        div().flex().child(
                            button(
                                theme,
                                t.import_tree_btn,
                                ButtonVariant::Primary,
                                ControlSize::Sm,
                                !fs_connected || sync_running,
                            )
                            .id("sync_start_import_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.fs.fs_connected || this.sync.running {
                                    return;
                                }
                                if let Err(err) = this.start_sync_worker(FsWorkerMode::ImportTree, cx) {
                                    this.set_error(format!("start import: {err:#}"));
                                }
                                cx.notify();
                            })),
                        ),
                    ),
            );
        } // end if fs_connected || sync_running

        if sync_running || self.sync.progress_total > 0 {
            col = col.child(
                div()
                    .p_2()
                    .bg(theme.tokens.colors.bg.panel_muted)
                    .rounded(px(3.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Progreso: {progress_label} ({progress_percent}%)")),
                    )
                    .child(
                        div()
                            .w(px(320.0))
                            .h(px(8.0))
                            .bg(theme.tokens.colors.text.inverse)
                            .child(div().h_full().w(px(320.0 * progress_ratio)).bg(
                                if sync_running {
                                    theme.tokens.colors.accent.default
                                } else {
                                    theme.tokens.colors.text.muted
                                },
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(progress_detail),
                    ),
            );
        }

        // -- Log panel - Zed pattern (miniprofiler_ui) ------------------------------
        // index 0 = first item = top; newest entries are appended at the bottom.
        // autoscroll: when enabled, each frame scrolls to the end.
        // on_scroll_wheel desactiva autoscroll para que el usuario pueda revisar.
        let log_count = self.sync.log.len();
        let entries: std::sync::Arc<Vec<crate::gui::SyncLogEntry>> =
            std::sync::Arc::new(self.sync.log.iter().take(500).cloned().collect());
        let entry_count = entries.len();
        let theme_clone = theme.clone();

        // Same as Zed: if autoscroll is enabled, go to the end on each render.
        if self.sync.log_autoscroll {
            self.sync_log_scroll_handle
                .scroll_to_item(usize::MAX, gpui::ScrollStrategy::Bottom);
        }

        let log_list = uniform_list(
            "sync_log_list",
            entry_count,
            move |range, _window, _cx| {
                let theme = &theme_clone;
                range
                    .map(|i| {
                        let entry = &entries[i];
                        let text_color = if entry.summary.contains("Error")
                            || entry.summary.contains("error")
                            || entry.summary.contains("⚠")
                            || entry.summary.contains("ADVERTENCIA")
                        {
                            theme.tokens.colors.status.error
                        } else if entry.summary.contains("✓")
                            || entry.summary.contains("imported")
                            || entry.summary.contains("completed")
                            || entry.summary.contains("confirmada")
                        {
                            theme.tokens.colors.status.success
                        } else if entry.summary.contains("Discovering")
                            || entry.summary.contains("Downloading")
                            || entry.summary.contains("Preparando")
                        {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.text.secondary
                        };
                        div()
                            .px_2()
                            .py_0p5()
                            .text_size(theme.text_xs())
                            .font_family(theme.tokens.typography.family.mono)
                            .text_color(text_color)
                            .child(format!("[{:>4}] {}", entry.id, entry.summary))
                    })
                    .collect()
            },
        )
        .track_scroll(self.sync_log_scroll_handle.clone())
        // Igual que Zed: scroll del usuario desactiva autoscroll
        .on_scroll_wheel(cx.listener(|this, _ev, _window, cx| {
            this.sync.log_autoscroll = false;
            cx.notify();
        }))
        .flex_grow()
        .min_h(px(120.0))
        .h(px(360.0));

        col = col.child(
            div()
                .p_2()
                .bg(theme.tokens.colors.bg.panel_muted)
                .rounded(px(3.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_size(theme.text_sm())
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(t.import_log),
                        )
                        .child(
                            div()
                                .text_size(theme.text_xs())
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(format!("{log_count} entries")),
                        ),
                )
                .child(log_list),
        );
        if sync_loading {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.loading_sync),
            );
        }

        if runs.is_empty() && !sync_loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.no_sync_runs),
            );
        } else {
            let mut run_list = div()
                .id("sync-list")
                .flex()
                .flex_col()
                .gap_1()
                .overflow_scroll()
                .scrollbar_width(gpui::px(8.0))
                .max_h(px(280.0));

            for run in &runs {
                let finished = run.finished_at.clone().unwrap_or_else(|| "—".to_string());
                let status_color = if run.status == "done" || run.status == "completed" {
                    theme.tokens.colors.status.success
                } else if run.status.contains("error") || run.status.contains("fail") {
                    theme.tokens.colors.status.error
                } else {
                    theme.tokens.colors.text.secondary
                };
                run_list = run_list.child(
                    div()
                        .p_2()
                        .bg(theme.tokens.colors.bg.panel_muted)
                        .rounded(px(3.0))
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
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(format!("#{}", run.id)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.primary)
                                        .child(run.started_at.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(status_color)
                                        .child(run.status.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(format!("{} items", run.count)),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(format!("Fin: {finished}")),
                        ),
                );
            }
            col = col.child(run_list);
        }

        col
    }
}
