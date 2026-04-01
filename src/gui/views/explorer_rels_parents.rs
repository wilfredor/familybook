use gpui::{IntoElement, div, prelude::*};

use crate::gui::GpuiRoot;

impl GpuiRoot {
    pub(crate) fn render_rels_parents_header(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let pid_add = current_pid.clone();
        let pid_add2 = current_pid.clone();
        let pid_link = current_pid.clone();

        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.parents_section),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        crate::gui::ui::primitives::button(
                            theme,
                            "+ Vincular",
                            crate::gui::ui::primitives::ButtonVariant::Subtle,
                            crate::gui::ui::primitives::ControlSize::Xs,
                            false,
                        )
                        .id("link_parent_btn")
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.open_rel_link_mode(pid_link.clone(), "parent", window, cx);
                            },
                        )),
                    )
                    .child(
                        crate::gui::ui::primitives::button(
                            theme,
                            "+ Padre",
                            crate::gui::ui::primitives::ButtonVariant::Primary,
                            crate::gui::ui::primitives::ControlSize::Xs,
                            false,
                        )
                        .id("add_father_btn")
                        .on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.open_person_form(
                                    crate::gui::views::person_form::FormContext::AsFatherOf(
                                        pid_add.clone(),
                                    ),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        crate::gui::ui::primitives::button(
                            theme,
                            "+ Madre",
                            crate::gui::ui::primitives::ButtonVariant::Primary,
                            crate::gui::ui::primitives::ControlSize::Xs,
                            false,
                        )
                        .id("add_mother_btn")
                        .on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.open_person_form(
                                    crate::gui::views::person_form::FormContext::AsMotherOf(
                                        pid_add2.clone(),
                                    ),
                                    cx,
                                );
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_rels_parents_link_panel(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        self.render_rel_link_panel(detail, "parent", "pc", "cancel_parent_link", cx)
    }

    pub(crate) fn render_rels_parents_rows(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let current_pid = detail.person.person_id.clone();
        let fs_connected = self.fs.fs_connected;
        let spinner_frame = crate::gui::SPINNER_FRAMES
            [(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
        let syncing_ids = &self.sync.syncing_person_ids;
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

        let mut rows_col = div().flex().flex_col().gap_1();

        if all_parents.is_empty() {
            rows_col = rows_col.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.border.default)
                    .child(t.no_parents),
            );
        }
        for r in all_parents.iter().take(4) {
            rows_col = rows_col.child(self.render_rel_person_row(
                detail, r, &current_pid, "parent", fs_connected, spinner_frame, syncing_ids, cx,
            ));
        }

        rows_col.into_any_element()
    }
}
