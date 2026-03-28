use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{FsWorkerMode, GpuiRoot};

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
        let queue_count = self.sync_queue_count;
        let stub_count = self.sync_stub_count;
        let runs = self.sync_runs.clone();
        let fs_connected = self.fs_connected;
        let fs_auth_in_progress = self.fs_auth_in_progress;
        let fs_auth_pending = self.fs_pending_auth.is_some();
        let sync_loading = self.sync_loading;
        let sync_running = self.sync_running;
        let worker_status = if sync_running {
            match self.sync_worker_mode {
                Some(FsWorkerMode::ImportTree) => "Importando arbol",
                Some(FsWorkerMode::StubSync) => "Sync de faltantes",
                _ => "Sincronizando incremental",
            }
        } else {
            "Inactivo"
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
            "Conectando...".to_string()
        } else if fs_auth_pending {
            "Esperando callback manual".to_string()
        } else if fs_connected {
            format!(
                "Conectado{}",
                self.fs_username
                    .as_deref()
                    .map(|name| format!(" ({name})"))
                    .unwrap_or_default()
            )
        } else {
            "Inactivo".to_string()
        };
        let auth_action: gpui::AnyElement = if fs_connected {
            button(
                theme,
                "Desconectar",
                ButtonVariant::Danger,
                ControlSize::Sm,
                fs_auth_in_progress,
            )
            .id("sync_fs_disconnect_btn")
            .on_click(cx.listener(|this, _, _, cx| {
                if this.fs_auth_in_progress {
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
                    "Conectando..."
                } else if fs_auth_pending {
                    "Completa el callback en Ajustes"
                } else {
                    "Conectar con FamilySearch"
                },
                ButtonVariant::Secondary,
                ControlSize::Sm,
                fs_auth_in_progress || fs_auth_pending || sync_running,
            )
            .id("sync_fs_connect_btn")
            .on_click(cx.listener(|this, _, _, cx| {
                if this.fs_auth_in_progress
                    || this.fs_pending_auth.is_some()
                    || this.sync_running
                    || this.fs_connected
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
        let sync_input_root = self.sync_input_root.clone();
        let sync_input_ancestors = self.sync_input_ancestors.clone();
        let sync_input_collateral = self.sync_input_collateral.clone();
        let sync_input_descendants = self.sync_input_descendants.clone();
        let progress_label = if self.sync_progress_total > 0 {
            format!(
                "{} / {}",
                self.sync_progress_completed, self.sync_progress_total
            )
        } else {
            "Sin progreso activo".to_string()
        };
        let progress_detail = if self.sync_progress_detail.trim().is_empty() {
            "Sin detalle de progreso.".to_string()
        } else {
            self.sync_progress_detail.clone()
        };
        let progress_ratio = if self.sync_progress_total > 0 {
            (self.sync_progress_completed as f32 / self.sync_progress_total as f32).clamp(0.0, 1.0)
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
            .scrollbar_width(gpui::px(12.0))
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
                        .child("Sincronizacion"),
                )
                .child(
                    button(
                        theme,
                        if sync_loading {
                            "Recargando..."
                        } else {
                            "Recargar"
                        },
                        ButtonVariant::Secondary,
                        ControlSize::Sm,
                        sync_loading,
                    )
                    .id("sync_reload")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.sync_loading {
                            return;
                        }
                        this.sync_loaded = false;
                        this.sync_runs = Vec::new();
                        this.sync_queue_count = 0;
                        this.load_sync_if_needed(cx);
                    })),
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
                        .child(format!("Personas pendientes: {queue_count}")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(format!("Perfiles faltantes (stub): {stub_count}")),
                )
                .child(div().flex().items_center().gap_2().child(auth_action)),
        );

        if fs_connected || sync_running {
            col = col.child(
                div()
                    .p_3()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child("Acciones de worker"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(
                                    theme,
                                    "↺ Iniciar sincronización",
                                    ButtonVariant::Primary,
                                    ControlSize::Sm,
                                    !fs_connected || sync_running,
                                )
                                .id("sync_start_incremental_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.fs_connected || this.sync_running {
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
                                    "Sincronizar perfiles faltantes",
                                    ButtonVariant::Subtle,
                                    ControlSize::Sm,
                                    !fs_connected || sync_running || stub_count <= 0,
                                )
                                .id("sync_start_stub_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.fs_connected
                                            || this.sync_running
                                            || this.sync_stub_count <= 0
                                        {
                                            return;
                                        }
                                        if let Err(err) =
                                            this.start_sync_worker(FsWorkerMode::StubSync, cx)
                                        {
                                            this.set_error(format!(
                                                "iniciar sync perfiles faltantes: {err:#}"
                                            ));
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                button(
                                    theme,
                                    "Detener proceso",
                                    ButtonVariant::Danger,
                                    ControlSize::Sm,
                                    !sync_running,
                                )
                                .id("sync_stop_btn")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if !this.sync_running {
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
                            .child("Importar árbol desde raíz (FamilySearch)"),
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
                                            .child("Ancestros"),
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
                                            .child("Laterales"),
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
                                            .child("Descendientes"),
                                    )
                                    .child(sync_input_descendants.clone()),
                            ),
                    )
                    .child(
                        button(
                            theme,
                            "↓ Importar árbol desde raíz",
                            ButtonVariant::Primary,
                            ControlSize::Sm,
                            !fs_connected || sync_running,
                        )
                        .id("sync_start_import_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.fs_connected || this.sync_running {
                                return;
                            }
                            if let Err(err) = this.start_sync_worker(FsWorkerMode::ImportTree, cx) {
                                this.set_error(format!("iniciar importacion: {err:#}"));
                            }
                            cx.notify();
                        })),
                    ),
            );
        } // end if fs_connected || sync_running

        col =
            col.child(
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

        let log_count = self.sync_log.len();
        let page_rows: usize = 14;
        const LOG_VIEWPORT_HEIGHT: f32 = 400.0;
        const LOG_SCROLL_COL_WIDTH: f32 = 6.0;
        const LOG_SCROLL_TRACK_HEIGHT: f32 = LOG_VIEWPORT_HEIGHT;

        let entries: Vec<&crate::gui::SyncLogEntry> =
            self.sync_log.iter().rev().take(500).collect();
        let max_offset = entries.len().saturating_sub(page_rows);
        if max_offset == 0 {
            self.sync_log_thumb_dragging = false;
            self.sync_log_offset = 0;
        }
        let log_offset = self.sync_log_offset.min(max_offset);
        let thumb_ratio = if entries.is_empty() {
            1.0
        } else {
            (page_rows as f32 / entries.len() as f32).clamp(0.18, 1.0)
        };
        let thumb_height =
            (LOG_SCROLL_TRACK_HEIGHT * thumb_ratio).clamp(25.0, LOG_SCROLL_TRACK_HEIGHT);
        let thumb_travel = (LOG_SCROLL_TRACK_HEIGHT - thumb_height).max(0.0);
        let thumb_top = if max_offset > 0 {
            thumb_travel * (log_offset as f32 / max_offset as f32)
        } else {
            0.0
        };
        let scroll_alpha = if self.sync_log_thumb_dragging {
            1.0
        } else {
            self.sync_log_scroll_alpha
        }
        .clamp(0.0, 1.0);

        let mut log_list = div()
            .id("sync_log_list")
            .flex()
            .flex_col()
            .min_h(px(120.0))
            .h(px(LOG_VIEWPORT_HEIGHT))
            .bg(theme.tokens.colors.text.inverse)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .p_1()
            .overflow_hidden()
            .w_full();

        if entries.is_empty() {
            log_list = log_list.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .p_2()
                    .child("No hay eventos aun."),
            );
        } else {
            for entry in entries.iter().skip(log_offset).take(page_rows) {
                let text_color = if entry.summary.contains("Error")
                    || entry.summary.contains("error")
                    || entry.summary.contains("⚠")
                    || entry.summary.contains("ADVERTENCIA")
                {
                    theme.tokens.colors.status.error
                } else if entry.summary.contains("✓")
                    || entry.summary.contains("importada")
                    || entry.summary.contains("completada")
                    || entry.summary.contains("confirmada")
                {
                    theme.tokens.colors.status.success
                } else if entry.summary.contains("Descubriendo")
                    || entry.summary.contains("Descargando")
                    || entry.summary.contains("Preparando")
                {
                    theme.tokens.colors.accent.default
                } else {
                    theme.tokens.colors.text.secondary
                };

                log_list = log_list.child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .text_xs()
                        .text_color(text_color)
                        .child(format!("[{:>4}] {}", entry.id, entry.summary)),
                );
            }
        }

        let log_scroll_shell = div()
            .flex()
            .w_full()
            .gap_1()
            .child(log_list.flex_grow())
            .child(
                div()
                    .id("sync_log_scroll")
                    .w(px(LOG_SCROLL_COL_WIDTH))
                    .h(px(LOG_VIEWPORT_HEIGHT))
                    .on_mouse_move(cx.listener(
                        move |this, ev: &gpui::MouseMoveEvent, window, cx| {
                            this.reveal_sync_log_scrollbar(cx);
                            if !this.sync_log_thumb_dragging
                                || ev.pressed_button != Some(gpui::MouseButton::Left)
                                || max_offset == 0
                                || thumb_travel <= f32::EPSILON
                            {
                                return;
                            }

                            let bounds = this.sync_log_track_handle.bounds();
                            if bounds.size.height <= px(0.0) {
                                return;
                            }

                            let local_y = f32::from(ev.position.y - bounds.origin.y)
                                .clamp(0.0, LOG_SCROLL_TRACK_HEIGHT);
                            let target_top = (local_y - this.sync_log_thumb_drag_grab_y)
                                .clamp(0.0, thumb_travel);
                            let next = ((target_top / thumb_travel) * max_offset as f32)
                                .round()
                                .clamp(0.0, max_offset as f32)
                                as usize;

                            if next != this.sync_log_offset {
                                this.sync_log_offset = next;
                                cx.notify();
                            }
                            window.prevent_default();
                        },
                    ))
                    .on_mouse_up(
                        gpui::MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if this.sync_log_thumb_dragging {
                                this.sync_log_thumb_dragging = false;
                                cx.notify();
                            }
                        }),
                    )
                    .child(
                        div()
                            .id("sync_log_scroll_track")
                            .track_scroll(&self.sync_log_track_handle)
                            .h(px(LOG_SCROLL_TRACK_HEIGHT))
                            .w(px(LOG_SCROLL_COL_WIDTH))
                            .bg(theme
                                .tokens
                                .colors
                                .bg
                                .panel_muted
                                .opacity((0.08 + 0.22 * scroll_alpha).clamp(0.0, 1.0)))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                                    this.reveal_sync_log_scrollbar(cx);
                                    if max_offset == 0 {
                                        return;
                                    }

                                    let bounds = this.sync_log_track_handle.bounds();
                                    if bounds.size.height <= px(0.0) {
                                        return;
                                    }

                                    let local_y = f32::from(ev.position.y - bounds.origin.y)
                                        .clamp(0.0, LOG_SCROLL_TRACK_HEIGHT);
                                    let current_offset = this.sync_log_offset.min(max_offset);
                                    let current_top = if max_offset > 0 {
                                        thumb_travel * (current_offset as f32 / max_offset as f32)
                                    } else {
                                        0.0
                                    };
                                    let current_bottom = current_top + thumb_height;

                                    if local_y >= current_top && local_y <= current_bottom {
                                        this.sync_log_thumb_dragging = true;
                                        this.sync_log_thumb_drag_grab_y =
                                            (local_y - current_top).clamp(0.0, thumb_height);
                                        window.prevent_default();
                                        cx.notify();
                                        return;
                                    }

                                    // Zed-like track click: center thumb around click position.
                                    let target_top =
                                        (local_y - thumb_height / 2.0).clamp(0.0, thumb_travel);
                                    let next = if thumb_travel > f32::EPSILON {
                                        ((target_top / thumb_travel) * max_offset as f32)
                                            .round()
                                            .clamp(0.0, max_offset as f32)
                                            as usize
                                    } else {
                                        0
                                    };

                                    this.sync_log_thumb_dragging = false;
                                    if next != this.sync_log_offset {
                                        this.sync_log_offset = next;
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(
                                div()
                                    .id("sync_log_scroll_thumb")
                                    .mt(px(thumb_top))
                                    .w(px(LOG_SCROLL_COL_WIDTH))
                                    .h(px(thumb_height))
                                    .bg(theme
                                        .tokens
                                        .colors
                                        .tech
                                        .scrollbar_thumb
                                        .opacity(scroll_alpha))
                                    .rounded_sm(),
                            ),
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
                .on_mouse_move(
                    cx.listener(move |this, ev: &gpui::MouseMoveEvent, window, cx| {
                        this.reveal_sync_log_scrollbar(cx);
                        if !this.sync_log_thumb_dragging
                            || ev.pressed_button != Some(gpui::MouseButton::Left)
                            || max_offset == 0
                            || thumb_travel <= f32::EPSILON
                        {
                            return;
                        }

                        let bounds = this.sync_log_track_handle.bounds();
                        if bounds.size.height <= px(0.0) {
                            return;
                        }

                        let local_y = f32::from(ev.position.y - bounds.origin.y)
                            .clamp(0.0, LOG_SCROLL_TRACK_HEIGHT);
                        let target_top =
                            (local_y - this.sync_log_thumb_drag_grab_y).clamp(0.0, thumb_travel);
                        let next = ((target_top / thumb_travel) * max_offset as f32)
                            .round()
                            .clamp(0.0, max_offset as f32)
                            as usize;

                        if next != this.sync_log_offset {
                            this.sync_log_offset = next;
                            cx.notify();
                        }
                        window.prevent_default();
                    }),
                )
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.sync_log_thumb_dragging {
                            this.sync_log_thumb_dragging = false;
                            cx.notify();
                        }
                    }),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child("Log de importación"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(format!("{} entradas", log_count)),
                        ),
                )
                .child(log_scroll_shell),
        );
        if sync_loading {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("Cargando estado de sincronización..."),
            );
        }

        if runs.is_empty() && !sync_loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No hay ejecuciones de sincronización registradas."),
            );
        } else {
            let mut run_list = div()
                .id("sync-list")
                .flex()
                .flex_col()
                .gap_1()
                .overflow_scroll()
                .scrollbar_width(gpui::px(12.0))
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
