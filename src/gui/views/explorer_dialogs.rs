use gpui::{FontWeight, div, prelude::*, px};

use crate::gui::messages::ExplorerMsg;
use crate::gui::theme::ThemeMode;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_person_confirm_dialog(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == ThemeMode::Win95;
        let has_delete_confirm = self.explorer.person_delete_confirm.is_some();
        if has_delete_confirm {
            let _confirm_pid = self
                .explorer
                .person_delete_confirm
                .clone()
                .unwrap_or_default();

            let yes_btn = w95_dialog_button_danger(theme, t.yes_delete)
                .id("confirm_delete_yes")
                .on_click(cx.listener(|this, _, _, cx| {
                    let pid = this
                        .explorer
                        .person_delete_confirm
                        .clone()
                        .unwrap_or_default();
                    this.handle_message(ExplorerMsg::DeletePerson(pid), cx);
                }));
            let no_btn = w95_dialog_button(theme, t.cancel)
                .id("confirm_delete_no")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(ExplorerMsg::DismissDeletePersonConfirm, cx);
                }));

            if is_win95 {
                use crate::gui::theme::w95_raised_bevel_wrap;
                let bevel = &theme.tokens.colors.bevel;
                let panel = w95_raised_bevel_wrap(
                    div()
                        .flex()
                        .flex_col()
                        .flex_grow()
                        .child(
                            // Title bar
                            div()
                                .w_full()
                                .h(px(20.0))
                                .px_1()
                                .bg(theme.tokens.colors.accent.default)
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.tokens.colors.text.inverse)
                                        .child("Confirmar"),
                                ),
                        )
                        .child(
                            div()
                                .p_3()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.primary)
                                        .child(t.delete_person_confirm),
                                )
                                .child(div().flex().gap_2().justify_end().child(yes_btn).child(no_btn)),
                        ),
                    bevel,
                )
                .id("person_confirm_panel")
                .w(px(280.0))
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()));

                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("person_del_backdrop")
                            .absolute()
                            .inset_0()
                            .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.15 })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(ExplorerMsg::DismissDeletePersonConfirm, cx);
                            })),
                    )
                    .child(div().relative().child(panel))
                    .into_any_element()
            } else {
                let panel = div()
                    .id("person_confirm_panel")
                    .w(px(280.0))
                    .p_3()
                    .bg(theme.tokens.colors.status.error.opacity(0.15))
                    .border_1()
                    .border_color(theme.tokens.colors.status.error.opacity(0.4))
                    .rounded(theme.corner(6.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.status.error)
                            .child(t.delete_person_confirm),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(yes_btn)
                            .child(no_btn),
                    );

                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("person_del_backdrop2")
                            .absolute()
                            .inset_0()
                            .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.4 })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(ExplorerMsg::DismissDeletePersonConfirm, cx);
                            })),
                    )
                    .child(div().relative().child(panel))
                    .into_any_element()
            }
        } else {
            div().into_any_element()
        }
    }

    pub(crate) fn render_rel_delete_confirm_dialog(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let t = i18n::t(self.lang);
        let rel_confirm = self.explorer.rel_delete_confirm.clone();
        let Some((ref _pid, ref rtype, ref rid)) = rel_confirm else {
            return div().into_any_element();
        };

        let rtype_label = match rtype.as_str() {
            "spouse" => "spouse",
            "child" => "child",
            "parent" => "parent",
            "father" => "father",
            "mother" => "mother",
            other => other,
        };
        let rel_name = detail
            .related_people
            .get(rid)
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| rid.clone());

        let is_win95 = theme.mode == ThemeMode::Win95;

        let cancel_btn = w95_dialog_button(theme, t.cancel)
            .id("confirm_unlink_no")
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(ExplorerMsg::DismissDeleteRelConfirm, cx);
            }));
        let unlink_btn = w95_dialog_button_danger(theme, t.yes_unlink)
            .id("confirm_unlink_yes")
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some((pid, rt, rid)) = this.explorer.rel_delete_confirm.clone() {
                    this.handle_message(
                        ExplorerMsg::DeleteRel {
                            person_id: pid,
                            relation_type: rt,
                            related_person_id: rid,
                        },
                        cx,
                    );
                }
            }));

        let panel = if is_win95 {
            use crate::gui::theme::w95_raised_bevel_wrap;
            let bevel = &theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow()
                    .child(
                        div()
                            .w_full()
                            .h(px(20.0))
                            .px_1()
                            .bg(theme.tokens.colors.accent.default)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.tokens.colors.text.inverse)
                                    .child("Desvincular familiar"),
                            )
                            .child(w95_titlebar_close_btn(theme).id("rel_confirm_title_x").on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.handle_message(ExplorerMsg::DismissDeleteRelConfirm, cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(
                                        t.delete_rel_confirm
                                            .replacen("{}", rtype_label, 1)
                                            .replacen("{}", &rel_name, 1),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .justify_end()
                                    .child(cancel_btn)
                                    .child(unlink_btn),
                            ),
                    ),
                bevel,
            )
            .id("rel_confirm_panel")
            .w(px(320.0))
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        } else {
            div()
                .id("rel_confirm_panel")
                .w(px(320.0))
                .p_4()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.strong)
                .rounded(theme.corner(8.0))
                .when(!reduce_fx, |d| d.shadow_lg())
                .flex()
                .flex_col()
                .gap_3()
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.tokens.colors.text.primary)
                        .child("Desvincular familiar"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(
                            t.delete_rel_confirm
                                .replacen("{}", rtype_label, 1)
                                .replacen("{}", &rel_name, 1),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .justify_end()
                        .child(cancel_btn)
                        .child(unlink_btn),
                )
        };

        let backdrop_alpha = if is_win95 { 0.15 } else { 0.4 };
        let backdrop = div()
            .id("rel_confirm_backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: backdrop_alpha })
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(ExplorerMsg::DismissDeleteRelConfirm, cx);
            }));

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(backdrop)
            .child(div().relative().child(panel))
            .into_any_element()
    }
}

// ── W95 dialog helpers ────────────────────────────────────────────────────────

pub(crate) fn w95_dialog_button(theme: &crate::gui::theme::AppTheme, label: &'static str) -> gpui::Div {
    use crate::gui::theme::w95_raised_bevel_wrap;
    let bevel = &theme.tokens.colors.bevel;
    w95_raised_bevel_wrap(
        div()
            .flex()
            .flex_grow()
            .items_center()
            .justify_center()
            .px_3()
            .py_1()
            .text_xs()
            .text_color(theme.tokens.colors.text.primary)
            .child(label),
        bevel,
    )
    .min_w(px(70.0))
    .cursor_pointer()
}

pub(crate) fn w95_dialog_button_danger(theme: &crate::gui::theme::AppTheme, label: &'static str) -> gpui::Div {
    use crate::gui::theme::w95_raised_bevel_wrap;
    let bevel = &theme.tokens.colors.bevel;
    w95_raised_bevel_wrap(
        div()
            .flex()
            .flex_grow()
            .items_center()
            .justify_center()
            .px_3()
            .py_1()
            .text_xs()
            .text_color(theme.tokens.colors.status.error)
            .child(label),
        bevel,
    )
    .min_w(px(70.0))
    .cursor_pointer()
}

pub(crate) fn w95_titlebar_close_btn(theme: &crate::gui::theme::AppTheme) -> gpui::Div {
    use crate::gui::theme::w95_raised_bevel_wrap;
    let bevel = &theme.tokens.colors.bevel;
    w95_raised_bevel_wrap(
        div()
            .flex()
            .flex_grow()
            .items_center()
            .justify_center()
            .text_size(px(9.0))
            .line_height(px(9.0))
            .text_color(theme.tokens.colors.text.primary)
            .child("✕"),
        bevel,
    )
    .w(px(16.0))
    .h(px(14.0))
    .flex_shrink_0()
    .overflow_hidden()
    .cursor_pointer()
}
