use gpui::{
    ClipboardItem, Context, CursorStyle, IntoElement, MouseButton, SharedString, div, img,
    prelude::*, px, rgb,
};

use crate::gui::views::person_form::FormContext;
use crate::gui::{GpuiRoot, ITEMS_PER_PAGE};

impl GpuiRoot {
    pub(crate) fn render_explorer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let filter = self.search_input.read(cx).content().to_lowercase();
        // Reset page to 0 whenever the search filter changes
        if filter != self.people_last_filter {
            self.people_last_filter = filter.clone();
            self.people_page = 0;
        }
        let filtered: Vec<_> = if filter.is_empty() {
            self.person_lookup.iter().collect()
        } else {
            self.person_lookup
                .iter()
                .filter(|p| {
                    p.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&filter)
                        || p.person_id.to_lowercase().contains(&filter)
                })
                .collect()
        };
        let total = filtered.len();
        let start = self.people_page * ITEMS_PER_PAGE;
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
        let current_page = self.people_page.min(total_pages.saturating_sub(1));
        let has_detail = self.person_detail.is_some();
        let search_entity = self.search_input.clone();
        let people_loading = self.people_lookup_loading;

        let mut list_col = div()
            .w(px(260.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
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
                                    "Personas (cargando...)".to_string()
                                } else {
                                    format!("Personas ({total})")
                                }),
                        )
                        .child(
                            div()
                                .id("new_person_btn")
                                .px_2()
                                .py_0p5()
                                .bg(theme.tokens.colors.status.success)
                                .text_color(theme.tokens.colors.text.inverse)
                                .text_xs()
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.status.success.opacity(0.8)))
                                .child("+ Nueva")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_person_form(FormContext::Standalone, cx);
                                })),
                        ),
                )
                .child(search_entity.clone())
                .when(total_pages > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .id("people_prev")
                                    .px_2()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("<")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.people_page > 0 {
                                            this.people_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{}/{}", current_page + 1, total_pages)),
                            )
                            .child(
                                div()
                                    .id("people_next")
                                    .px_2()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child(">")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.people_page + 1 < total_pages {
                                            this.people_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                }),
        );

        let mut rows = div()
            .id("explorer-rows")
            .flex()
            .flex_col()
            .overflow_scroll()
            .scrollbar_width(gpui::px(12.0))
            .h_full();

        for (idx, person) in page_items.iter().enumerate() {
            let pid = person.person_id.clone();
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            let is_selected = self
                .person_detail
                .as_ref()
                .is_some_and(|d| d.person.person_id == pid);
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
            let row = div()
                .id(("prow", start + idx))
                .px_3()
                .py_1()
                .cursor_pointer()
                .border_color(theme.tokens.colors.border.default)
                .when(is_selected, |d| {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.accent.default)
                })
                .when(!is_selected, |d| {
                    d.text_color(theme.tokens.colors.text.secondary)
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_sm().child(name))
                        .when_some(birth_year, |d, yr| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(yr),
                            )
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.border.default)
                        .child(pid.clone()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_person_from_list(pid.clone(), cx);
                }));
            rows = rows.child(row);
        }
        if people_loading && page_items.is_empty() {
            rows = rows.child(
                div()
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("Cargando personas..."),
            );
        }
        list_col = list_col.child(rows);

        let detail_panel = if self.person_detail_loading {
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
                        .child("Cargando..."),
                )
                .into_any_element()
        } else if !has_detail {
            let is_empty_list = self.person_lookup.is_empty() && !self.people_lookup_loading;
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
                            "El árbol está vacío"
                        } else {
                            "Selecciona una persona de la lista"
                        }),
                )
                .when(is_empty_list, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Haz clic en \"+ Nueva\" para agregar la primera persona"),
                    )
                    .child(
                        div()
                            .id("empty_new_person_btn")
                            .mt_2()
                            .px_4()
                            .py_2()
                            .bg(theme.tokens.colors.status.success)
                            .text_color(theme.tokens.colors.text.inverse)
                            .text_sm()
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.status.success.opacity(0.8)))
                            .child("+ Agregar primera persona")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_person_form(FormContext::Standalone, cx);
                            })),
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
            .child(list_col)
            .child(
                div()
                    .w(px(1.0))
                    .h_full()
                    .bg(theme.tokens.colors.border.default),
            )
            .child(
                div()
                    .id("explorer-detail-scroll")
                    .flex_grow()
                    .h_full()
                    .overflow_scroll()
                    .scrollbar_width(gpui::px(12.0))
                    .child(detail_panel),
            )
    }

    pub(crate) fn render_person_detail(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let Some(detail) = self.person_detail.as_ref() else {
            return div().child("Sin datos").into_any_element();
        };

        // Spinner frame cycles through 4 states driven by the sync poller notify ticks.
        let spinner_frames = ["⟳", "↻", "⟲", "↺"];
        let spinner_frame =
            spinner_frames[(self.sync_progress_completed as usize) % spinner_frames.len()];
        let syncing_ids = &self.syncing_person_ids;

        let name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| detail.person.person_id.clone());
        let lifespan = detail.person.lifespan.clone().unwrap_or_default();
        let gender_raw = detail.person.gender.clone().unwrap_or_default();
        let gender = match gender_raw.to_uppercase().as_str() {
            "M" => "♂ Masculino".to_string(),
            "F" => "♀ Femenino".to_string(),
            other if !other.is_empty() => other.to_string(),
            _ => String::new(),
        };
        let birth = detail.person.birth_date.clone().unwrap_or_default();
        let birth_place = detail.person.birth_place.clone().unwrap_or_default();
        let death = detail.person.death_date.clone().unwrap_or_default();
        let death_place = detail.person.death_place.clone().unwrap_or_default();
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = fs_person_id.starts_with("GED-");
        let fs_connected = self.fs_connected;
        let is_stub = !is_local_person
            && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let fs_url = format!(
            "https://familysearch.org/tree/person/{}/details",
            fs_person_id
        );
        let edit_mode = self.person_edit_mode;
        let edit_name_input = self.person_edit_input_name.clone();
        let edit_gender = self.person_edit_gender.clone();
        let edit_birth_date_input = self.person_edit_input_birth_date.clone();
        let edit_birth_place_input = self.person_edit_input_birth_place.clone();
        let edit_death_date_input = self.person_edit_input_death_date.clone();
        let edit_death_place_input = self.person_edit_input_death_place.clone();
        let edit_birth_date_validity = crate::gui::views::person_form::validate_date(
            &self.person_edit_input_birth_date.read(cx).content(),
        );
        let edit_death_date_validity = crate::gui::views::person_form::validate_date(
            &self.person_edit_input_death_date.read(cx).content(),
        );
        let edit_blocking = self.person_edit_validation.blocking.clone();
        let edit_warnings = self.person_edit_validation.warnings.clone();
        let has_nav_history = !self.person_nav_history.is_empty();

        // Portrait: try to render local image if path exists
        let portrait_element: gpui::AnyElement = detail
            .person
            .portrait_local_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
            .map(|path| {
                let arc_path: std::sync::Arc<std::path::Path> =
                    std::sync::Arc::from(std::path::Path::new(path));
                img(arc_path)
                    .w(px(80.0))
                    .h(px(80.0))
                    .object_fit(gpui::ObjectFit::Cover)
                    .into_any_element()
            })
            .unwrap_or_else(|| {
                div()
                    .w(px(80.0))
                    .h(px(80.0))
                    .bg(theme.tokens.colors.border.default)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("Sin foto")
                    .into_any_element()
            });

        let header = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_2()
            // Back-navigation bar (shown only when there's history)
            .when(has_nav_history, |d| {
                d.child(
                    div()
                        .id("nav_back_btn")
                        .flex()
                        .items_center()
                        .gap_1()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .hover(|h| h.text_color(theme.tokens.colors.accent.default))
                        .child("← Atrás")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate_back(cx);
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .items_start()
                    .child(portrait_element)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .child({
                                let name_copy = name.clone();
                                div()
                                    .text_lg()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                name_copy.clone(),
                                            ));
                                        }),
                                    )
                                    .child(name)
                            })
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(lifespan),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .mt_1()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.disabled)
                                    .child({
                                        let pid = detail.person.person_id.clone();
                                        div()
                                            .cursor(CursorStyle::PointingHand)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |_, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(pid.clone()),
                                                    );
                                                }),
                                            )
                                            .child(format!("ID: {}", detail.person.person_id))
                                    })
                                    .when(!gender.is_empty(), |d| d.child(format!(" · {gender}")))
                                    .when(is_local_person, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded(px(3.0))
                                                .bg(theme.tokens.colors.status.success.opacity(0.1))
                                                .text_color(theme.tokens.colors.status.success)
                                                .child("Local"),
                                        )
                                    })
                                    .when(!is_local_person && !is_stub, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded(px(3.0))
                                                .bg(theme.tokens.colors.bg.selected)
                                                .text_color(theme.tokens.colors.accent.default)
                                                .child("FamilySearch"),
                                        )
                                    })
                                    .when(is_stub, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded(px(3.0))
                                                .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                                .text_color(theme.tokens.colors.status.warning)
                                                .child("Sin sincronizar"),
                                        )
                                    }),
                            )
                            .when(!is_local_person, |d| {
                                d.child(
                                    div()
                                        .id("fs_open_btn")
                                        .mt_1()
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .border_color(theme.tokens.colors.border.default)
                                        .bg(theme.tokens.colors.bg.app)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.accent.default)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        .child("Abrir en FamilySearch")
                                        .on_click(cx.listener(move |_, _, _, _| {
                                            let _ = open::that_detached(&fs_url);
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .mt_1()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("person_edit_btn")
                                            .px_2()
                                            .py_0p5()
                                            .border_1()
                                            .border_color(theme.tokens.colors.border.default)
                                            .bg(theme.tokens.colors.bg.panel)
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.secondary)
                                            .cursor_pointer()
                                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            .child("Editar")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.begin_person_edit(cx);
                                            })),
                                    )
                                    .when(edit_mode, |d| {
                                        d.child(
                                            div()
                                                .id("person_edit_save_btn")
                                                .px_2()
                                                .py_0p5()
                                                .bg(theme.tokens.colors.accent.default)
                                                .text_xs()
                                                .text_color(theme.tokens.colors.text.inverse)
                                                .cursor_pointer()
                                                .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                                .child("Guardar")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.save_person_edits(cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("person_edit_cancel_btn")
                                                .px_2()
                                                .py_0p5()
                                                .border_1()
                                                .border_color(theme.tokens.colors.border.default)
                                                .bg(theme.tokens.colors.bg.panel)
                                                .text_xs()
                                                .text_color(theme.tokens.colors.text.secondary)
                                                .cursor_pointer()
                                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                                .child("Cancelar")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.cancel_person_edit(cx);
                                                })),
                                        )
                                    })
                                    // Botón Eliminar persona (solo personas locales)
                                    .when(is_local_person, |d| {
                                        let pid_for_del = fs_person_id.clone();
                                        d.child(
                                            div()
                                                .id("person_delete_btn")
                                                .px_2()
                                                .py_0p5()
                                                .border_1()
                                                .border_color(
                                                    theme.tokens.colors.status.error.opacity(0.4),
                                                )
                                                .bg(theme.tokens.colors.bg.panel)
                                                .text_xs()
                                                .text_color(theme.tokens.colors.status.error)
                                                .cursor_pointer()
                                                .hover(|h| {
                                                    h.bg(theme
                                                        .tokens
                                                        .colors
                                                        .status
                                                        .error
                                                        .opacity(0.15))
                                                })
                                                .child("Eliminar")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.person_delete_confirm =
                                                        Some(pid_for_del.clone());
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            )
                            .when(is_stub && fs_connected, |d| {
                                let pid_for_sync = fs_person_id.clone();
                                d.child(
                                    div()
                                        .id("fetch_from_fs_btn")
                                        .mt_1()
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .border_color(theme.tokens.colors.border.default)
                                        .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .text_color(theme.tokens.colors.status.warning)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                        .child("⬇ Descargar de FamilySearch")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.sync_single_person(pid_for_sync.clone(), cx);
                                        })),
                                )
                            })
                            .when(is_stub && !fs_connected, |d| {
                                d.child(
                                    div()
                                        .mt_1()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.disabled)
                                        .child("Conecta a FamilySearch para descargar este perfil"),
                                )
                            }),
                    ), // close inner portrait+info div
            ); // close outer header div

        let edit_section: gpui::AnyElement = if edit_mode {
            div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child("Editar persona"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child("Nombre"),
                        )
                        .child(edit_name_input),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child("Género"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(
                                    div()
                                        .id("edit-gender-m")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .cursor_pointer()
                                        .border_color(if edit_gender == "M" {
                                            theme.tokens.colors.accent.default
                                        } else {
                                            theme.tokens.colors.border.default
                                        })
                                        .bg(if edit_gender == "M" {
                                            theme.tokens.colors.bg.selected
                                        } else {
                                            theme.tokens.colors.bg.panel
                                        })
                                        .text_color(if edit_gender == "M" {
                                            theme.tokens.colors.accent.default
                                        } else {
                                            theme.tokens.colors.text.muted
                                        })
                                        .child("♂ Hombre")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.person_edit_gender = "M".to_string();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("edit-gender-f")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .cursor_pointer()
                                        .border_color(if edit_gender == "F" {
                                            theme.tokens.colors.tech.code_inline
                                        } else {
                                            theme.tokens.colors.border.default
                                        })
                                        .bg(if edit_gender == "F" {
                                            theme.tokens.colors.bg.selected
                                        } else {
                                            theme.tokens.colors.bg.panel
                                        })
                                        .text_color(if edit_gender == "F" {
                                            theme.tokens.colors.tech.code_inline
                                        } else {
                                            theme.tokens.colors.text.muted
                                        })
                                        .child("♀ Mujer")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.person_edit_gender = "F".to_string();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("edit-gender-u")
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .rounded(px(4.0))
                                        .text_xs()
                                        .cursor_pointer()
                                        .border_color(
                                            if edit_gender == "U" || edit_gender.is_empty() {
                                                theme.tokens.colors.status.success
                                            } else {
                                                theme.tokens.colors.border.default
                                            },
                                        )
                                        .bg(if edit_gender == "U" || edit_gender.is_empty() {
                                            theme.tokens.colors.status.success.opacity(0.1)
                                        } else {
                                            theme.tokens.colors.bg.panel
                                        })
                                        .text_color(
                                            if edit_gender == "U" || edit_gender.is_empty() {
                                                theme.tokens.colors.status.success
                                            } else {
                                                theme.tokens.colors.text.muted
                                            },
                                        )
                                        .child("Desc.")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.person_edit_gender = "U".to_string();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("Fecha nacimiento"),
                                )
                                .child(edit_birth_date_input)
                                .child(date_hint_inline(edit_birth_date_validity)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("Lugar nacimiento"),
                                )
                                .child(edit_birth_place_input),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("Fecha defunción"),
                                )
                                .child(edit_death_date_input)
                                .child(date_hint_inline(edit_death_date_validity)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("Lugar defunción"),
                                )
                                .child(edit_death_place_input),
                        ),
                )
                // Mensajes de validación inline
                .when(!edit_blocking.is_empty(), |d| {
                    edit_blocking.iter().fold(d, |d, msg| {
                        d.child(
                            div()
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.status.error.opacity(0.15))
                                .border_1()
                                .border_color(theme.tokens.colors.status.error.opacity(0.4))
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.status.error)
                                .child(format!("✗ {msg}")),
                        )
                    })
                })
                .when(!edit_warnings.is_empty(), |d| {
                    edit_warnings.iter().fold(d, |d, msg| {
                        d.child(
                            div()
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .child(format!("⚠ {msg}")),
                        )
                    })
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let mut facts_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

        facts_col = facts_col.child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child("Hechos"),
        );

        let has_birth_or_death = !birth.is_empty() || !death.is_empty();
        if !birth.is_empty() {
            let birth_val = if birth_place.is_empty() {
                birth.clone()
            } else {
                format!("{birth} · {birth_place}")
            };
            facts_col = facts_col.child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .child("Nacimiento"),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(birth_val),
                    ),
            );
        }
        if !death.is_empty() {
            let death_val = if death_place.is_empty() {
                death.clone()
            } else {
                format!("{death} · {death_place}")
            };
            facts_col = facts_col.child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .child("Defunción"),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(death_val),
                    ),
            );
        }

        for fact in detail.facts.iter().take(12) {
            if fact.fact_label == "Birth" || fact.fact_label == "Death" || !fact.has_visible_value {
                continue;
            }
            let date = fact.date_original.clone().unwrap_or_default();
            let place = fact.place_original.clone().unwrap_or_default();
            let val = if place.is_empty() {
                date.clone()
            } else if date.is_empty() {
                place.clone()
            } else {
                format!("{date} · {place}")
            };
            if val.is_empty() {
                continue;
            }
            let label = translate_fact_label(&fact.fact_label);
            facts_col = facts_col.child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(80.0))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(val),
                    ),
            );
        }
        if !has_birth_or_death && detail.facts.iter().all(|f| !f.has_visible_value) {
            facts_col = facts_col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.border.default)
                    .child("Sin hechos registrados"),
            );
        }

        // ── Parentesco ──────────────────────────────────────────────────────
        let current_pid = fs_person_id.clone();
        let has_delete_confirm = self.person_delete_confirm.is_some();
        let rel_confirm = self.rel_delete_confirm.clone();

        // Estado de autocomplete "Vincular existente"
        let rel_link_mode_clone = self.rel_link_mode.clone();
        let link_search = self.rel_link_input.read(cx).content().to_lowercase();
        let rel_link_input_entity = self.rel_link_input.clone();
        // IDs ya vinculados (excluidos de candidatos)
        let already_linked_ids: std::collections::HashSet<String> = detail
            .grouped_relationships
            .values()
            .flat_map(|v| v.iter().map(|r| r.related_person_id.clone()))
            .collect();
        // Candidatos filtrados del lookup (solo si hay texto buscado)
        let link_candidates: Vec<familybook::db::people::PersonLookupRow> =
            if link_search.is_empty() {
                vec![]
            } else {
                self.person_lookup
                    .iter()
                    .filter(|p| p.person_id != current_pid)
                    .filter(|p| !already_linked_ids.contains(&p.person_id))
                    .filter(|p| {
                        p.name
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&link_search)
                            || p.person_id.to_lowercase().contains(&link_search)
                    })
                    .take(8)
                    .cloned()
                    .collect()
            };

        // Diálogo de confirmación de eliminación de PERSONA
        let person_confirm_dialog: gpui::AnyElement = if has_delete_confirm {
            let _confirm_pid = self.person_delete_confirm.clone().unwrap_or_default();
            div()
                .mb_2()
                .p_3()
                .bg(theme.tokens.colors.status.error.opacity(0.15))
                .border_1()
                .border_color(theme.tokens.colors.status.error.opacity(0.4))
                .rounded(px(6.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_xs().text_color(theme.tokens.colors.status.error).child(
                    "¿Eliminar esta persona permanentemente? Esta acción no se puede deshacer.",
                ))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .id("confirm_delete_yes")
                                .px_3()
                                .py_1()
                                .bg(theme.tokens.colors.status.error)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .cursor_pointer()
                                .rounded(px(4.0))
                                .hover(|h| h.bg(theme.tokens.colors.status.error.opacity(0.8)))
                                .child("Sí, eliminar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.do_delete_person(cx);
                                })),
                        )
                        .child(
                            div()
                                .id("confirm_delete_no")
                                .px_3()
                                .py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(theme.tokens.colors.bg.panel)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .cursor_pointer()
                                .rounded(px(4.0))
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.person_delete_confirm = None;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // Diálogo de confirmación de eliminación de VÍNCULO
        let rel_confirm_dialog: gpui::AnyElement = if let Some((ref _pid, ref rtype, ref rid)) =
            rel_confirm
        {
            let rtype_label = match rtype.as_str() {
                "spouse" => "cónyuge",
                "child" => "hijo/a",
                "parent" => "padre/madre",
                "father" => "padre",
                "mother" => "madre",
                other => other,
            };
            let rel_name = detail
                .related_people
                .get(rid)
                .and_then(|p| p.name.clone())
                .unwrap_or_else(|| rid.clone());
            div()
                .mb_2()
                .p_3()
                .bg(theme.tokens.colors.status.warning.opacity(0.1))
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(px(6.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.status.warning)
                        .child(format!(
                            "¿Eliminar vínculo de {rtype_label} con {rel_name}?"
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .id("confirm_unlink_yes")
                                .px_3()
                                .py_1()
                                .bg(theme.tokens.colors.status.warning)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .cursor_pointer()
                                .rounded(px(4.0))
                                .hover(|h| h.bg(theme.tokens.colors.status.warning.opacity(0.8)))
                                .child("Sí, desvincular")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.do_delete_relationship(cx);
                                })),
                        )
                        .child(
                            div()
                                .id("confirm_unlink_no")
                                .px_3()
                                .py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(theme.tokens.colors.bg.panel)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .cursor_pointer()
                                .rounded(px(4.0))
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rel_delete_confirm = None;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let mut rels_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_2();

        // Cabecera de la sección
        rels_col = rels_col.child(
            div().flex().items_center().justify_between().child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.text.secondary)
                    .child("Parentesco"),
            ),
        );

        // ── Mini-grafo de relaciones ─────────────────────────────────────
        {
            let g_fathers = detail
                .grouped_relationships
                .get("father")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let g_mothers = detail
                .grouped_relationships
                .get("mother")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let g_gparents = detail
                .grouped_relationships
                .get("parent")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let g_spouses = detail
                .grouped_relationships
                .get("spouses")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let g_children = detail
                .grouped_relationships
                .get("children")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);

            let g_all_parents: Vec<_> = g_fathers
                .iter()
                .chain(g_mothers.iter())
                .chain(g_gparents.iter())
                .collect();

            let current_name = detail
                .person
                .name
                .clone()
                .unwrap_or_else(|| current_pid.clone());

            // vertical connector (built inline where needed)
            let mk_connector_v = || {
                div().flex().justify_center().child(
                    div()
                        .w(px(1.0))
                        .h(px(10.0))
                        .bg(theme.tokens.colors.border.default),
                )
            };

            // ── Parents row ──
            let parents_row: gpui::AnyElement = if g_all_parents.is_empty() {
                div().into_any_element()
            } else {
                let mut row = div().flex().flex_wrap().gap_1().justify_center();
                for (i, r) in g_all_parents.iter().take(4).enumerate() {
                    let pid_nav = r.related_person_id.clone();
                    let maybe_name = detail
                        .related_people
                        .get(&r.related_person_id)
                        .and_then(|p| p.name.as_deref())
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_string);
                    let chip_id = format!("gp_chip_{i}");
                    if let Some(pname) = maybe_name {
                        row = row.child(
                            div()
                                .id(SharedString::from(chip_id))
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.bg.app)
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.accent.default)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                                .child(pname)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.load_person_detail_for_id(pid_nav.clone(), cx);
                                })),
                        );
                    } else {
                        row = row.child(
                            div()
                                .id(SharedString::from(chip_id))
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.bg.app)
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(r.related_person_id.clone()),
                        );
                    }
                }
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(row)
                    .child(mk_connector_v())
                    .into_any_element()
            };

            // ── Center row: [person] — [spouse(s)] ──
            let person_chip = div()
                .px_3()
                .py_1()
                .bg(theme.tokens.colors.bg.hover)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(px(6.0))
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.tokens.colors.text.primary)
                .child(current_name.chars().take(22).collect::<String>());

            let center_row: gpui::AnyElement = if g_spouses.is_empty() {
                div()
                    .flex()
                    .justify_center()
                    .child(person_chip)
                    .into_any_element()
            } else {
                let mut row = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(person_chip)
                    .child(
                        div()
                            .w(px(10.0))
                            .h(px(1.0))
                            .bg(theme.tokens.colors.border.default),
                    );
                for (i, r) in g_spouses.iter().take(2).enumerate() {
                    let pid_nav = r.related_person_id.clone();
                    let maybe_name = detail
                        .related_people
                        .get(&r.related_person_id)
                        .and_then(|p| p.name.as_deref())
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_string);
                    let chip_id = format!("gs_chip_{i}");
                    if let Some(pname) = maybe_name {
                        row = row.child(
                            div()
                                .id(SharedString::from(chip_id))
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.bg.app)
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.accent.default)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                                .child(pname)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.load_person_detail_for_id(pid_nav.clone(), cx);
                                })),
                        );
                    } else {
                        row = row.child(
                            div()
                                .id(SharedString::from(chip_id))
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.bg.app)
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(r.related_person_id.clone()),
                        );
                    }
                }
                row.into_any_element()
            };

            // ── Children row ──
            let children_row: gpui::AnyElement = if g_children.is_empty() {
                div().into_any_element()
            } else {
                let mut row = div().flex().flex_wrap().gap_1().justify_center();
                for (i, r) in g_children.iter().take(6).enumerate() {
                    let pid_nav = r.related_person_id.clone();
                    let maybe_name = detail
                        .related_people
                        .get(&r.related_person_id)
                        .and_then(|p| p.name.as_deref())
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_string);
                    let chip_id = format!("gc_chip_{i}");
                    if let Some(pname) = maybe_name {
                        row = row.child(
                            div()
                                .id(SharedString::from(chip_id))
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.bg.app)
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.accent.default)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                                .child(pname)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.load_person_detail_for_id(pid_nav.clone(), cx);
                                })),
                        );
                    } else {
                        row = row.child(
                            div()
                                .id(SharedString::from(chip_id))
                                .px_2()
                                .py_1()
                                .bg(theme.tokens.colors.bg.app)
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(r.related_person_id.clone()),
                        );
                    }
                }
                let extra = g_children.len().saturating_sub(6);
                if extra > 0 {
                    row = row.child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(format!("+{extra} más")),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(mk_connector_v())
                    .child(row)
                    .into_any_element()
            };

            let graph_box = div()
                .mb_1()
                .p_2()
                .bg(theme.tokens.colors.bg.app)
                .border_1()
                .border_color(theme.tokens.colors.border.muted)
                .rounded(px(6.0))
                .flex()
                .flex_col()
                .items_center()
                .child(parents_row)
                .child(center_row)
                .child(children_row);

            rels_col = rels_col.child(graph_box);
        }

        // ── Padres ────────────────────────────────────────────────────────
        {
            let pid_add = current_pid.clone();
            let pid_add2 = current_pid.clone();
            let pid_link = current_pid.clone();
            let fathers = detail
                .grouped_relationships
                .get("father")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let mothers = detail
                .grouped_relationships
                .get("mother")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let parents = detail
                .grouped_relationships
                .get("parent")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);

            let all_parents: Vec<_> = fathers
                .iter()
                .chain(mothers.iter())
                .chain(parents.iter())
                .collect();
            let parent_link_active = rel_link_mode_clone
                .as_ref()
                .is_some_and(|m| m.link_type == "parent");

            let mut group_col = div().flex().flex_col().gap_1().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("PADRES"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                div()
                                    .id("link_parent_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                                    .child("+ Vincular")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.rel_link_mode = Some(crate::gui::RelLinkMode {
                                            current_pid: pid_link.clone(),
                                            link_type: "parent".to_string(),
                                            link_type_label: "padre/madre".to_string(),
                                        });
                                        let fh = this.rel_link_input.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("add_father_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("+ Padre")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_person_form(
                                            FormContext::AsFatherOf(pid_add.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .id("add_mother_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("+ Madre")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_person_form(
                                            FormContext::AsMotherOf(pid_add2.clone()),
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            );

            // Panel de autocomplete para vincular padre/madre existente
            if parent_link_active {
                let mut cand_col = div()
                    .mt_1()
                    .p_2()
                    .bg(theme.tokens.colors.bg.selected)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(rel_link_input_entity.clone());

                if link_candidates.is_empty() && !link_search.is_empty() {
                    cand_col = cand_col.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Sin resultados"),
                    );
                }
                for (ci, cand) in link_candidates.iter().enumerate() {
                    let cand_pid = cand.person_id.clone();
                    let cand_name = cand.name.clone().unwrap_or_else(|| cand.person_id.clone());
                    let cand_year: Option<String> = cand.birth_date.as_deref().and_then(|d| {
                        let mut buf = String::new();
                        for c in d.chars() {
                            if c.is_ascii_digit() {
                                buf.push(c);
                                if buf.len() == 4 {
                                    return Some(format!("n.{buf}"));
                                }
                            } else {
                                buf.clear();
                            }
                        }
                        None
                    });
                    let cand_row_id = format!("pc_row_{ci}");
                    let cand_btn_id = format!("pc_btn_{ci}");
                    cand_col = cand_col.child(
                        div()
                            .id(SharedString::from(cand_row_id))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_0p5()
                            .rounded(px(3.0))
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.primary)
                                            .child(cand_name),
                                    )
                                    .when_some(cand_year, |d, yr| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.tokens.colors.text.disabled)
                                                .child(yr),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(cand_btn_id))
                                    .px_2()
                                    .py_0p5()
                                    .bg(theme.tokens.colors.bg.selected)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .rounded(px(3.0))
                                    .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                    .child("Vincular")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.do_link_existing_person(cand_pid.clone(), cx);
                                    })),
                            ),
                    );
                }
                cand_col = cand_col.child(
                    div()
                        .id("cancel_parent_link")
                        .mt_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("Cancelar")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rel_link_mode = None;
                            this.rel_link_input.update(cx, |i, _| i.clear());
                            cx.notify();
                        })),
                );
                group_col = group_col.child(cand_col);
            }

            if all_parents.is_empty() {
                group_col = group_col.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.border.default)
                        .child("Sin padres registrados"),
                );
            }
            for r in all_parents.iter().take(4) {
                let rel_summary = detail.related_people.get(&r.related_person_id);
                let maybe_name = rel_summary
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let nav_pid = r.related_person_id.clone();
                let sync_pid = r.related_person_id.clone();
                let unlink_pid = current_pid.clone();
                let unlink_rt = r.relation_type.clone();
                let unlink_rid = r.related_person_id.clone();
                let row_id = format!("parent_row_{}", r.related_person_id);
                let name_id = format!("parent_name_{}", r.related_person_id);
                let btn_id = format!("parent_unlink_{}", r.related_person_id);
                let sync_btn_id = format!("parent_sync_{}", r.related_person_id);
                let is_fs_stub = maybe_name.is_none()
                    && !r.related_person_id.starts_with("GED-")
                    && rel_summary.map_or(true, |p| p.is_stub != 0);
                let is_syncing = syncing_ids.contains(&r.related_person_id);
                let name_el: gpui::AnyElement = if let Some(pname) = maybe_name {
                    div()
                        .id(SharedString::from(name_id))
                        .flex_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.accent.default)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.accent.hover))
                        .child(pname)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_person_detail_for_id(nav_pid.clone(), cx);
                        }))
                        .into_any_element()
                } else {
                    div()
                        .id(SharedString::from(name_id))
                        .flex_1()
                        .text_xs()
                        .text_color(if is_syncing {
                            theme.tokens.colors.status.warning
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(if is_syncing {
                            "Sincronizando...".to_string()
                        } else {
                            r.related_person_id.clone()
                        })
                        .into_any_element()
                };
                let mut row = div()
                    .id(SharedString::from(row_id))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .bg(theme.tokens.colors.bg.app)
                    .rounded(px(4.0))
                    .child(name_el);
                if is_fs_stub {
                    if is_syncing {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .child(spinner_frame),
                        );
                    } else if fs_connected {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .cursor_pointer()
                                .hover(|h| h.text_color(theme.tokens.colors.status.warning))
                                .child("⬇")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.sync_single_person(sync_pid.clone(), cx);
                                })),
                        );
                    } else {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child("·"),
                        );
                    }
                }
                row = row.child(
                    div()
                        .id(SharedString::from(btn_id))
                        .px_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("✕")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.rel_delete_confirm =
                                Some((unlink_pid.clone(), unlink_rt.clone(), unlink_rid.clone()));
                            cx.notify();
                        })),
                );
                group_col = group_col.child(row);
            }

            rels_col = rels_col.child(group_col);
        }

        // ── Cónyuge(s) ────────────────────────────────────────────────────
        {
            let pid_add = current_pid.clone();
            let pid_link = current_pid.clone();
            let spouses = detail
                .grouped_relationships
                .get("spouses")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);

            let spouse_link_active = rel_link_mode_clone
                .as_ref()
                .is_some_and(|m| m.link_type == "spouse");

            let mut group_col = div().flex().flex_col().gap_1().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("CÓNYUGE"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                div()
                                    .id("link_spouse_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                                    .child("+ Vincular")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.rel_link_mode = Some(crate::gui::RelLinkMode {
                                            current_pid: pid_link.clone(),
                                            link_type: "spouse".to_string(),
                                            link_type_label: "cónyuge".to_string(),
                                        });
                                        let fh = this.rel_link_input.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("add_spouse_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("+ Nueva")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_person_form(
                                            FormContext::AsSpouseOf(pid_add.clone()),
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            );

            // Panel de autocomplete para vincular cónyuge existente
            if spouse_link_active {
                let mut cand_col = div()
                    .mt_1()
                    .p_2()
                    .bg(theme.tokens.colors.bg.selected)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(rel_link_input_entity.clone());

                if link_candidates.is_empty() && !link_search.is_empty() {
                    cand_col = cand_col.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Sin resultados"),
                    );
                }
                for (ci, cand) in link_candidates.iter().enumerate() {
                    let cand_pid = cand.person_id.clone();
                    let cand_name = cand.name.clone().unwrap_or_else(|| cand.person_id.clone());
                    let cand_year: Option<String> = cand.birth_date.as_deref().and_then(|d| {
                        let mut buf = String::new();
                        for c in d.chars() {
                            if c.is_ascii_digit() {
                                buf.push(c);
                                if buf.len() == 4 {
                                    return Some(format!("n.{buf}"));
                                }
                            } else {
                                buf.clear();
                            }
                        }
                        None
                    });
                    let cand_row_id = format!("sc_row_{ci}");
                    let cand_btn_id = format!("sc_btn_{ci}");
                    cand_col = cand_col.child(
                        div()
                            .id(SharedString::from(cand_row_id))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_0p5()
                            .rounded(px(3.0))
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.primary)
                                            .child(cand_name),
                                    )
                                    .when_some(cand_year, |d, yr| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.tokens.colors.text.disabled)
                                                .child(yr),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(cand_btn_id))
                                    .px_2()
                                    .py_0p5()
                                    .bg(theme.tokens.colors.bg.selected)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .rounded(px(3.0))
                                    .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                    .child("Vincular")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.do_link_existing_person(cand_pid.clone(), cx);
                                    })),
                            ),
                    );
                }
                cand_col = cand_col.child(
                    div()
                        .id("cancel_spouse_link")
                        .mt_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("Cancelar")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rel_link_mode = None;
                            this.rel_link_input.update(cx, |i, _| i.clear());
                            cx.notify();
                        })),
                );
                group_col = group_col.child(cand_col);
            }

            if spouses.is_empty() {
                group_col = group_col.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.border.default)
                        .child("Sin cónyuge registrado"),
                );
            }
            for r in spouses.iter().take(4) {
                let rel_summary = detail.related_people.get(&r.related_person_id);
                let maybe_name = rel_summary
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let nav_pid = r.related_person_id.clone();
                let sync_pid = r.related_person_id.clone();
                let unlink_pid = current_pid.clone();
                let unlink_rt = r.relation_type.clone();
                let unlink_rid = r.related_person_id.clone();
                let row_id = format!("spouse_row_{}", r.related_person_id);
                let name_id = format!("spouse_name_{}", r.related_person_id);
                let btn_id = format!("spouse_unlink_{}", r.related_person_id);
                let sync_btn_id = format!("spouse_sync_{}", r.related_person_id);
                let is_fs_stub = maybe_name.is_none()
                    && !r.related_person_id.starts_with("GED-")
                    && rel_summary.map_or(true, |p| p.is_stub != 0);
                let is_syncing = syncing_ids.contains(&r.related_person_id);
                let name_el: gpui::AnyElement = if let Some(pname) = maybe_name {
                    div()
                        .id(SharedString::from(name_id))
                        .flex_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.accent.default)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.accent.hover))
                        .child(pname)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_person_detail_for_id(nav_pid.clone(), cx);
                        }))
                        .into_any_element()
                } else {
                    div()
                        .id(SharedString::from(name_id))
                        .flex_1()
                        .text_xs()
                        .text_color(if is_syncing {
                            theme.tokens.colors.status.warning
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(if is_syncing {
                            "Sincronizando...".to_string()
                        } else {
                            r.related_person_id.clone()
                        })
                        .into_any_element()
                };
                let mut row = div()
                    .id(SharedString::from(row_id))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .bg(theme.tokens.colors.bg.app)
                    .rounded(px(4.0))
                    .child(name_el);
                if is_fs_stub {
                    if is_syncing {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .child(spinner_frame),
                        );
                    } else if fs_connected {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .cursor_pointer()
                                .hover(|h| h.text_color(theme.tokens.colors.status.warning))
                                .child("⬇")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.sync_single_person(sync_pid.clone(), cx);
                                })),
                        );
                    } else {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child("·"),
                        );
                    }
                }
                row = row.child(
                    div()
                        .id(SharedString::from(btn_id))
                        .px_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("✕")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.rel_delete_confirm =
                                Some((unlink_pid.clone(), unlink_rt.clone(), unlink_rid.clone()));
                            cx.notify();
                        })),
                );
                group_col = group_col.child(row);
            }

            rels_col = rels_col.child(group_col);
        }

        // ── Hijos ─────────────────────────────────────────────────────────
        {
            let pid_add = current_pid.clone();
            let pid_add2 = current_pid.clone();
            let pid_link = current_pid.clone();
            let children = detail
                .grouped_relationships
                .get("children")
                .map(|v| v.as_slice())
                .unwrap_or(&[]);

            let child_link_active = rel_link_mode_clone
                .as_ref()
                .is_some_and(|m| m.link_type == "child");

            let mut group_col = div().flex().flex_col().gap_1().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("HIJOS"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                div()
                                    .id("link_child_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.selected))
                                    .child("+ Vincular")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.rel_link_mode = Some(crate::gui::RelLinkMode {
                                            current_pid: pid_link.clone(),
                                            link_type: "child".to_string(),
                                            link_type_label: "hijo/a".to_string(),
                                        });
                                        let fh = this.rel_link_input.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("add_son_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("+ Hijo")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_person_form(
                                            FormContext::AsSonOf(pid_add.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .id("add_daughter_btn")
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(px(4.0))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.success)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child("+ Hija")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_person_form(
                                            FormContext::AsDaughterOf(pid_add2.clone()),
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            );

            // Panel de autocomplete para vincular hijo/a existente
            if child_link_active {
                let mut cand_col = div()
                    .mt_1()
                    .p_2()
                    .bg(theme.tokens.colors.bg.selected)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(rel_link_input_entity.clone());

                if link_candidates.is_empty() && !link_search.is_empty() {
                    cand_col = cand_col.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("Sin resultados"),
                    );
                }
                for (ci, cand) in link_candidates.iter().enumerate() {
                    let cand_pid = cand.person_id.clone();
                    let cand_name = cand.name.clone().unwrap_or_else(|| cand.person_id.clone());
                    let cand_year: Option<String> = cand.birth_date.as_deref().and_then(|d| {
                        let mut buf = String::new();
                        for c in d.chars() {
                            if c.is_ascii_digit() {
                                buf.push(c);
                                if buf.len() == 4 {
                                    return Some(format!("n.{buf}"));
                                }
                            } else {
                                buf.clear();
                            }
                        }
                        None
                    });
                    let cand_row_id = format!("cc_row_{ci}");
                    let cand_btn_id = format!("cc_btn_{ci}");
                    cand_col = cand_col.child(
                        div()
                            .id(SharedString::from(cand_row_id))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_0p5()
                            .rounded(px(3.0))
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.primary)
                                            .child(cand_name),
                                    )
                                    .when_some(cand_year, |d, yr| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.tokens.colors.text.disabled)
                                                .child(yr),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(cand_btn_id))
                                    .px_2()
                                    .py_0p5()
                                    .bg(theme.tokens.colors.bg.selected)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.accent.default)
                                    .cursor_pointer()
                                    .rounded(px(3.0))
                                    .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                    .child("Vincular")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.do_link_existing_person(cand_pid.clone(), cx);
                                    })),
                            ),
                    );
                }
                cand_col = cand_col.child(
                    div()
                        .id("cancel_child_link")
                        .mt_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("Cancelar")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rel_link_mode = None;
                            this.rel_link_input.update(cx, |i, _| i.clear());
                            cx.notify();
                        })),
                );
                group_col = group_col.child(cand_col);
            }

            if children.is_empty() {
                group_col = group_col.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.border.default)
                        .child("Sin hijos registrados"),
                );
            }
            for r in children.iter().take(12) {
                let rel_summary = detail.related_people.get(&r.related_person_id);
                let maybe_name = rel_summary
                    .and_then(|p| p.name.as_deref())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let nav_pid = r.related_person_id.clone();
                let sync_pid = r.related_person_id.clone();
                let unlink_pid = current_pid.clone();
                let unlink_rt = r.relation_type.clone();
                let unlink_rid = r.related_person_id.clone();
                let row_id = format!("child_row_{}", r.related_person_id);
                let name_id = format!("child_name_{}", r.related_person_id);
                let btn_id = format!("child_unlink_{}", r.related_person_id);
                let sync_btn_id = format!("child_sync_{}", r.related_person_id);
                let is_fs_stub = maybe_name.is_none()
                    && !r.related_person_id.starts_with("GED-")
                    && rel_summary.map_or(true, |p| p.is_stub != 0);
                let is_syncing = syncing_ids.contains(&r.related_person_id);
                let name_el: gpui::AnyElement = if let Some(pname) = maybe_name {
                    div()
                        .id(SharedString::from(name_id))
                        .flex_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.accent.default)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.accent.hover))
                        .child(pname)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_person_detail_for_id(nav_pid.clone(), cx);
                        }))
                        .into_any_element()
                } else {
                    div()
                        .id(SharedString::from(name_id))
                        .flex_1()
                        .text_xs()
                        .text_color(if is_syncing {
                            theme.tokens.colors.status.warning
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(if is_syncing {
                            "Sincronizando...".to_string()
                        } else {
                            r.related_person_id.clone()
                        })
                        .into_any_element()
                };
                let mut row = div()
                    .id(SharedString::from(row_id))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .bg(theme.tokens.colors.bg.app)
                    .rounded(px(4.0))
                    .child(name_el);
                if is_fs_stub {
                    if is_syncing {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .child(spinner_frame),
                        );
                    } else if fs_connected {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.status.warning)
                                .cursor_pointer()
                                .hover(|h| h.text_color(theme.tokens.colors.status.warning))
                                .child("⬇")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.sync_single_person(sync_pid.clone(), cx);
                                })),
                        );
                    } else {
                        row = row.child(
                            div()
                                .id(SharedString::from(sync_btn_id))
                                .px_1()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child("·"),
                        );
                    }
                }
                row = row.child(
                    div()
                        .id(SharedString::from(btn_id))
                        .px_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .cursor_pointer()
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("✕")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.rel_delete_confirm =
                                Some((unlink_pid.clone(), unlink_rt.clone(), unlink_rid.clone()));
                            cx.notify();
                        })),
                );
                group_col = group_col.child(row);
            }

            rels_col = rels_col.child(group_col);
        }

        let bio_section: gpui::AnyElement = if let Some(bio) = &detail.biography {
            div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.muted)
                        .child("Biografia"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(bio.text.chars().take(800).collect::<String>()),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // Timeline section
        let timeline_section: gpui::AnyElement = if !self.person_timeline.is_empty() {
            let mut tcol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            tcol = tcol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Cronología"),
            );
            for entry in self.person_timeline.iter().take(20) {
                let badge_color = if entry.entry_type == "historical_event" {
                    theme.tokens.colors.accent.default
                } else {
                    theme.tokens.colors.status.success
                };
                tcol = tcol.child(
                    div()
                        .flex()
                        .gap_2()
                        .items_start()
                        .text_xs()
                        .py_0p5()
                        .child(
                            div()
                                .text_color(theme.tokens.colors.text.disabled)
                                .w(px(40.0))
                                .child(entry.year_label.clone()),
                        )
                        .child(div().text_color(badge_color).w(px(60.0)).child(
                            if entry.entry_type == "historical_event" {
                                "Histórico"
                            } else {
                                "Personal"
                            },
                        ))
                        .child(
                            div()
                                .text_color(theme.tokens.colors.text.primary)
                                .flex_1()
                                .child(entry.title.clone()),
                        ),
                );
            }
            tcol.into_any_element()
        } else {
            div().into_any_element()
        };

        // Notes section
        let notes_section: gpui::AnyElement = if !self.person_notes.is_empty() {
            let mut ncol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            ncol = ncol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Notas"),
            );
            for note in self.person_notes.iter().take(10) {
                let title = note
                    .subject
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| note.note_key.clone());
                let body = note.text_value.clone().unwrap_or_default();
                let preview: String = body.chars().take(200).collect();
                ncol = ncol.child(
                    div()
                        .py_1()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(title),
                        )
                        .when(!preview.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(preview),
                            )
                        }),
                );
            }
            ncol.into_any_element()
        } else {
            div().into_any_element()
        };

        // Sources section
        let sources_section: gpui::AnyElement = if !self.person_sources.is_empty() {
            let mut scol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            scol = scol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Fuentes"),
            );
            for source in self.person_sources.iter().take(10) {
                let title = source
                    .title
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| source.source_key.clone());
                scol = scol.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .py_0p5()
                        .child(title),
                );
            }
            scol.into_any_element()
        } else {
            div().into_any_element()
        };

        // Memories section
        let memories_section: gpui::AnyElement = if !self.person_memories.is_empty() {
            let mut mcol = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_color(theme.tokens.colors.border.default)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            mcol = mcol.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.muted)
                    .child("Memorias"),
            );
            for memory in self.person_memories.iter().take(10) {
                // Build a meaningful title: prefer explicit title, then description,
                // then text_value. Never fall back to the raw numeric memory_key.
                let title = memory
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.chars().take(80).collect::<String>())
                    .or_else(|| {
                        memory
                            .description
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && !s.starts_with("http"))
                            .map(|s| s.chars().take(80).collect::<String>())
                    })
                    .or_else(|| {
                        memory
                            .text_value
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && !s.starts_with("http"))
                            .map(|s| s.chars().take(80).collect::<String>())
                    })
                    .unwrap_or_else(|| {
                        memory
                            .memory_type
                            .as_deref()
                            .map(|t| format!("({t})"))
                            .unwrap_or_else(|| "(Sin título)".to_string())
                    });
                // Secondary line: only show description/text if not already used as title
                let used_desc_as_title = memory
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_none();
                let desc = if used_desc_as_title {
                    None
                } else {
                    memory
                        .description
                        .clone()
                        .filter(|s| !s.trim().is_empty() && !s.starts_with("http"))
                        .or_else(|| memory.text_value.clone().filter(|s| !s.starts_with("http")))
                };
                mcol = mcol.child(
                    div()
                        .py_0p5()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(title),
                        )
                        .when_some(desc, |d, desc| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(desc),
                            )
                        }),
                );
            }
            mcol.into_any_element()
        } else {
            div().into_any_element()
        };

        // Media section: unified gallery for images, documents and other files
        let media_section: gpui::AnyElement = if !self.person_media.is_empty() {
            fn is_img(m: &familybook::db::media::MediaItemRow) -> bool {
                // Primary: role is the most reliable signal — set during sync from media type
                let role = m.media_role.as_deref().unwrap_or("");
                if role.contains("image") {
                    return true;
                }
                // Fallback: mime type or downloaded file extension
                let mime = m.mime_type.as_deref().unwrap_or("");
                if mime.starts_with("image/") {
                    return true;
                }
                if let Some(p) = m.local_path.as_deref() {
                    let lp: String = p.to_ascii_lowercase();
                    return lp.ends_with(".jpg")
                        || lp.ends_with(".jpeg")
                        || lp.ends_with(".png")
                        || lp.ends_with(".gif")
                        || lp.ends_with(".webp");
                }
                false
            }

            fn is_audio(m: &familybook::db::media::MediaItemRow) -> bool {
                let role = m.media_role.as_deref().unwrap_or("");
                let mime = m.mime_type.as_deref().unwrap_or("");
                role.contains("audio") || mime.starts_with("audio/")
            }

            fn is_video(m: &familybook::db::media::MediaItemRow) -> bool {
                let role = m.media_role.as_deref().unwrap_or("");
                let mime = m.mime_type.as_deref().unwrap_or("");
                role.contains("video") || mime.starts_with("video/")
            }

            const IMG_COLS: usize = 3;
            const IMG_TILE: f32 = 130.0;
            const TILE_GAP: f32 = 6.0;
            const IMG_PAGE: usize = IMG_COLS * 4; // 12 per page

            // Deduplication: build ALL possible identity keys for each item and
            // skip the item if ANY key was already seen.  This prevents the same
            // asset from appearing twice when it has both a remote_url and a
            // local_path, or when it's referenced from both a memory and a source.
            let mut seen_media = std::collections::HashSet::<String>::new();
            let mut gallery_items: Vec<&familybook::db::media::MediaItemRow> = Vec::new();
            for m in self
                .person_media
                .iter()
                .filter(|m| m.media_role.as_deref().unwrap_or("") != "source_attachment")
            {
                let mut keys: Vec<String> = Vec::new();
                if let Some(s) = m
                    .remote_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("remote:{s}"));
                }
                if let Some(s) = m
                    .local_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("local:{s}"));
                }
                if let Some(s) = m
                    .memory_key
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("memory:{s}"));
                }
                if let Some(s) = m
                    .source_key
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("source:{s}"));
                }
                if keys.is_empty() {
                    keys.push(format!("media:{}", m.media_key));
                }

                // Skip if ANY key was already seen (= this asset appeared before)
                let already_seen = keys.iter().any(|k| seen_media.contains(k));
                if already_seen {
                    continue;
                }
                // Mark ALL keys as seen so future items with overlapping keys are caught
                for k in keys {
                    seen_media.insert(k);
                }

                let has_local = m
                    .local_path
                    .as_deref()
                    .map(|p| std::path::Path::new(p).exists())
                    .unwrap_or(false);
                let has_remote = m
                    .remote_url
                    .as_deref()
                    .map(|url| !url.trim().is_empty())
                    .unwrap_or(false);
                if has_local || has_remote {
                    gallery_items.push(m);
                }
            }

            let total_media = gallery_items.len();

            let selected_media_filter = self.person_media_filter;
            let filtered_items: Vec<&familybook::db::media::MediaItemRow> = gallery_items
                .iter()
                .copied()
                .filter(|m| {
                    // Only show items that have either a valid local file or a remote URL
                    let has_local = m
                        .local_path
                        .as_deref()
                        .map(|p| std::path::Path::new(p).exists())
                        .unwrap_or(false);
                    let has_remote = m
                        .remote_url
                        .as_deref()
                        .map(|url| !url.trim().is_empty())
                        .unwrap_or(false);

                    if !has_local && !has_remote {
                        return false; // Skip items with no accessible source
                    }

                    // Apply type filter
                    match selected_media_filter {
                        1 => is_img(m),
                        2 => !is_img(m) && !is_audio(m) && !is_video(m),
                        3 => is_audio(m),
                        4 => is_video(m),
                        _ => true,
                    }
                })
                .collect();

            let pending_count = gallery_items
                .iter()
                .filter(|m| {
                    let has_local = m
                        .local_path
                        .as_deref()
                        .map(|p| std::path::Path::new(p).exists())
                        .unwrap_or(false);
                    let has_remote = m
                        .remote_url
                        .as_deref()
                        .map(|url| !url.trim().is_empty())
                        .unwrap_or(false);
                    !has_local && has_remote // Remote-only items
                })
                .count();

            let total_img_pages = filtered_items.len().div_ceil(IMG_PAGE).max(1);
            let cur_img_page = self
                .person_media_page
                .min(total_img_pages.saturating_sub(1));

            let mut gallery = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .mb_2()
                .flex()
                .flex_col()
                .gap(px(TILE_GAP))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.muted)
                                .child("Galería de media"),
                        )
                        .child(
                            div()
                                .px_1()
                                .rounded(px(3.0))
                                .bg(theme.tokens.colors.bg.panel)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(format!("{}/{}", filtered_items.len(), total_media)),
                        ),
                );

            if !is_local_person {
                if fs_connected {
                    let pid_for_media_refresh = fs_person_id.clone();
                    let is_syncing_this_person = syncing_ids.contains(&fs_person_id);
                    gallery = gallery.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("media_refresh_from_fs_btn")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.warning)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .when(self.sync_running || is_syncing_this_person, |d| {
                                        d.bg(theme.tokens.colors.bg.app)
                                            .border_color(theme.tokens.colors.border.default)
                                            .text_color(theme.tokens.colors.text.disabled)
                                    })
                                    .child(if is_syncing_this_person {
                                        "Revisando FamilySearch..."
                                    } else {
                                        "Revisar faltantes en FamilySearch"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.sync_running {
                                            return;
                                        }
                                        this.sync_single_person(pid_for_media_refresh.clone(), cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child("Busca nuevos media/documentos y descarga pendientes"),
                            ),
                    );
                } else {
                    gallery = gallery.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Conecta FamilySearch para revisar y traer media faltante"),
                    );
                }
            }

            if pending_count > 0 {
                gallery = gallery.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(format!(
                            "{pending_count} elemento(s) remoto(s) pendiente(s) de descargar"
                        )),
                );
            }

            let filter_buttons = [
                (0u8, "Todos"),
                (1u8, "Imagenes"),
                (2u8, "Documentos"),
                (3u8, "Audio"),
                (4u8, "Video"),
            ];
            let mut filter_row = div().flex().flex_row().gap_1().flex_wrap();
            for (value, label) in filter_buttons {
                let active = selected_media_filter == value;
                filter_row = filter_row.child(
                    div()
                        .id(SharedString::from(format!("mfilter_{value}")))
                        .px_2()
                        .py_0p5()
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(theme.tokens.colors.border.default)
                        .bg(if active {
                            theme.tokens.colors.border.default
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .text_xs()
                        .text_color(if active {
                            theme.tokens.colors.text.secondary
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.person_media_filter = value;
                            this.person_media_page = 0;
                            cx.notify();
                        })),
                );
            }
            gallery = gallery.child(filter_row);

            // Unified gallery grid — v2 rewrite: clean tiles, no raw paths
            if !filtered_items.is_empty() {
                let page_items: Vec<_> = filtered_items
                    .iter()
                    .skip(cur_img_page * IMG_PAGE)
                    .take(IMG_PAGE)
                    .collect();

                let mut rows: Vec<gpui::AnyElement> = Vec::new();
                for row_items in page_items.chunks(IMG_COLS) {
                    let mut row = div().flex().flex_row().gap(px(TILE_GAP));
                    for m in row_items {
                        let media_key = m.media_key.clone();
                        let is_selected =
                            self.person_media_selected_key.as_deref() == Some(media_key.as_str());
                        let role = m.media_role.as_deref().unwrap_or("");
                        let mime = m.mime_type.as_deref().unwrap_or("");
                        let remote_url = m.remote_url.clone();
                        let has_local = m
                            .local_path
                            .as_deref()
                            .map(|p| std::path::Path::new(p).exists())
                            .unwrap_or(false);
                        let is_image = is_img(m);
                        let is_audio = is_audio(m);
                        let is_video = is_video(m);
                        let local_path = m.local_path.clone();
                        let title = clean_media_title(
                            m.title.as_deref(),
                            m.media_role.as_deref(),
                            m.mime_type.as_deref(),
                        );
                        let open_target = if has_local {
                            local_path.clone()
                        } else {
                            remote_url.clone()
                        };
                        let open_target_for_button = open_target.clone();
                        let open_target_for_audio = open_target.clone();
                        let can_open = open_target.is_some();

                        // File extension hint (short, e.g. "PDF", "MP3")
                        let file_hint = local_path
                            .as_deref()
                            .or(remote_url.as_deref())
                            .and_then(|value| {
                                let base = value
                                    .split('?')
                                    .next()
                                    .unwrap_or(value)
                                    .split('#')
                                    .next()
                                    .unwrap_or(value);
                                let ext = base.rsplit('.').next().unwrap_or("").trim();
                                if ext.is_empty() || ext == base {
                                    None
                                } else {
                                    Some(ext.to_ascii_uppercase())
                                }
                            })
                            .unwrap_or_else(|| {
                                if is_audio {
                                    "AUDIO".to_string()
                                } else if is_video {
                                    "VIDEO".to_string()
                                } else if mime.contains("pdf") || role.contains("pdf") {
                                    "PDF".to_string()
                                } else {
                                    "".to_string()
                                }
                            });

                        // Icon, short type label, accent color
                        let (icon, type_label, type_color) =
                            if mime.contains("pdf") || role.contains("pdf") {
                                ("📄", "PDF", theme.tokens.colors.status.warning)
                            } else if is_audio {
                                ("🎵", "Audio", theme.tokens.colors.tech.code_inline)
                            } else if is_video {
                                ("🎬", "Video", theme.tokens.colors.tech.code_inline)
                            } else if role.contains("attachment") {
                                ("🔗", "Enlace", theme.tokens.colors.tech.code_inline)
                            } else if is_image {
                                ("🖼", "Imagen", theme.tokens.colors.status.success)
                            } else {
                                ("📄", "Documento", theme.tokens.colors.text.muted)
                            };

                        // ── Thumbnail area ──
                        let thumb: gpui::AnyElement = if is_image && has_local {
                            // Real image preview from local file
                            if let Some(path) = local_path.as_ref() {
                                let arc_path: std::sync::Arc<std::path::Path> =
                                    std::sync::Arc::from(std::path::Path::new(path));
                                div()
                                    .w(px(IMG_TILE))
                                    .h(px(IMG_TILE))
                                    .overflow_hidden()
                                    .rounded(px(4.0))
                                    .flex_shrink_0()
                                    .child(
                                        img(arc_path)
                                            .w(px(IMG_TILE))
                                            .h(px(IMG_TILE))
                                            .object_fit(gpui::ObjectFit::Cover),
                                    )
                                    .into_any_element()
                            } else {
                                // Placeholder when local_path is empty
                                div()
                                    .w(px(IMG_TILE))
                                    .h(px(IMG_TILE))
                                    .rounded(px(4.0))
                                    .bg(theme.tokens.colors.bg.panel)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(div().text_xl().child("🖼"))
                                    .into_any_element()
                            }
                        } else if is_image && !has_local {
                            // Remote image not yet downloaded - show thumbnail placeholder
                            div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.panel_muted)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xl()
                                        .text_color(theme.tokens.colors.status.success.opacity(0.3))
                                        .child("🖼"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child("remoto"),
                                )
                                .into_any_element()
                        } else if is_audio {
                            // Audio: large icon + ▶ Reproducir button
                            let mut audio_thumb = div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.selected)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .text_color(theme.tokens.colors.tech.code_inline)
                                        .child("🎵"),
                                );
                            if can_open {
                                // Improved audio player with better UX
                                audio_thumb = audio_thumb.child(
                                    div()
                                        .id(SharedString::from(format!("play-{}", m.media_key)))
                                        .px_2()
                                        .py_1()
                                        .rounded(px(4.0))
                                        .bg(theme.tokens.colors.accent.active)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.primary)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                        .child("▶ Reproducir")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(target) = open_target_for_audio.as_deref() {
                                                // Try to open with default player
                                                if let Err(err) = open::that_detached(target) {
                                                    this.set_error(format!(
                                                        "Error al reproducir audio: {err:#}"
                                                    ));
                                                    cx.notify();
                                                }
                                            }
                                        })),
                                );
                            }
                            if !file_hint.is_empty() {
                                audio_thumb = audio_thumb.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(theme.tokens.colors.bg.selected)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .child(file_hint.clone()),
                                );
                            }
                            audio_thumb.into_any_element()
                        } else if is_video {
                            // Video: large icon + ▶ Reproducir button
                            let mut video_thumb = div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.selected)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .text_color(theme.tokens.colors.tech.code_inline)
                                        .child("🎬"),
                                );
                            if can_open {
                                let open_target_for_video = open_target.clone();
                                video_thumb = video_thumb.child(
                                    div()
                                        .id(SharedString::from(format!("play-{}", m.media_key)))
                                        .px_2()
                                        .py_1()
                                        .rounded(px(4.0))
                                        .bg(theme.tokens.colors.accent.active)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.tech.code_inline)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                        .child("▶ Reproducir")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(target) = open_target_for_video.as_deref()
                                                && let Err(err) = open::that_detached(target)
                                            {
                                                this.set_error(format!("abrir video: {err:#}"));
                                                cx.notify();
                                            }
                                        })),
                                );
                            }
                            if !file_hint.is_empty() {
                                video_thumb = video_thumb.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(theme.tokens.colors.bg.surface)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .child(file_hint.clone()),
                                );
                            }
                            video_thumb.into_any_element()
                        } else {
                            // Document / other: large icon + extension badge only
                            let mut doc_thumb = div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.panel)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .child(icon),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg(theme.tokens.colors.bg.panel_muted)
                                        .text_xs()
                                        .text_color(type_color)
                                        .child(type_label),
                                );
                            if !file_hint.is_empty() {
                                doc_thumb = doc_thumb.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(theme.tokens.colors.bg.panel_muted)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(file_hint.clone()),
                                );
                            }
                            doc_thumb.into_any_element()
                        };

                        // ── Footer: clean title + open button ──
                        let title_short: String = title.chars().take(30).collect();
                        let location_label = if has_local { "local" } else { "remoto" };

                        let mut footer = div()
                            .w(px(IMG_TILE))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .overflow_hidden()
                                    .child(title_short),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        div()
                                            .px_1()
                                            .rounded(px(3.0))
                                            .bg(theme.tokens.colors.bg.panel_muted)
                                            .text_xs()
                                            .text_color(type_color)
                                            .child(type_label),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .child(location_label),
                                    ),
                            );

                        if can_open && !is_audio && !is_video {
                            footer = footer.child(
                                div()
                                    .id(SharedString::from(format!(
                                        "open-btn-{}",
                                        open_target_for_button.as_deref().unwrap_or("x")
                                    )))
                                    .mt_0p5()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .bg(theme.tokens.colors.border.default)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.border.strong))
                                    .child("Abrir ↗")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(target) = open_target_for_button.as_deref()
                                            && let Err(err) = open::that_detached(target)
                                        {
                                            this.set_error(format!("abrir media: {err:#}"));
                                            cx.notify();
                                        }
                                    })),
                            );
                        }

                        // ── Assemble tile ──
                        let tile = div()
                            .id(SharedString::from(media_key.clone()))
                            .w(px(IMG_TILE + 4.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .p_0p5()
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .overflow_hidden()
                            .when(is_selected, |d| {
                                d.bg(theme.tokens.colors.bg.selected)
                                    .border_1()
                                    .border_color(theme.tokens.colors.accent.default)
                            })
                            .when(!is_selected, |d| {
                                d.hover(|h| h.bg(theme.tokens.colors.bg.panel))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.person_media_selected_key = Some(media_key.clone());
                                cx.notify();
                            }))
                            .child(thumb)
                            .child(footer);
                        row = row.child(tile);
                    }
                    rows.push(row.into_any_element());
                }
                for row_el in rows {
                    gallery = gallery.child(row_el);
                }

                if pending_count > 0 {
                    gallery = gallery.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!(
                                "+ {pending_count} elemento(s) pendiente(s) o sin archivo local"
                            )),
                    );
                }

                if total_img_pages > 1 {
                    gallery = gallery.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .justify_center()
                            .mt_1()
                            .child(
                                div()
                                    .id("mgal_prev")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("‹")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.person_media_page > 0 {
                                            this.person_media_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.disabled)
                                    .child(format!("{}/{}", cur_img_page + 1, total_img_pages)),
                            )
                            .child(
                                div()
                                    .id("mgal_next")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("›")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.person_media_page + 1 < total_img_pages {
                                            this.person_media_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    );
                }
            } else {
                gallery = gallery.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child("No hay elementos para este filtro"),
                );
            }

            gallery.into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(person_confirm_dialog)
            .child(rel_confirm_dialog)
            .child(header)
            .child(edit_section)
            .child(facts_col)
            .child(rels_col)
            .child(timeline_section)
            .child(notes_section)
            .child(sources_section)
            .child(memories_section)
            .child(media_section)
            .child(bio_section)
            .into_any_element()
    }
}

fn date_hint_inline(
    validity: crate::gui::views::person_form::DateValidity,
) -> impl gpui::IntoElement {
    use crate::gui::views::person_form::DateValidity;
    let (color, text) = match validity {
        DateValidity::Empty => (rgb(0x3E4451u32), ""),
        DateValidity::Valid => (rgb(0x98C379u32), "✓"),
        DateValidity::Partial => (rgb(0xE5C07Bu32), "⚠ Incompleta"),
        DateValidity::Invalid => (rgb(0xE06C75u32), "✗ Formato inválido — Ej: 15 MAR 1935"),
    };
    div().text_xs().text_color(color).child(text)
}

fn translate_fact_label(label: &str) -> String {
    match label {
        "Birth" => "Nacimiento",
        "Death" => "Defunción",
        "Marriage" => "Matrimonio",
        "Divorce" => "Divorcio",
        "Baptism" | "Christening" => "Bautismo",
        "Burial" => "Entierro",
        "Residence" => "Residencia",
        "Occupation" => "Ocupación",
        "Education" => "Educación",
        "Emigration" => "Emigración",
        "Immigration" => "Inmigración",
        "Naturalization" => "Naturalización",
        "Military" => "Servicio militar",
        "Will" => "Testamento",
        "Probate" => "Sucesión",
        "Census" => "Censo",
        other => return other.to_string(),
    }
    .to_string()
}

/// Clean a FamilySearch media title for display.
/// Handles two common FamilySearch citation formats:
///   "PersonName in RecordTitle"          → "RecordTitle"
///   PersonName, "Collection Name"        → "Collection Name"
fn clean_media_title(title: Option<&str>, role: Option<&str>, mime: Option<&str>) -> String {
    if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
        // Pattern 1: "PersonName in RecordTitle" — take everything after first " in "
        if let Some(pos) = t.find(" in ") {
            let after = t[pos + 4..].trim();
            if !after.is_empty() {
                return after.to_string();
            }
        }
        // Pattern 2: `PersonName, "Collection Name"` — extract quoted collection name
        if let Some(pos) = t.find(", \"") {
            let inner = t[pos + 3..].trim_end_matches('"').trim();
            if !inner.is_empty() {
                return inner.to_string();
            }
        }
        let compact = compact_path_like_title(t);
        return compact;
    }
    let role = role.unwrap_or("");
    let mime = mime.unwrap_or("");
    if mime.contains("pdf") || role.contains("pdf") {
        "PDF".to_string()
    } else if mime.starts_with("image/") || role.contains("image") {
        "Imagen".to_string()
    } else if mime.starts_with("video/") || role.contains("video") {
        "Video".to_string()
    } else if mime.starts_with("audio/") || role.contains("audio") {
        "Audio".to_string()
    } else if role.contains("document") {
        "Documento".to_string()
    } else {
        "(Sin título)".to_string()
    }
}

fn compact_path_like_title(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "(Sin título)".to_string();
    }

    let normalized = t.replace('\\', "/");
    let segments: Vec<&str> = normalized
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    if segments.len() >= 2 {
        let tail = segments
            .iter()
            .rev()
            .take(2)
            .copied()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" / ");
        return tail;
    }

    t.to_string()
}
