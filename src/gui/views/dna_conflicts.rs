//! Sub-tab "Conflictos" dentro de Tab 6 Análisis (Fase 5).
//!
//! Muestra los conflictos Árbol–ADN detectados agrupados por severidad.
//! El usuario puede reconocer o aplazar cada conflicto.

use gpui::{Context, FontWeight, IntoElement, div, prelude::*, px};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;
use familybook::dna::conflict_detector::{ConflictSeverity, ConflictType, DnaConflict};

impl GpuiRoot {
    pub(crate) fn render_dna_conflicts(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        let c_border = theme.tokens.colors.border.default;
        let c_border_muted = theme.tokens.colors.border.muted;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_app = theme.tokens.colors.bg.app;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_primary = theme.tokens.colors.text.primary;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_error = theme.tokens.colors.status.error;
        let c_warning = theme.tokens.colors.status.warning;
        let c_success = theme.tokens.colors.status.success;

        let loading = self.dna.conflicts_ui.loading;
        let loaded = self.dna.conflicts_ui.loaded;
        let filter = self.dna.conflicts_ui.filter.clone();
        let conflicts = self.dna.conflicts_ui.conflicts.clone();
        let selected = self.dna.conflicts_ui.selected;
        let pid = self.dna.person_id.clone().unwrap_or_default();

        // ── filter bar ───────────────────────────────────────────────────────
        let filters: &[(&str, &str)] = &[
            ("active", t.dna_conflicts_filter_active),
            ("acknowledged", t.dna_conflicts_filter_ack),
            ("deferred", t.dna_conflicts_filter_deferred),
            ("all", t.dna_conflicts_filter_all),
        ];

        let mut filter_row = div()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(c_border)
            .bg(c_panel)
            .flex()
            .flex_row()
            .items_center()
            .gap_2();

        // Run button
        let run_label = if loading {
            t.dna_conflicts_loading
        } else {
            t.dna_conflicts_run
        };
        let pid_run = pid.clone();
        filter_row = filter_row.child(
            div()
                .id("conflicts_run_btn")
                .px_2()
                .py_1()
                .rounded(theme.corner(4.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .bg(c_accent)
                .text_color(c_inv)
                .when(loading, |d| d.opacity(0.55))
                .child(run_label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.dna.conflicts_ui.loading {
                        this.handle_message(
                            DnaMsg::RunConflictDetection {
                                person_id: pid_run.clone(),
                            },
                            cx,
                        );
                    }
                })),
        );

        // Filter tabs
        for (idx_f, (key, label)) in filters.iter().enumerate() {
            let active = filter == *key;
            let key_owned = key.to_string();
            filter_row = filter_row.child(
                div()
                    .id(("conflicts_filter", idx_f))
                    .px_2()
                    .py_1()
                    .rounded(theme.corner(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(active, |d| {
                        d.border_1().border_color(c_accent).text_color(c_accent)
                    })
                    .when(!active, |d| {
                        d.text_color(c_muted).hover(move |h| h.bg(c_hover))
                    })
                    .child(*label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dna.conflicts_ui.filter = key_owned.clone();
                        this.dna.conflicts_ui.selected = None;
                        cx.notify();
                    })),
            );
        }

        // ── Active conflict count badge (right-aligned) ──────────────────────
        let active_count = conflicts.iter().filter(|c| c.status == "active").count();
        if active_count > 0 {
            filter_row = filter_row.child(div().flex_grow()).child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded(theme.corner(10.0))
                    .bg(c_error)
                    .text_color(c_inv)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{} {}", active_count, t.dna_conflicts_badge)),
            );
        }

        // ── Body ─────────────────────────────────────────────────────────────
        let visible: Vec<&DnaConflict> = conflicts
            .iter()
            .filter(|c| filter == "all" || c.status == filter)
            .collect();

        // Empty / not-loaded state
        if !loaded && !loading {
            let pid_init = pid.clone();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_app)
                .child(filter_row)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_muted)
                                .child(t.dna_conflicts_run),
                        )
                        .child(
                            div()
                                .id("conflicts_run_empty")
                                .px_3()
                                .py_1p5()
                                .rounded(theme.corner(4.0))
                                .bg(c_accent)
                                .text_color(c_inv)
                                .text_sm()
                                .cursor_pointer()
                                .child(t.dna_conflicts_run)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        DnaMsg::RunConflictDetection {
                                            person_id: pid_init.clone(),
                                        },
                                        cx,
                                    );
                                })),
                        ),
                )
                .into_any_element();
        }

        if loading {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_app)
                .child(filter_row)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_muted)
                                .child(t.dna_conflicts_loading),
                        ),
                )
                .into_any_element();
        }

        if visible.is_empty() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_app)
                .child(filter_row)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_muted)
                                .child(t.dna_conflicts_empty),
                        ),
                )
                .into_any_element();
        }

        // ── Split: list (left) + detail (right) ──────────────────────────────
        let selected_conflict = selected.and_then(|i| visible.get(i).copied().cloned());

        // Left: list
        let mut list = div()
            .w(px(340.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c_border)
            .overflow_hidden();

        let mut scroll_inner = div().flex().flex_col();
        for (i, conflict) in visible.iter().enumerate() {
            let is_selected = selected == Some(i);
            let sev_color = severity_color(&conflict.severity, c_error, c_warning, c_dim);
            let idx = i;
            let row = div()
                .id(("conflict_row", i))
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(c_border_muted)
                .cursor_pointer()
                .when(is_selected, |d| d.bg(c_hover))
                .when(!is_selected, |d| d.hover(move |h| h.bg(c_hover)))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    // Row 1: severity badge + type label
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded(theme.corner(3.0))
                                .bg(sev_color)
                                .text_color(c_inv)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .child(severity_label(&conflict.severity, t)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(conflict_type_label(&conflict.conflict_type, t)),
                        ),
                )
                .child(
                    // Row 2: match name
                    div()
                        .text_sm()
                        .text_color(c_primary)
                        .child(conflict.match_name.clone()),
                )
                .child(
                    // Row 3: status chip
                    div()
                        .text_xs()
                        .text_color(status_color(&conflict.status, c_success, c_muted, c_dim))
                        .child(conflict.status.clone()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dna.conflicts_ui.selected = Some(idx);
                    cx.notify();
                }));
            scroll_inner = scroll_inner.child(row);
        }

        list = list.child(
            div()
                .id("conflicts_scroll")
                .flex_grow()
                .overflow_scroll()
                .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                .child(scroll_inner),
        );

        // Right: detail panel
        let detail = if let Some(ref c) = selected_conflict {
            let cid = c.id;
            let status = c.status.clone();
            let sev_color = severity_color(&c.severity, c_error, c_warning, c_dim);

            let action_btn = |id: &'static str,
                              label: &'static str,
                              new_status: &'static str,
                              bg: gpui::Hsla,
                              fg: gpui::Hsla| {
                div()
                    .id(id)
                    .px_2()
                    .py_1()
                    .rounded(theme.corner(4.0))
                    .text_xs()
                    .cursor_pointer()
                    .bg(bg)
                    .text_color(fg)
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            DnaMsg::SetConflictStatus {
                                conflict_id: cid,
                                status: new_status.to_string(),
                            },
                            cx,
                        );
                    }))
            };

            let actions = div()
                .flex()
                .flex_row()
                .gap_2()
                .when(status != "acknowledged", |d| {
                    d.child(action_btn(
                        "conflicts_ack",
                        t.dna_conflicts_acknowledge,
                        "acknowledged",
                        c_success,
                        c_inv,
                    ))
                })
                .when(status != "deferred", |d| {
                    d.child(action_btn(
                        "conflicts_defer",
                        t.dna_conflicts_defer,
                        "deferred",
                        c_warning,
                        c_inv,
                    ))
                })
                .when(status != "active", |d| {
                    d.child(action_btn(
                        "conflicts_reopen",
                        t.dna_conflicts_reopen,
                        "active",
                        c_border,
                        c_primary,
                    ))
                });

            div()
                .flex_grow()
                .h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .bg(c_app)
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(c_border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(theme.corner(3.0))
                                        .bg(sev_color)
                                        .text_color(c_inv)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(severity_label(&c.severity, t)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_muted)
                                        .child(conflict_type_label(&c.conflict_type, t)),
                                ),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c_primary)
                                .child(c.match_name.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_grow()
                        .id("conflicts_detail_scroll")
                        .overflow_scroll()
                        .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_primary)
                                .child(c.description.clone()),
                        )
                        .child(actions),
                )
        } else {
            div()
                .flex_grow()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dim)
                        .child("← Selecciona un conflicto para ver el detalle"),
                )
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_app)
            .child(filter_row)
            .child(
                div()
                    .flex_grow()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(list)
                    .child(detail),
            )
            .into_any_element()
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn severity_color(
    sev: &ConflictSeverity,
    c_error: gpui::Hsla,
    c_warning: gpui::Hsla,
    c_dim: gpui::Hsla,
) -> gpui::Hsla {
    match sev {
        ConflictSeverity::High => c_error,
        ConflictSeverity::Medium => c_warning,
        ConflictSeverity::Low => c_dim,
    }
}

fn severity_label<'a>(sev: &ConflictSeverity, t: &'a crate::gui::i18n::Translations) -> &'a str {
    match sev {
        ConflictSeverity::High => t.dna_conflicts_severity_high,
        ConflictSeverity::Medium => t.dna_conflicts_severity_medium,
        ConflictSeverity::Low => t.dna_conflicts_severity_low,
    }
}

fn conflict_type_label<'a>(ct: &ConflictType, t: &'a crate::gui::i18n::Translations) -> &'a str {
    match ct {
        ConflictType::CmOutOfRange => t.dna_conflicts_type_cm,
        ConflictType::LinkedMatchCmMismatch => t.dna_conflicts_type_link,
        ConflictType::ClusterBranchConflict => t.dna_conflicts_type_cluster,
    }
}

fn status_color(
    status: &str,
    c_success: gpui::Hsla,
    c_muted: gpui::Hsla,
    c_dim: gpui::Hsla,
) -> gpui::Hsla {
    match status {
        "acknowledged" => c_success,
        "deferred" => c_muted,
        _ => c_dim,
    }
}
