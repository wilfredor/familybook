use familybook::db;
use familybook::domain::dto::{
    AddPersonContext as DomainContext, CreatePersonRequest, DuplicateCandidate,
    FindDuplicatesRequest,
};
use familybook::domain::person::{
    DateQualifier, FactType, Gender, NormalizedDate, PersonDraft, PersonFact, PersonName,
};
use familybook::use_cases::create_person::create_person_in_tree;
use familybook::use_cases::find_duplicates::find_potential_duplicates;
use gpui::{Context, FontWeight, IntoElement, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, ZED_MONO_FONT};

// ---------------------------------------------------------------------------
// State types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum FormContext {
    Standalone,
    AsSpouseOf(String),
    AsChildOf(String),
    AsSonOf(String),
    AsDaughterOf(String),
    AsParentOf(String),
    AsFatherOf(String),
    AsMotherOf(String),
}

impl FormContext {
    pub(crate) fn header_label(&self) -> &'static str {
        match self {
            FormContext::Standalone => "Nueva persona",
            FormContext::AsSpouseOf(_) => "Agregar cónyuge",
            FormContext::AsChildOf(_) => "Agregar hijo/a",
            FormContext::AsSonOf(_) => "Agregar hijo",
            FormContext::AsDaughterOf(_) => "Agregar hija",
            FormContext::AsParentOf(_) => "Agregar padre/madre",
            FormContext::AsFatherOf(_) => "Agregar padre",
            FormContext::AsMotherOf(_) => "Agregar madre",
        }
    }

    pub(crate) fn into_domain(self) -> DomainContext {
        match self {
            FormContext::Standalone => DomainContext::Standalone,
            FormContext::AsSpouseOf(pid) => DomainContext::AsSpouseOf {
                person_id: pid,
                person_name: String::new(),
            },
            FormContext::AsChildOf(pid)
            | FormContext::AsSonOf(pid)
            | FormContext::AsDaughterOf(pid) => DomainContext::AsChildOf {
                parent_id: pid,
                parent_name: String::new(),
            },
            FormContext::AsParentOf(pid)
            | FormContext::AsFatherOf(pid)
            | FormContext::AsMotherOf(pid) => DomainContext::AsParentOf {
                child_id: pid,
                child_name: String::new(),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum DupSearchState {
    Idle,
    Done(Vec<DuplicateCandidate>),
    Error(String),
}

#[derive(Debug, Clone)]
pub(crate) enum FormSaveState {
    Idle,
    Saving,
    Success { person_id: String },
    Error(String),
}

#[derive(Debug, Clone)]
pub(crate) struct PersonFormState {
    pub context: FormContext,
    pub living: bool,
    pub gender: String,
    pub dup_state: DupSearchState,
    pub save_state: FormSaveState,
    pub override_dup_ids: Vec<String>,
    pub birth_open: bool,
    pub death_open: bool,
}

impl PersonFormState {
    pub(crate) fn new(context: FormContext) -> Self {
        Self {
            context,
            living: true,
            gender: "U".to_string(),
            dup_state: DupSearchState::Idle,
            save_state: FormSaveState::Idle,
            override_dup_ids: Vec::new(),
            birth_open: true,
            death_open: false,
        }
    }
}

// ---------------------------------------------------------------------------
// GpuiRoot modal renders
// ---------------------------------------------------------------------------

impl GpuiRoot {
    /// Full-screen overlay modal. Call when person_form.is_some().
    pub(crate) fn render_person_form_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let Some(state) = self.person_form.as_ref() else {
            return div().into_any_element();
        };

        let header_label = state.context.header_label().to_string();
        // Name of the person we're creating the relationship for (subtitle)
        let context_person_name: Option<String> = match &state.context {
            FormContext::AsSpouseOf(pid)
            | FormContext::AsChildOf(pid)
            | FormContext::AsSonOf(pid)
            | FormContext::AsDaughterOf(pid)
            | FormContext::AsParentOf(pid)
            | FormContext::AsFatherOf(pid)
            | FormContext::AsMotherOf(pid) => self
                .person_lookup
                .iter()
                .find(|p| &p.person_id == pid)
                .and_then(|p| p.name.clone())
                .or_else(|| Some(pid.clone())),
            FormContext::Standalone => None,
        };
        let living = state.living;
        let gender = state.gender.clone();
        let birth_open = state.birth_open;
        let death_open = state.death_open;
        let dup_state = state.dup_state.clone();
        let save_state = state.save_state.clone();
        let override_ids = state.override_dup_ids.clone();
        let is_saving = matches!(save_state, FormSaveState::Saving);
        let save_success = matches!(save_state, FormSaveState::Success { .. });

        // ── Basic data section ──────────────────────────────────────────────
        let given_name_input = self.pf_given_name.clone();
        let surname_input = self.pf_surname.clone();

        let gender_row = div()
            .flex()
            .gap_1()
            .child(
                div()
                    .id("pf-gender-m")
                    .px_2()
                    .py_0p5()
                    .border_1()
                    .rounded(px(4.0))
                    .text_xs()
                    .cursor_pointer()
                    .border_color(if gender == "M" {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.border.default
                    })
                    .bg(if gender == "M" {
                        theme.tokens.colors.bg.selected
                    } else {
                        theme.tokens.colors.bg.panel
                    })
                    .text_color(if gender == "M" {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child("♂ Hombre")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = &mut this.person_form {
                            s.gender = "M".to_string();
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("pf-gender-f")
                    .px_2()
                    .py_0p5()
                    .border_1()
                    .rounded(px(4.0))
                    .text_xs()
                    .cursor_pointer()
                    .border_color(if gender == "F" {
                        theme.tokens.colors.tech.code_inline
                    } else {
                        theme.tokens.colors.border.default
                    })
                    .bg(if gender == "F" {
                        theme.tokens.colors.bg.selected
                    } else {
                        theme.tokens.colors.bg.panel
                    })
                    .text_color(if gender == "F" {
                        theme.tokens.colors.tech.code_inline
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child("♀ Mujer")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = &mut this.person_form {
                            s.gender = "F".to_string();
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("pf-gender-u")
                    .px_2()
                    .py_0p5()
                    .border_1()
                    .rounded(px(4.0))
                    .text_xs()
                    .cursor_pointer()
                    .border_color(if gender == "U" {
                        theme.tokens.colors.status.success
                    } else {
                        theme.tokens.colors.border.default
                    })
                    .bg(if gender == "U" {
                        theme.tokens.colors.status.success.opacity(0.1)
                    } else {
                        theme.tokens.colors.bg.panel
                    })
                    .text_color(if gender == "U" {
                        theme.tokens.colors.status.success
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child("Desconocido")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = &mut this.person_form {
                            s.gender = "U".to_string();
                        }
                        cx.notify();
                    })),
            );

        let living_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("pf-living-toggle")
                    .w(px(32.0))
                    .h(px(16.0))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(if living {
                        theme.tokens.colors.status.success
                    } else {
                        theme.tokens.colors.border.default
                    })
                    .flex()
                    .items_center()
                    .px(px(2.0))
                    .child(
                        div()
                            .size(px(12.0))
                            .rounded_full()
                            .bg(theme.tokens.colors.bg.elevated)
                            .when(living, |d| d.ml_auto()),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = &mut this.person_form {
                            s.living = !s.living;
                            if s.living {
                                s.death_open = false;
                            }
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.primary)
                    .child(if living {
                        "Persona viva"
                    } else {
                        "Persona fallecida"
                    }),
            );

        let basic_section = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("DATOS BÁSICOS"),
            )
            .child(living_row)
            .child(gender_row)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Nombre(s)"),
                    )
                    .child(given_name_input),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Apellido(s)"),
                    )
                    .child(surname_input),
            );

        // ── Birth section ───────────────────────────────────────────────────
        let birth_date_input = self.pf_birth_date.clone();
        let birth_place_input = self.pf_birth_place.clone();
        let birth_date_raw = self.pf_birth_date.read(cx).content().to_string();
        let birth_date_validity = validate_date(&birth_date_raw);

        let birth_section = div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("pf-birth-toggle")
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .py_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if birth_open {
                        theme.tokens.colors.text.primary
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child(if birth_open {
                        "▾ NACIMIENTO"
                    } else {
                        "▸ NACIMIENTO"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = &mut this.person_form {
                            s.birth_open = !s.birth_open;
                        }
                        cx.notify();
                    })),
            )
            .when(birth_open, |d| {
                d.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(birth_date_input)
                                .child(date_hint_row(birth_date_validity)),
                        )
                        .child(birth_place_input),
                )
            });

        // ── Death section (only when not living) ───────────────────────────
        let death_date_input = self.pf_death_date.clone();
        let death_place_input = self.pf_death_place.clone();
        let death_date_raw = self.pf_death_date.read(cx).content().to_string();
        let death_date_validity = validate_date(&death_date_raw);

        let death_section: gpui::AnyElement = if !living {
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("pf-death-toggle")
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .py_1()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if death_open {
                            theme.tokens.colors.text.primary
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(if death_open {
                            "▾ DEFUNCIÓN"
                        } else {
                            "▸ DEFUNCIÓN"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = &mut this.person_form {
                                s.death_open = !s.death_open;
                            }
                            cx.notify();
                        })),
                )
                .when(death_open, |d| {
                    d.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(death_date_input)
                                    .child(date_hint_row(death_date_validity)),
                            )
                            .child(death_place_input),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // ── Duplicates section ──────────────────────────────────────────────
        let dup_section: gpui::AnyElement = match &dup_state {
            DupSearchState::Idle => div().into_any_element(),
            DupSearchState::Error(msg) => {
                let msg = msg.clone();
                div()
                    .mt_2()
                    .px_2()
                    .py_1()
                    .bg(theme.tokens.colors.status.error.opacity(0.15))
                    .border_1()
                    .border_color(theme.tokens.colors.status.error.opacity(0.4))
                    .rounded(px(4.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.status.error)
                    .child(format!("Error búsqueda: {msg}"))
                    .into_any_element()
            }
            DupSearchState::Done(candidates) if candidates.is_empty() => div().into_any_element(),
            DupSearchState::Done(candidates) => {
                let candidates = candidates.clone();
                let override_ids_clone = override_ids.clone();

                let mut dup_col = div().mt_2().flex().flex_col().gap_1().child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.tokens.colors.status.warning)
                        .child(format!(
                            "⚠ {} posible(s) duplicado(s) encontrado(s)",
                            candidates.len()
                        )),
                );

                for (idx, candidate) in candidates.iter().enumerate() {
                    let pid = candidate.person_id.clone();
                    let label = format!(
                        "{} ({}) — {:.0}%",
                        candidate.full_name,
                        candidate.birth_display.as_deref().unwrap_or("?"),
                        candidate.score * 100.0
                    );
                    let is_overridden = override_ids_clone.contains(&pid);
                    let blocks = candidate.confidence.blocks_save() && !is_overridden;
                    let pid_for_btn = pid.clone();
                    let row_id = format!("pf-dup-{idx}");
                    let btn_id = format!("pf-dup-btn-{idx}");

                    let row_bg = if blocks {
                        theme.tokens.colors.status.error.opacity(0.15)
                    } else {
                        theme.tokens.colors.status.warning.opacity(0.1)
                    };
                    let row_border = if blocks {
                        theme.tokens.colors.status.error.opacity(0.4)
                    } else {
                        theme.tokens.colors.border.default
                    };

                    let mut row = div()
                        .id(gpui::SharedString::from(row_id))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .bg(row_bg)
                        .border_1()
                        .border_color(row_border)
                        .rounded(px(4.0))
                        .child(
                            div()
                                .flex_grow()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.primary)
                                .child(label),
                        );

                    if !is_overridden {
                        row = row.child(
                            div()
                                .id(gpui::SharedString::from(btn_id))
                                .px_2()
                                .py_0p5()
                                .border_1()
                                .rounded(px(4.0))
                                .text_xs()
                                .cursor_pointer()
                                .border_color(theme.tokens.colors.border.default)
                                .text_color(theme.tokens.colors.status.success)
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child("No es dup.")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(s) = &mut this.person_form {
                                        s.override_dup_ids.push(pid_for_btn.clone());
                                    }
                                    cx.notify();
                                })),
                        );
                    }

                    dup_col = dup_col.child(row);
                }

                dup_col.into_any_element()
            }
        };

        // ── Save state feedback ─────────────────────────────────────────────
        let save_feedback: gpui::AnyElement = match &save_state {
            FormSaveState::Idle | FormSaveState::Saving => div().into_any_element(),
            FormSaveState::Error(msg) => {
                let msg = msg.clone();
                div()
                    .mt_2()
                    .px_2()
                    .py_1()
                    .bg(theme.tokens.colors.status.error.opacity(0.15))
                    .border_1()
                    .border_color(theme.tokens.colors.status.error.opacity(0.4))
                    .rounded(px(4.0))
                    .text_xs()
                    .text_color(theme.tokens.colors.status.error)
                    .child(format!("Error: {msg}"))
                    .into_any_element()
            }
            FormSaveState::Success { person_id } => {
                let pid = person_id.clone();
                div()
                    .mt_2()
                    .px_2()
                    .py_1()
                    .bg(theme.tokens.colors.status.success.opacity(0.1))
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .text_xs()
                    .font_family(ZED_MONO_FONT)
                    .text_color(theme.tokens.colors.status.success)
                    .child(format!("✓ Persona creada: {pid}"))
                    .into_any_element()
            }
        };

        // ── Footer ──────────────────────────────────────────────────────────
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .id("pf-cancel")
                    .px_3()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .text_xs()
                    .cursor_pointer()
                    .bg(theme.tokens.colors.bg.panel)
                    .text_color(theme.tokens.colors.text.primary)
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(if save_success { "Cerrar" } else { "Cancelar" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_person_form(cx);
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .when(!save_success && !is_saving, |d| {
                        d.child(
                            div()
                                .id("pf-search-dup")
                                .px_3()
                                .py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .rounded(px(4.0))
                                .text_xs()
                                .cursor_pointer()
                                .bg(theme.tokens.colors.bg.panel)
                                .text_color(theme.tokens.colors.status.warning)
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child("Buscar duplicados")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.person_form_search_duplicates(cx);
                                })),
                        )
                    })
                    .when(!save_success, |d| {
                        d.child(
                            div()
                                .id("pf-save")
                                .px_3()
                                .py_1()
                                .border_1()
                                .rounded(px(4.0))
                                .text_xs()
                                .cursor_pointer()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(if is_saving {
                                    theme.tokens.colors.bg.surface
                                } else {
                                    theme.tokens.colors.bg.selected
                                })
                                .text_color(theme.tokens.colors.accent.default)
                                .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                .child(if is_saving { "Guardando…" } else { "Guardar" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.person_form_save(cx);
                                })),
                        )
                    }),
            );

        // ── Modal card ──────────────────────────────────────────────────────
        div()
            .absolute()
            .inset_0()
            .id("pf-overlay")
            // Backdrop
            .bg(theme.tokens.colors.bg.overlay)
            .child(
                // Centred card
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_2()
                    .child(
                        div()
                            .max_w(px(480.0))
                            .w_full()
                            .flex()
                            .flex_col()
                            .bg(theme.tokens.colors.bg.app)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .rounded(px(8.0))
                            .shadow_lg()
                            .overflow_hidden()
                            // Header
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_4()
                                    .py_2()
                                    .border_b_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.tokens.colors.text.primary)
                                                    .child(header_label),
                                            )
                                            .when_some(context_person_name, |d, pname| {
                                                d.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(
                                                            theme.tokens.colors.accent.default,
                                                        )
                                                        .child(format!("de {pname}")),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("pf-close-x")
                                            .w(px(20.0))
                                            .h(px(20.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded_full()
                                            .text_xs()
                                            .cursor_pointer()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .hover(|h| {
                                                h.text_color(theme.tokens.colors.status.error)
                                            })
                                            .child("✕")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.close_person_form(cx);
                                            })),
                                    ),
                            )
                            // Body
                            .child(
                                div()
                                    .id("pf-body")
                                    .overflow_scroll()
                                    .scrollbar_width(gpui::px(12.0))
                                    .p_4()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .max_h(px(500.0))
                                    .child(basic_section)
                                    .child(
                                        div().h(px(1.0)).w_full().bg(theme
                                            .tokens
                                            .colors
                                            .border
                                            .default),
                                    )
                                    .child(birth_section)
                                    .child(death_section)
                                    .child(dup_section)
                                    .child(save_feedback),
                            )
                            // Footer
                            .child(
                                div()
                                    .px_4()
                                    .py_3()
                                    .bg(theme.tokens.colors.bg.panel)
                                    .border_t_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .child(footer),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn close_person_form(&mut self, cx: &mut Context<Self>) {
        // If a new person was successfully saved in a relational context,
        // refresh the currently viewed person detail so the new link appears.
        let was_success = self
            .person_form
            .as_ref()
            .map(|s| matches!(s.save_state, FormSaveState::Success { .. }))
            .unwrap_or(false);
        let context_pid: Option<String> =
            self.person_form.as_ref().and_then(|s| match &s.context {
                FormContext::AsParentOf(pid)
                | FormContext::AsFatherOf(pid)
                | FormContext::AsMotherOf(pid)
                | FormContext::AsChildOf(pid)
                | FormContext::AsSonOf(pid)
                | FormContext::AsDaughterOf(pid)
                | FormContext::AsSpouseOf(pid) => Some(pid.clone()),
                FormContext::Standalone => None,
            });

        self.person_form = None;
        self.pf_given_name.update(cx, |i, _| i.clear());
        self.pf_surname.update(cx, |i, _| i.clear());
        self.pf_birth_date.update(cx, |i, _| i.clear());
        self.pf_birth_place.update(cx, |i, _| i.clear());
        self.pf_death_date.update(cx, |i, _| i.clear());
        self.pf_death_place.update(cx, |i, _| i.clear());

        // Reload the related person's detail to reflect the new relationship
        if was_success {
            if let Some(pid) = context_pid {
                self.load_person_detail_for_id(pid, cx);
                return; // load_person_detail_for_id calls cx.notify() internally
            }
        }

        cx.notify();
    }

    pub(crate) fn open_person_form(&mut self, context: FormContext, cx: &mut Context<Self>) {
        let gender_hint = match &context {
            FormContext::AsFatherOf(_) | FormContext::AsSonOf(_) => Some("M"),
            FormContext::AsMotherOf(_) | FormContext::AsDaughterOf(_) => Some("F"),
            _ => None,
        };
        self.person_form = Some(PersonFormState::new(context));
        if let (Some(g), Some(state)) = (gender_hint, &mut self.person_form) {
            state.gender = g.to_string();
        }
        self.pf_given_name.update(cx, |i, _| i.clear());
        self.pf_surname.update(cx, |i, _| i.clear());
        self.pf_birth_date.update(cx, |i, _| i.clear());
        self.pf_birth_place.update(cx, |i, _| i.clear());
        self.pf_death_date.update(cx, |i, _| i.clear());
        self.pf_death_place.update(cx, |i, _| i.clear());
        cx.notify();
    }

    fn build_draft_from_form(&self, cx: &Context<Self>) -> PersonDraft {
        let given = self.pf_given_name.read(cx).content().trim().to_string();
        let surname = self.pf_surname.read(cx).content().trim().to_string();
        let birth_date = self.pf_birth_date.read(cx).content().trim().to_string();
        let birth_place = self.pf_birth_place.read(cx).content().trim().to_string();
        let death_date = self.pf_death_date.read(cx).content().trim().to_string();
        let death_place = self.pf_death_place.read(cx).content().trim().to_string();

        let (living, gender_str) = self
            .person_form
            .as_ref()
            .map(|s| (s.living, s.gender.clone()))
            .unwrap_or((true, "U".to_string()));

        let gender = match gender_str.as_str() {
            "M" => Gender::Male,
            "F" => Gender::Female,
            _ => Gender::Unknown,
        };

        let full_text = {
            let mut parts = Vec::new();
            if !given.is_empty() {
                parts.push(given.clone());
            }
            if !surname.is_empty() {
                parts.push(surname.clone());
            }
            parts.join(" ")
        };

        let names = if !full_text.is_empty() {
            vec![PersonName {
                name_type: familybook::domain::person::NameType::Birth,
                preferred: true,
                full_text,
                given_name: if given.is_empty() { None } else { Some(given) },
                surname: if surname.is_empty() {
                    None
                } else {
                    Some(surname)
                },
                prefix: None,
                suffix: None,
                language: None,
            }]
        } else {
            vec![]
        };

        let mut facts = vec![];
        if !birth_date.is_empty() || !birth_place.is_empty() {
            facts.push(PersonFact {
                fact_type: FactType::Birth,
                date_original: if birth_date.is_empty() {
                    None
                } else {
                    Some(birth_date.clone())
                },
                date_normalized: parse_year_from_text(&birth_date),
                date_qualifier: if birth_date.is_empty() {
                    None
                } else {
                    Some(DateQualifier::Exact)
                },
                place_original: if birth_place.is_empty() {
                    None
                } else {
                    Some(birth_place.clone())
                },
                place_normalized: if birth_place.is_empty() {
                    None
                } else {
                    Some(birth_place)
                },
                value: None,
                is_primary: true,
            });
        }
        if !living && (!death_date.is_empty() || !death_place.is_empty()) {
            facts.push(PersonFact {
                fact_type: FactType::Death,
                date_original: if death_date.is_empty() {
                    None
                } else {
                    Some(death_date.clone())
                },
                date_normalized: parse_year_from_text(&death_date),
                date_qualifier: if death_date.is_empty() {
                    None
                } else {
                    Some(DateQualifier::Exact)
                },
                place_original: if death_place.is_empty() {
                    None
                } else {
                    Some(death_place.clone())
                },
                place_normalized: if death_place.is_empty() {
                    None
                } else {
                    Some(death_place)
                },
                value: None,
                is_primary: true,
            });
        }

        PersonDraft {
            living,
            gender,
            names,
            facts,
            notes: vec![],
            source_keys: vec![],
            external_id: None,
        }
    }

    pub(crate) fn person_form_search_duplicates(&mut self, cx: &mut Context<Self>) {
        let draft = self.build_draft_from_form(cx);
        let db_path = self.db_path.clone();

        let result = (|| -> anyhow::Result<Vec<DuplicateCandidate>> {
            let conn = db::open_connection(&db_path)?;
            let req = FindDuplicatesRequest::from_draft(&draft);
            find_potential_duplicates(&conn, &req)
        })();

        if let Some(state) = &mut self.person_form {
            match result {
                Ok(candidates) => {
                    state.dup_state = DupSearchState::Done(candidates);
                }
                Err(err) => {
                    state.dup_state = DupSearchState::Error(format!("{err:#}"));
                }
            }
            state.save_state = FormSaveState::Idle;
        }
        cx.notify();
    }

    pub(crate) fn person_form_save(&mut self, cx: &mut Context<Self>) {
        // If dup check hasn't run yet, run it automatically on first save attempt.
        // If it finds blocking duplicates, abort so the user can review them.
        let needs_dup_check = self
            .person_form
            .as_ref()
            .is_some_and(|s| matches!(s.dup_state, DupSearchState::Idle));
        if needs_dup_check {
            self.person_form_search_duplicates(cx);
            let has_blocking = self.person_form.as_ref().is_some_and(|s| {
                if let DupSearchState::Done(candidates) = &s.dup_state {
                    candidates.iter().any(|c| {
                        c.confidence.blocks_save() && !s.override_dup_ids.contains(&c.person_id)
                    })
                } else {
                    false
                }
            });
            if has_blocking {
                // Blocking dups found — the UI will show them; user must dismiss or override
                return;
            }
            // No blocking dups → fall through and complete the save
        }

        // Reject if there are unresolved blocking duplicates from a previous check
        if let Some(state) = &self.person_form {
            if let DupSearchState::Done(candidates) = &state.dup_state {
                let blocking: Vec<_> = candidates
                    .iter()
                    .filter(|c| {
                        c.confidence.blocks_save() && !state.override_dup_ids.contains(&c.person_id)
                    })
                    .collect();
                if !blocking.is_empty() {
                    let names: Vec<_> = blocking.iter().map(|c| c.full_name.as_str()).collect();
                    let msg = format!(
                        "Duplicado probable: {}. Marca como 'No es dup.' para continuar.",
                        names.join(", ")
                    );
                    if let Some(s) = &mut self.person_form {
                        s.save_state = FormSaveState::Error(msg);
                    }
                    cx.notify();
                    return;
                }
            }
        }

        let draft = self.build_draft_from_form(cx);
        let context = self
            .person_form
            .as_ref()
            .map(|s| s.context.clone())
            .unwrap_or(FormContext::Standalone);

        // Require a family connection when the tree already has people.
        if context == FormContext::Standalone && !self.person_lookup.is_empty() {
            let msg = "Debes conectar esta persona a alguien del árbol (padre, madre, cónyuge o hijo/a). \
                       Solo la primera persona puede añadirse sin conexión."
                .to_string();
            if let Some(s) = &mut self.person_form {
                s.save_state = FormSaveState::Error(msg);
            }
            cx.notify();
            return;
        }

        let override_ids = self
            .person_form
            .as_ref()
            .map(|s| s.override_dup_ids.clone())
            .unwrap_or_default();
        let db_path = self.db_path.clone();

        if let Some(state) = &mut self.person_form {
            state.save_state = FormSaveState::Saving;
        }
        cx.notify();

        let result = (|| -> anyhow::Result<String> {
            let conn = db::open_connection(&db_path)?;
            let request = CreatePersonRequest {
                draft,
                context: context.into_domain(),
                override_duplicate_ids: override_ids,
            };
            let resp = create_person_in_tree(&conn, request)?;
            Ok(resp.person_id)
        })();

        match result {
            Ok(person_id) => {
                if let Some(state) = &mut self.person_form {
                    state.save_state = FormSaveState::Success {
                        person_id: person_id.clone(),
                    };
                }
                self.set_info(format!("Persona creada: {person_id}"));
                self.load_people_lookup_async(true, cx);
            }
            Err(err) => {
                if let Some(state) = &mut self.person_form {
                    state.save_state = FormSaveState::Error(format!("{err:#}"));
                }
            }
        }
        cx.notify();
    }
}

fn parse_year_from_text(text: &str) -> Option<NormalizedDate> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    for token in text.split(|c: char| !c.is_ascii_digit()) {
        if token.len() == 4 {
            if let Ok(year) = token.parse::<i32>() {
                if (1000..=2100).contains(&year) {
                    return Some(NormalizedDate {
                        year,
                        month: None,
                        day: None,
                    });
                }
            }
        }
    }
    None
}

/// Validates a GEDCOM-style date string.
/// Returns `DateValidity::Valid`, `DateValidity::Partial`, or `DateValidity::Invalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DateValidity {
    Empty,
    Valid,
    Partial, // looks like a date in progress but incomplete
    Invalid,
}

const GEDCOM_MONTHS: &[&str] = &[
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

const GEDCOM_QUALIFIERS: &[&str] = &["ABT", "BEF", "AFT", "CAL", "EST"];

pub(crate) fn validate_date(s: &str) -> DateValidity {
    let s = s.trim();
    if s.is_empty() {
        return DateValidity::Empty;
    }

    // Strip optional qualifier prefix: ABT, BEF, AFT, CAL, EST
    let rest = {
        let up = s.to_uppercase();
        let mut r = s;
        for q in GEDCOM_QUALIFIERS {
            if up.starts_with(q) {
                r = s[q.len()..].trim_start();
                break;
            }
        }
        r
    };

    // BET YYYY AND YYYY
    if rest.to_uppercase().starts_with("BET") {
        let inner = rest[3..].trim();
        // just check that there are two year-like numbers separated by AND
        if inner.to_uppercase().contains(" AND ") {
            return DateValidity::Valid;
        }
        return DateValidity::Partial;
    }

    let tokens: Vec<&str> = rest.split_whitespace().collect();

    match tokens.as_slice() {
        // YYYY only
        [yr] => {
            if yr.len() == 4 && yr.chars().all(|c| c.is_ascii_digit()) {
                DateValidity::Valid
            } else if yr.chars().all(|c| c.is_ascii_digit()) && yr.len() < 4 {
                DateValidity::Partial
            } else {
                DateValidity::Invalid
            }
        }
        // MMM YYYY  or  DD MMM
        [a, b] => {
            let a_up = a.to_uppercase();
            let b_up = b.to_uppercase();
            let a_is_month = GEDCOM_MONTHS.contains(&a_up.as_str());
            let b_is_month = GEDCOM_MONTHS.contains(&b_up.as_str());
            let a_is_num = a.chars().all(|c| c.is_ascii_digit());
            let b_is_yr = b.len() == 4 && b.chars().all(|c| c.is_ascii_digit());

            if a_is_month && b_is_yr {
                DateValidity::Valid // MMM YYYY
            } else if a_is_num && a.len() <= 2 && b_is_month {
                DateValidity::Partial // DD MMM (missing year)
            } else if a_is_month {
                DateValidity::Partial // MMM + partial year
            } else {
                DateValidity::Invalid
            }
        }
        // DD MMM YYYY
        [day, mon, yr] => {
            let mon_up = mon.to_uppercase();
            let day_num = day.parse::<u32>().ok();
            let yr_num = yr.parse::<u32>().ok();

            if GEDCOM_MONTHS.contains(&mon_up.as_str())
                && day_num.is_some_and(|d| d >= 1 && d <= 31)
                && yr.len() == 4
                && yr_num.is_some()
            {
                DateValidity::Valid
            } else {
                DateValidity::Invalid
            }
        }
        _ => DateValidity::Invalid,
    }
}

/// Renders a small format hint row below a date input.
/// Shows validation state color + example format.
fn date_hint_row(validity: DateValidity) -> impl gpui::IntoElement {
    let (color, text) = match validity {
        DateValidity::Empty => (
            rgb(0x3E4451u32),
            "Ej: 15 MAR 1935 · MAR 1935 · 1935 · ABT 1920",
        ),
        DateValidity::Valid => (rgb(0x98C379u32), "✓ Fecha válida"),
        DateValidity::Partial => (rgb(0xE5C07Bu32), "⚠ Incompleta — añade mes o año"),
        DateValidity::Invalid => (rgb(0xE06C75u32), "✗ Formato inválido — Ej: 15 MAR 1935"),
    };
    div().text_xs().text_color(color).child(text)
}
