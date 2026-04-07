use gpui::{div, prelude::*, px};

use crate::gui::messages::ExplorerMsg;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_person_confirm_dialog(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let has_delete_confirm = self.explorer.person_delete_confirm.is_some();
        if has_delete_confirm {
            let _confirm_pid = self
                .explorer
                .person_delete_confirm
                .clone()
                .unwrap_or_default();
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
                                .child(t.yes_delete)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let pid = this
                                        .explorer
                                        .person_delete_confirm
                                        .clone()
                                        .unwrap_or_default();
                                    this.handle_message(ExplorerMsg::DeletePerson(pid), cx);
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
                                .child(t.cancel)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.handle_message(
                                        ExplorerMsg::DismissDeletePersonConfirm,
                                        cx,
                                    );
                                })),
                        ),
                )
                .into_any_element()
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

        let panel = div()
            .id("rel_confirm_panel")
            .w(px(320.0))
            .p_4()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.strong)
            .rounded(px(8.0))
            .shadow_lg()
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
                    .child(
                        div()
                            .id("confirm_unlink_no")
                            .px_3()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.app)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .cursor_pointer()
                            .rounded(px(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(t.cancel)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(ExplorerMsg::DismissDeleteRelConfirm, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("confirm_unlink_yes")
                            .px_3()
                            .py_1()
                            .bg(theme.tokens.colors.status.error)
                            .text_xs()
                            .text_color(theme.tokens.colors.text.inverse)
                            .cursor_pointer()
                            .rounded(px(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.status.error.opacity(0.8)))
                            .child(t.yes_unlink)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some((pid, rt, rid)) =
                                    this.explorer.rel_delete_confirm.clone()
                                {
                                    this.handle_message(
                                        ExplorerMsg::DeleteRel {
                                            person_id: pid,
                                            relation_type: rt,
                                            related_person_id: rid,
                                        },
                                        cx,
                                    );
                                }
                            })),
                    ),
            );

        let backdrop = div()
            .id("rel_confirm_backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.4,
            })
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
