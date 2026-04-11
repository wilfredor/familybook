use gpui::{App, Entity, FontWeight, IntoElement, Window, div, prelude::*, px};

use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::{w95_raised_bevel_wrap};
// Re-export types so that other modules importing from `person_form` continue to work.
use crate::gui::views::person_form_extra_sections::{
    render_dup_section, render_form_footer, render_save_feedback,
};
use crate::gui::views::person_form_sections::{
    render_birth_section, render_death_section, render_living_row,
};
pub(crate) use crate::gui::views::person_form_types::{
    DateValidity, FormContext, FormSaveState, PersonFormState, validate_date,
};

// ---------------------------------------------------------------------------
// GpuiRoot modal renders
// ---------------------------------------------------------------------------

impl GpuiRoot {
    /// Full-screen overlay modal. Call when person_form.is_some().
    pub(crate) fn render_person_form_modal(&self, root: &Entity<Self>, window: &mut Window, cx: &App) -> gpui::AnyElement {
        let t = i18n::t(self.lang);
        let Some(state) = self.explorer.person_form.as_ref() else {
            return div().into_any_element();
        };

        let header_label = state.context.header_label().to_string();
        let context_person_name: Option<String> = match &state.context {
            FormContext::AsSpouseOf(pid)
            | FormContext::AsChildOf(pid)
            | FormContext::AsSonOf(pid)
            | FormContext::AsDaughterOf(pid)
            | FormContext::AsParentOf(pid)
            | FormContext::AsFatherOf(pid)
            | FormContext::AsMotherOf(pid) => self
                .explorer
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

        // Collect inputs early (before mutable borrows via cx)
        let given_name_input = self.explorer.pf_given_name.clone();
        let surname_input = self.explorer.pf_surname.clone();
        let birth_date_input = self.explorer.pf_birth_date.clone();
        let birth_place_input = self.explorer.pf_birth_place.clone();
        let death_date_input = self.explorer.pf_death_date.clone();
        let death_place_input = self.explorer.pf_death_place.clone();

        let birth_date_raw = self.explorer.pf_birth_date.read(cx).content().to_string();
        let death_date_raw = self.explorer.pf_death_date.read(cx).content().to_string();
        let birth_date_validity = validate_date(&birth_date_raw);
        let death_date_validity = validate_date(&death_date_raw);

        // Clone theme colors/values needed for the card shell (used after mutable borrows)
        let is_win95 = self.theme.mode == crate::gui::theme::ThemeMode::Win95;
        let reduce_fx = self.theme.reduce_effects;
        // Capture drag pos before mutable borrows
        let pf_drag_pos = self.layout.person_form_drag.pos;
        let bg_overlay = if is_win95 {
            gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.15 }
        } else {
            self.theme.tokens.colors.bg.overlay
        };
        let bg_app = if is_win95 {
            self.theme.tokens.colors.bevel.face
        } else {
            self.theme.tokens.colors.bg.app
        };
        let border_default = if is_win95 {
            self.theme.tokens.colors.bevel.dark_shadow
        } else {
            self.theme.tokens.colors.border.default
        };
        let bg_panel = if is_win95 {
            self.theme.tokens.colors.bevel.face
        } else {
            self.theme.tokens.colors.bg.panel
        };
        let border_border = border_default;
        let text_muted = self.theme.tokens.colors.text.muted;
        let text_disabled = self.theme.tokens.colors.text.disabled;

        // Section renders (using &self and window.listener_for)
        let living_row = render_living_row(&self.theme, living, root, window);
        let gender_row = self.render_pf_gender_row(root, window, &gender);
        let birth_section = render_birth_section(
            &self.theme,
            birth_date_input.into_any_element(),
            birth_place_input.into_any_element(),
            birth_date_validity,
            birth_open,
            t.fact_birth,
            root,
            window,
        );
        let death_section = render_death_section(
            &self.theme,
            death_date_input.into_any_element(),
            death_place_input.into_any_element(),
            death_date_validity,
            death_open,
            living,
            t.fact_death,
            root,
            window,
        );
        let dup_section = render_dup_section(
            &self.theme,
            &dup_state,
            override_ids,
            t.not_dup,
            t.possible_dups,
            root,
            window,
        );
        let save_feedback = render_save_feedback(&self.theme, &save_state);
        let footer = render_form_footer(
            &self.theme,
            is_saving,
            save_success,
            t.save,
            t.saving,
            t.find_duplicates,
            root,
            window,
        );
        let header = self.render_pf_modal_header(root, window, &header_label, context_person_name);

        let basic_section = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(text_disabled)
                    .child(t.section_basic_info),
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
                            .text_color(text_muted)
                            .child(t.given_names_label),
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
                            .text_color(text_muted)
                            .child(t.surnames_label),
                    )
                    .child(surname_input),
            );

        // ── Modal card ──────────────────────────────────────────────────────
        let panel_element: gpui::AnyElement = if is_win95 {
            let bevel = &self.theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .flex_grow()
                    .child(header)
                    .child(
                        div()
                            .id("pf-body")
                            .overflow_scroll()
                            .scrollbar_width(px(16.0))
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .max_h(px(500.0))
                            .child(basic_section)
                            .child(div().h(px(1.0)).w_full().bg(border_border))
                            .child(birth_section)
                            .child(death_section)
                            .child(dup_section)
                            .child(save_feedback),
                    )
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .bg(bg_panel)
                            .border_t_1()
                            .border_color(border_default)
                            .child(footer),
                    ),
                bevel,
            )
            .max_w(px(480.0))
            .w_full()
            .into_any_element()
        } else {
            div()
                .max_w(px(480.0))
                .w_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .border_1()
                .border_color(border_default)
                .rounded(self.theme.corner(8.0))
                .when(!reduce_fx, |d| d.shadow_lg())
                .overflow_hidden()
                .child(header)
                .child(
                    div()
                        .id("pf-body")
                        .overflow_scroll()
                        .scrollbar_width(px(8.0))
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .max_h(px(500.0))
                        .child(basic_section)
                        .child(div().h(px(1.0)).w_full().bg(border_border))
                        .child(birth_section)
                        .child(death_section)
                        .child(dup_section)
                        .child(save_feedback),
                )
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .bg(bg_panel)
                        .border_t_1()
                        .border_color(border_default)
                        .child(footer),
                )
                .into_any_element()
        };

        let on_pf_move = window.listener_for(root, |this, event: &gpui::MouseMoveEvent, _window, cx| {
            if this.layout.person_form_drag.dragging {
                let (ox, oy) = this.layout.person_form_drag.drag_offset;
                let new_x = f32::from(event.position.x) - ox;
                let new_y = f32::from(event.position.y) - oy;
                this.layout.person_form_drag.pos = Some((new_x, new_y));
                cx.notify();
            }
        });
        let on_pf_up = window.listener_for(root, |this, _event: &gpui::MouseUpEvent, _window, cx| {
            if this.layout.person_form_drag.dragging {
                this.layout.person_form_drag.dragging = false;
                cx.notify();
            }
        });

        let outer = div()
            .absolute()
            .inset_0()
            .id("pf-overlay")
            .bg(bg_overlay)
            .on_mouse_move(on_pf_move)
            .on_mouse_up(gpui::MouseButton::Left, on_pf_up);

        if let Some((px_val, py_val)) = pf_drag_pos {
            outer
                .child(
                    div()
                        .absolute()
                        .left(px(px_val))
                        .top(px(py_val))
                        .child(panel_element),
                )
                .into_any_element()
        } else {
            outer
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .px_2()
                        .child(panel_element),
                )
                .into_any_element()
        }
    }

    fn render_pf_modal_header(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        header_label: &str,
        context_person_name: Option<String>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let header_label = header_label.to_string();

        if is_win95 {
            use crate::gui::views::explorer_dialogs::w95_titlebar_close_btn;
            let title = if let Some(ref pname) = context_person_name {
                format!("{header_label} — {pname}")
            } else {
                header_label
            };
            div()
                .w_full()
                .h(px(20.0))
                .px_1()
                .bg(theme.tokens.colors.accent.default)
                .flex()
                .items_center()
                .justify_between()
                .cursor_grab()
                .on_mouse_down(gpui::MouseButton::Left, window.listener_for(root, |this, event: &gpui::MouseDownEvent, window, cx| {
                    let panel_w = 480.0_f32;
                    let panel_h = 560.0_f32;
                    let drag = &mut this.layout.person_form_drag;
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
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.tokens.colors.text.inverse)
                        .child(title),
                )
                .child(
                    w95_titlebar_close_btn(theme)
                        .id("pf-close-x")
                        .on_click(window.listener_for(root, |this, _, window, cx| {
                            this.close_person_form(cx);
                            window.remove_window();
                        })),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_4()
                .py_2()
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .bg(theme.tokens.colors.bg.panel)
                .cursor_grab()
                .on_mouse_down(gpui::MouseButton::Left, window.listener_for(root, |this, event: &gpui::MouseDownEvent, window, cx| {
                    let panel_w = 480.0_f32;
                    let panel_h = 560.0_f32;
                    let drag = &mut this.layout.person_form_drag;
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
                                    .text_color(theme.tokens.colors.accent.default)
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
                        .hover(|h| h.text_color(theme.tokens.colors.status.error))
                        .child("✕")
                        .on_click(window.listener_for(root, |this, _, window, cx| {
                            this.close_person_form(cx);
                            window.remove_window();
                        })),
                )
                .into_any_element()
        }
    }

    fn render_pf_gender_row(&self, root: &Entity<Self>, window: &mut Window, gender: &str) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let gender_m = gender == "M";
        let gender_f = gender == "F";
        let gender_u = gender == "U";
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        if is_win95 {
            use crate::gui::ui::forms::radio;

            let radio_m = radio(theme, gender_m, t.male)
                .id("pf-gender-m")
                .cursor_pointer()
                .on_click(window.listener_for(root, |this, _, _, cx| {
                    if let Some(s) = &mut this.explorer.person_form {
                        s.gender = "M".to_string();
                    }
                    cx.notify();
                }));

            let radio_f = radio(theme, gender_f, t.female)
                .id("pf-gender-f")
                .cursor_pointer()
                .on_click(window.listener_for(root, |this, _, _, cx| {
                    if let Some(s) = &mut this.explorer.person_form {
                        s.gender = "F".to_string();
                    }
                    cx.notify();
                }));

            let radio_u = radio(theme, gender_u, t.gender_unknown)
                .id("pf-gender-u")
                .cursor_pointer()
                .on_click(window.listener_for(root, |this, _, _, cx| {
                    if let Some(s) = &mut this.explorer.person_form {
                        s.gender = "U".to_string();
                    }
                    cx.notify();
                }));

            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(radio_m)
                .child(radio_f)
                .child(radio_u)
                .into_any_element()
        } else {
            div()
                .flex()
                .gap_1()
                .child(
                    div()
                        .id("pf-gender-m")
                        .px_2()
                        .py_0p5()
                        .border_1()
                        .rounded(theme.corner(4.0))
                        .text_xs()
                        .cursor_pointer()
                        .border_color(if gender_m {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.border.default
                        })
                        .bg(if gender_m {
                            theme.tokens.colors.bg.selected
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .text_color(if gender_m {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(t.male)
                        .on_click(window.listener_for(root, |this, _, _, cx| {
                            if let Some(s) = &mut this.explorer.person_form {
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
                        .rounded(theme.corner(4.0))
                        .text_xs()
                        .cursor_pointer()
                        .border_color(if gender_f {
                            theme.tokens.colors.tech.code_inline
                        } else {
                            theme.tokens.colors.border.default
                        })
                        .bg(if gender_f {
                            theme.tokens.colors.bg.selected
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .text_color(if gender_f {
                            theme.tokens.colors.tech.code_inline
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(t.female)
                        .on_click(window.listener_for(root, |this, _, _, cx| {
                            if let Some(s) = &mut this.explorer.person_form {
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
                        .rounded(theme.corner(4.0))
                        .text_xs()
                        .cursor_pointer()
                        .border_color(if gender_u {
                            theme.tokens.colors.status.success
                        } else {
                            theme.tokens.colors.border.default
                        })
                        .bg(if gender_u {
                            theme.tokens.colors.status.success.opacity(0.1)
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .text_color(if gender_u {
                            theme.tokens.colors.status.success
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(t.gender_unknown)
                        .on_click(window.listener_for(root, |this, _, _, cx| {
                            if let Some(s) = &mut this.explorer.person_form {
                                s.gender = "U".to_string();
                            }
                            cx.notify();
                        })),
                )
                .into_any_element()
        }
    }
}
