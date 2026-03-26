use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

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
            rgb(0x1F3A5E)
        } else {
            rgb(0x3E4451)
        };
        let worker_badge_fg = if sync_running {
            rgb(0x61AFEF)
        } else {
            rgb(0xA9B6CC)
        };
        let auth_badge_bg = if fs_auth_in_progress {
            rgb(0x2C2B20)
        } else if fs_auth_pending {
            rgb(0x233041)
        } else if fs_connected {
            rgb(0x1F3A2B)
        } else {
            rgb(0x3E4451)
        };
        let auth_badge_fg = if fs_auth_in_progress {
            rgb(0xE5C07B)
        } else if fs_auth_pending {
            rgb(0x7CC6FF)
        } else if fs_connected {
            rgb(0x98C379)
        } else {
            rgb(0xA9B6CC)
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
            div()
                .id("sync_fs_disconnect_btn")
                .px_3()
                .py_1()
                .border_1()
                .border_color(rgb(0xFCA5A5))
                .bg(rgb(0x2C1E22))
                .text_color(rgb(0xF28B98))
                .text_sm()
                .cursor_pointer()
                .hover(|h| h.bg(rgb(0x4A252E)))
                .child("Desconectar")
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
            div()
                .id("sync_fs_connect_btn")
                .px_3()
                .py_1()
                .border_1()
                .border_color(rgb(0x3E4451))
                .bg(rgb(0x21252B))
                .text_color(rgb(0xABB2BF))
                .text_sm()
                .cursor_pointer()
                .hover(|h| h.bg(rgb(0x2C313C)))
                .when(
                    fs_auth_in_progress || fs_auth_pending || sync_running,
                    |d| d.text_color(rgb(0x5C6370)),
                )
                .child(if fs_auth_in_progress {
                    "Conectando..."
                } else if fs_auth_pending {
                    "Completa el callback en Ajustes"
                } else {
                    "Conectar con FamilySearch"
                })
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
            .bg(rgb(0x282C34))
            .overflow_scroll()
            .scrollbar_width(px(12.0))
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
                        .child("Sincronizacion"),
                )
                .child(
                    div()
                        .id("sync_reload")
                        .px_3()
                        .py_1()
                        .border_1()
                        .border_color(rgb(0x3E4451))
                        .bg(rgb(0x21252B))
                        .text_sm()
                        .cursor_pointer()
                        .hover(|h| h.bg(rgb(0x2C313C)))
                        .when(sync_loading, |d| {
                            d.bg(rgb(0x3E4451)).text_color(rgb(0x5C6370))
                        })
                        .child(if sync_loading {
                            "Recargando..."
                        } else {
                            "Recargar"
                        })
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
                .bg(rgb(0x21252B))
                .border_1()
                .border_color(rgb(0x3E4451))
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
                        .text_color(rgb(0x9DA5B4))
                        .child(format!("Personas pendientes: {queue_count}")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x828997))
                        .child(format!("Perfiles faltantes (stub): {stub_count}")),
                )
                .child(div().flex().items_center().gap_2().child(auth_action)),
        );

        if fs_connected || sync_running {
            col = col.child(
                div()
                    .p_3()
                    .bg(rgb(0x21252B))
                    .border_1()
                    .border_color(rgb(0x3E4451))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x9DA5B4))
                            .child("Acciones de worker"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("sync_start_incremental_btn")
                                    .px_3()
                                    .py_1()
                                    .bg(rgb(0x61AFEF))
                                    .text_color(rgb(0x1D2126))
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(|h| h.bg(rgb(0x529AD7)))
                                    .when(!fs_connected || sync_running, |d| {
                                        d.bg(rgb(0x5C6370)).text_color(rgb(0x3E4451))
                                    })
                                    .child("\u{21BA} Iniciar sincronización")
                                    .on_click(cx.listener(|this, _, _, cx| {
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
                                    })),
                            )
                            .child(
                                div()
                                    .id("sync_start_stub_btn")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(rgb(0xE5C07B))
                                    .bg(rgb(0x2C2B20))
                                    .text_color(rgb(0xE5C07B))
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(|h| h.bg(rgb(0x3A3628)))
                                    .when(!fs_connected || sync_running || stub_count <= 0, |d| {
                                        d.border_color(rgb(0x3E4451))
                                            .bg(rgb(0x282C34))
                                            .text_color(rgb(0x5C6370))
                                    })
                                    .child("Sincronizar perfiles faltantes")
                                    .on_click(cx.listener(|this, _, _, cx| {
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
                                    })),
                            )
                            .child(
                                div()
                                    .id("sync_stop_btn")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(rgb(0xFCA5A5))
                                    .bg(rgb(0x2C1E22))
                                    .text_color(rgb(0xF28B98))
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(|h| h.bg(rgb(0x4A252E)))
                                    .when(!sync_running, |d| {
                                        d.border_color(rgb(0x3E4451))
                                            .bg(rgb(0x282C34))
                                            .text_color(rgb(0x5C6370))
                                    })
                                    .child("Detener proceso")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.sync_running {
                                            return;
                                        }
                                        this.request_stop_sync_worker();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x828997))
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
                                            .text_color(rgb(0x828997))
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
                                            .text_color(rgb(0x828997))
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
                                            .text_color(rgb(0x828997))
                                            .child("Descendientes"),
                                    )
                                    .child(sync_input_descendants.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("sync_start_import_btn")
                            .px_3()
                            .py_1()
                            .bg(rgb(0x98C379))
                            .text_color(rgb(0x1D2126))
                            .text_sm()
                            .cursor_pointer()
                            .hover(|h| h.bg(rgb(0x7EB866)))
                            .when(!fs_connected || sync_running, |d| {
                                d.bg(rgb(0x5C6370)).text_color(rgb(0x3E4451))
                            })
                            .child("\u{2193} Importar árbol desde raíz")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.fs_connected || this.sync_running {
                                    return;
                                }
                                if let Err(err) =
                                    this.start_sync_worker(FsWorkerMode::ImportTree, cx)
                                {
                                    this.set_error(format!("iniciar importacion: {err:#}"));
                                }
                                cx.notify();
                            })),
                    ),
            );
        } // end if fs_connected || sync_running

        col = col.child(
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
                        .text_xs()
                        .text_color(rgb(0x828997))
                        .child(format!("Progreso: {progress_label} ({progress_percent}%)")),
                )
                .child(
                    div().w(px(320.0)).h(px(8.0)).bg(rgb(0x1D2126)).child(
                        div()
                            .h_full()
                            .w(px(320.0 * progress_ratio))
                            .bg(if sync_running {
                                rgb(0x61AFEF)
                            } else {
                                rgb(0x5C6370)
                            }),
                    ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x9DA5B4))
                        .child(progress_detail),
                ),
        );

        let log_count = self.sync_log.len();
        let mut log_list = div()
            .id("sync_log_list")
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .scrollbar_width(px(12.0))
            .min_h(px(120.0))
            .max_h(px(400.0))
            .bg(rgb(0x1D2126))
            .border_1()
            .border_color(rgb(0x3E4451))
            .p_1()
            .w_full();
        if self.sync_log.is_empty() {
            log_list = log_list.child(
                div()
                    .text_xs()
                    .text_color(rgb(0x5C6370))
                    .p_2()
                    .child("No hay eventos aun."),
            );
        } else {
            for entry in self.sync_log.iter().rev().take(500) {
                let text_color = if entry.summary.contains("Error")
                    || entry.summary.contains("error")
                    || entry.summary.contains("⚠")
                    || entry.summary.contains("ADVERTENCIA")
                {
                    rgb(0xE06C75)
                } else if entry.summary.contains("✓")
                    || entry.summary.contains("importada")
                    || entry.summary.contains("completada")
                    || entry.summary.contains("confirmada")
                {
                    rgb(0x98C379)
                } else if entry.summary.contains("Descubriendo")
                    || entry.summary.contains("Descargando")
                    || entry.summary.contains("Preparando")
                {
                    rgb(0x61AFEF)
                } else {
                    rgb(0xA9B6CC)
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
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(0x9DA5B4))
                                .child("Log de importación"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x5C6370))
                                .child(format!("{} entradas", log_count)),
                        ),
                )
                .child(log_list),
        );

        if sync_loading {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(rgb(0x5C6370))
                    .child("Cargando estado de sincronización..."),
            );
        }

        if runs.is_empty() && !sync_loading {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(0x5C6370))
                    .child("No hay ejecuciones de sincronización registradas."),
            );
        } else {
            let mut run_list = div()
                .id("sync-list")
                .flex()
                .flex_col()
                .gap_1()
                .overflow_scroll()
                .scrollbar_width(px(12.0))
                .max_h(px(280.0));

            for run in &runs {
                let finished = run.finished_at.clone().unwrap_or_else(|| "—".to_string());
                let status_color = if run.status == "done" || run.status == "completed" {
                    rgb(0x98C379)
                } else if run.status.contains("error") || run.status.contains("fail") {
                    rgb(0xE06C75)
                } else {
                    rgb(0x9DA5B4)
                };
                run_list = run_list.child(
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
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x828997))
                                        .child(format!("#{}", run.id)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0xABB2BF))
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
                                        .text_color(rgb(0x828997))
                                        .child(format!("{} items", run.count)),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x5C6370))
                                .child(format!("Fin: {finished}")),
                        ),
                );
            }
            col = col.child(run_list);
        }

        col
    }
}
