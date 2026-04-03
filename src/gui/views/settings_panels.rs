use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, View, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_db_panel(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let root_id = self.explorer.root_person_id.clone();
        let db_path = self.db_path.display().to_string();

        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(3.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.db_config),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(120.0))
                            .child(t.db_path_label),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(db_path),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(120.0))
                            .child(t.tree_root_label),
                    )
                    .child(
                        div()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(root_id),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_settings_tree_panel(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let _settings_field_w = gpui::px(320.0);
        let settings_root_input = self.fs.settings_root_input.clone();
        let tree_loading = self.tree.tree_loading;
        let people_lookup_loading = self.explorer.people_lookup_loading;

        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(3.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.family_tree),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .w(px(150.0))
                            .child(t.pedigree_depth),
                    )
                    .child(
                        button(theme, "−", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("depth_minus")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.tree.pedigree_depth > 3 {
                                    this.tree.pedigree_depth -= 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .w(px(20.0))
                            .text_center()
                            .child(format!("{}", self.tree.pedigree_depth)),
                    )
                    .child(
                        button(theme, "+", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("depth_plus")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.tree.pedigree_depth < 10 {
                                    this.tree.pedigree_depth += 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                    cx.notify();
                                }
                            })),
                    ),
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
                            .child(t.root_person_id_label),
                    )
                    .child(settings_root_input.clone())
                    .child(
                        button(
                            theme,
                            if tree_loading {
                                t.applying_root
                            } else {
                                t.apply_root
                            },
                            ButtonVariant::Primary,
                            ControlSize::Sm,
                            tree_loading || people_lookup_loading,
                        )
                        .id("apply_root_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.tree.tree_loading || this.explorer.people_lookup_loading {
                                return;
                            }
                            this.apply_root_from_settings(cx);
                        })),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_settings_actions_panel(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let people_lookup_loading = self.explorer.people_lookup_loading;

        div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel_muted)
            .rounded(px(3.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.section_actions),
            )
            .child(
                button(
                    theme,
                    if people_lookup_loading {
                        t.reloading_people
                    } else {
                        t.reload_people_list
                    },
                    ButtonVariant::Secondary,
                    ControlSize::Sm,
                    people_lookup_loading,
                )
                .id("reload_people_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.explorer.people_lookup_loading {
                        return;
                    }
                    this.load_people_lookup_async(false, cx);
                    let t2 = crate::gui::i18n::t(this.lang);
                    this.set_info(t2.reloading_people);
                    cx.notify();
                })),
            )
            .child(
                button(
                    theme,
                    "Show database in Finder",
                    ButtonVariant::Secondary,
                    ControlSize::Sm,
                    false,
                )
                .id("open_db_finder_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(parent) = this.db_path.parent() {
                        let _ = open::that_detached(parent);
                    }
                    cx.notify();
                })),
            )
            .child(
                button(
                    theme,
                    "Go to Tree",
                    ButtonVariant::Primary,
                    ControlSize::Sm,
                    false,
                )
                .id("go_tree_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(AppMessage::NavigateTo(View::Tree), cx);
                })),
            )
            .into_any_element()
    }
}
