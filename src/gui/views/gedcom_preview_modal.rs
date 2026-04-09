use gpui::{ElementId, div, prelude::*, px, rgb};

use crate::gui::theme::AppTheme;
use crate::gui::{GedcomPendingImport, GpuiRoot};
use familybook::gedcom::importer::{ConflictResolution, GedcomConflict};

impl GpuiRoot {
    pub(crate) fn render_gedcom_preview_modal(
        &self,
        pending: &GedcomPendingImport,
        _theme: &AppTheme,
        cx: &mut gpui::Context<GpuiRoot>,
    ) -> gpui::AnyElement {
        let reduce_fx = self.theme.reduce_effects;
        let preview = &pending.preview;
        let resolutions = self.gedcom_conflict_resolutions.clone();

        // ── Backdrop ──────────────────────────────────────────────────────────
        let backdrop = div().absolute().inset_0().bg(gpui::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.6,
        });

        // ── Platform badge ────────────────────────────────────────────────────
        let platform_label = format!(
            "{} {}",
            preview.platform.icon(),
            preview.platform.display_name()
        );
        let platform_badge = div()
            .flex()
            .flex_row()
            .gap_2()
            .items_center()
            .child(
                div()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x2D333B))
                    .text_xs()
                    .text_color(rgb(0xCDD9E5))
                    .child(platform_label),
            )
            .child(div().text_xs().text_color(rgb(0x768390)).child(format!(
                "{} personas · {} familias",
                preview.total_individuals, preview.total_families
            )));

        // ── Summary counters ──────────────────────────────────────────────────
        let summary_row = div()
            .flex()
            .flex_row()
            .gap_3()
            .mt_3()
            .child(stat_pill("Nuevas", preview.would_create, rgb(0x2EA043)))
            .child(stat_pill("Actualizar", preview.would_update, rgb(0xE3B341)))
            .child(stat_pill("Sin cambios", preview.would_skip, rgb(0x768390)));

        // ── Conflict list ─────────────────────────────────────────────────────
        let conflicts_section = if preview.conflicts.is_empty() {
            div()
                .mt_3()
                .text_xs()
                .text_color(rgb(0x768390))
                .child("Sin conflictos con personas existentes.")
                .into_any_element()
        } else {
            let conflict_count = preview.conflicts.len();
            let mut list = div()
                .id(ElementId::Name("gedcom-conflicts-scroll".into()))
                .flex()
                .flex_col()
                .gap_1()
                .mt_3()
                .max_h(px(240.0))
                .overflow_scroll();

            for (idx, conflict) in preview.conflicts.iter().enumerate() {
                let res = resolutions
                    .get(conflict.xref.as_str())
                    .cloned()
                    .unwrap_or_default();
                list = list.child(conflict_row(idx, conflict, res, cx));
            }

            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(0xCDD9E5))
                        .mb_1()
                        .child(format!(
                            "Conflictos con personas existentes ({conflict_count})"
                        )),
                )
                .child(list)
                .into_any_element()
        };

        // ── Action buttons ────────────────────────────────────────────────────
        let cancel_btn = div()
            .px_4()
            .py_2()
            .rounded_md()
            .bg(rgb(0x373E47))
            .text_sm()
            .text_color(rgb(0xCDD9E5))
            .cursor_pointer()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.handle_message(crate::gui::messages::ProjectMsg::GedcomCancelPreview, cx);
                }),
            )
            .child("Cancelar");

        let confirm_btn = div()
            .px_4()
            .py_2()
            .rounded_md()
            .bg(rgb(0x347D39))
            .text_sm()
            .text_color(rgb(0xFFFFFF))
            .cursor_pointer()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.handle_message(crate::gui::messages::ProjectMsg::GedcomConfirmImport, cx);
                }),
            )
            .child("Importar");

        let footer = div()
            .flex()
            .flex_row()
            .justify_end()
            .gap_2()
            .mt_4()
            .child(cancel_btn)
            .child(confirm_btn);

        // ── Panel ─────────────────────────────────────────────────────────────
        let filename = pending
            .gedcom_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archivo.ged");

        let panel = div()
            .w(px(540.0))
            .bg(rgb(0x22272E))
            .rounded_lg()
            .border_1()
            .border_color(rgb(0x373E47))
            .p_5()
            .when(!reduce_fx, |d| d.shadow_xl())
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .mb_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(0xCDD9E5))
                            .child("Previsualización de importación GEDCOM"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x768390))
                            .child(filename.to_string()),
                    ),
            )
            .child(platform_badge)
            .child(summary_row)
            .child(conflicts_section)
            .child(footer);

        let panel_wrapper = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(panel);

        div()
            .absolute()
            .inset_0()
            .child(backdrop)
            .child(panel_wrapper)
            .into_any_element()
    }
}

// ─── Helper widgets ───────────────────────────────────────────────────────────

fn stat_pill(label: &'static str, count: usize, color: gpui::Rgba) -> gpui::AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(rgb(0x2D333B))
        .child(
            div()
                .text_lg()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(color)
                .child(count.to_string()),
        )
        .child(div().text_xs().text_color(rgb(0x768390)).child(label))
        .into_any_element()
}

fn conflict_row(
    idx: usize,
    conflict: &GedcomConflict,
    current_resolution: ConflictResolution,
    cx: &mut gpui::Context<GpuiRoot>,
) -> gpui::AnyElement {
    let incoming = conflict
        .incoming_name
        .as_deref()
        .unwrap_or("(sin nombre)")
        .to_string();
    let existing_name = conflict
        .existing_name
        .as_deref()
        .unwrap_or("(sin nombre)")
        .to_string();
    let birth_hint = conflict
        .incoming_birth_year
        .map(|y| format!("  n. {y}"))
        .unwrap_or_default();

    // Clone xref for each closure
    let xref_u = conflict.xref.clone();
    let xref_s = conflict.xref.clone();
    let xref_n = conflict.xref.clone();

    let is_update = current_resolution == ConflictResolution::Update;
    let is_skip = current_resolution == ConflictResolution::Skip;
    let is_new = current_resolution == ConflictResolution::CreateNew;

    let btn_update = div()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(if is_update {
            rgb(0xE3B341)
        } else {
            rgb(0x373E47)
        })
        .text_xs()
        .text_color(if is_update {
            rgb(0x000000)
        } else {
            rgb(0x768390)
        })
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.handle_message(
                    crate::gui::messages::ProjectMsg::GedcomSetResolution {
                        xref: xref_u.clone(),
                        resolution: ConflictResolution::Update,
                    },
                    cx,
                );
            }),
        )
        .child("Actualizar");

    let btn_skip = div()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(if is_skip {
            rgb(0x768390)
        } else {
            rgb(0x373E47)
        })
        .text_xs()
        .text_color(if is_skip {
            rgb(0xFFFFFF)
        } else {
            rgb(0x768390)
        })
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.handle_message(
                    crate::gui::messages::ProjectMsg::GedcomSetResolution {
                        xref: xref_s.clone(),
                        resolution: ConflictResolution::Skip,
                    },
                    cx,
                );
            }),
        )
        .child("Omitir");

    let btn_new = div()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(if is_new { rgb(0x2EA043) } else { rgb(0x373E47) })
        .text_xs()
        .text_color(if is_new { rgb(0xFFFFFF) } else { rgb(0x768390) })
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.handle_message(
                    crate::gui::messages::ProjectMsg::GedcomSetResolution {
                        xref: xref_n.clone(),
                        resolution: ConflictResolution::CreateNew,
                    },
                    cx,
                );
            }),
        )
        .child("Crear nuevo");

    div()
        .id(ElementId::Integer(idx as u64))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(rgb(0x2D333B))
        .child(
            div().flex().flex_col().flex_1().child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0xCDD9E5))
                            .child(format!("{incoming}{birth_hint}")),
                    )
                    .child(div().text_xs().text_color(rgb(0x768390)).child("→"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0xA8B9CC))
                            .child(existing_name),
                    ),
            ),
        )
        .child(btn_update)
        .child(btn_skip)
        .child(btn_new)
        .into_any_element()
}
