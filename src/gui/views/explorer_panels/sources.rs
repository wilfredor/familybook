use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::SourcesMsg,
};
use crate::gui::ui::buttons::{button, ButtonVariant, ControlSize};

impl GpuiRoot {
    pub(crate) fn render_sources_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_error = theme.tokens.colors.status.error;

        let person_id = self.explorer.selected_person_id.clone().unwrap_or_default();

        fn confidence_color(conf: &str) -> u32 {
            match conf {
                "high" | "primary" => 0x10B981,
                "low" => 0xEF4444,
                _ => 0xF59E0B,
            }
        }

        fn type_icon(source_type: &str) -> &'static str {
            match source_type {
                "book" => "📖",
                "website" => "🌐",
                "certificate" => "📜",
                "census" => "📋",
                "newspaper" => "📰",
                "oral" => "🗣",
                "photograph" => "🖼",
                "archive" => "🗄",
                _ => "📄",
            }
        }

        let source_count = self.explorer.person_sources.len();
        let pid_add = person_id.clone();

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let bevel = &theme.tokens.colors.bevel;
        let mut scol = {
            use crate::gui::theme::apply_raised_bevel_w95;
            let base = div()
                .p_3()
                .bg(if is_win95 { bevel.face } else { c_panel })
                .border_color(c_border)
                .mb_2()
                .flex()
                .flex_col()
                .gap_1();
            if is_win95 { apply_raised_bevel_w95(base, bevel) } else { base }
        };

        // Section header: label + count + add button
        scol = scol.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_1()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(c_muted)
                        .child(t.sources_tab),
                )
                .when(source_count > 0, |d| {
                    d.child(
                        div()
                            .px_1()
                            .rounded(theme.corner(3.0))
                            .bg(c_border)
                            .text_size(px(9.0))
                            .text_color(c_dis)
                            .child(format!("{source_count}")),
                    )
                })
                .child(
                    button(theme, t.source_add, ButtonVariant::Subtle, ControlSize::Xs, false)
                        .id("source_add_btn_header")
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    SourcesMsg::AddPersonSource(pid_add.clone()),
                                    cx,
                                );
                            }),
                        ),
                ),
        );

        if self.explorer.person_sources.is_empty() {
            scol = scol.child(
                div()
                    .py_2()
                    .text_xs()
                    .text_color(c_dis)
                    .child(t.source_empty),
            );
        } else {
            for source in self.explorer.person_sources.iter() {
                let title = source.title.clone();
                let sk_edit = source.source_key.clone();
                let sk_del = source.source_key.clone();
                let pid_edit = person_id.clone();
                let pid_del = person_id.clone();
                let conf = source.confidence.clone();
                let cc = gpui::Hsla::from(gpui::rgb(confidence_color(&conf)));
                let icon = type_icon(&source.source_type);
                let meta = {
                    let mut parts = Vec::new();
                    if let Some(a) = &source.author {
                        parts.push(a.clone());
                    }
                    if let Some(y) = source.year_published {
                        parts.push(y.to_string());
                    }
                    parts.join(" · ")
                };
                let linked = source.linked_fact_count;

                let source_row =
                    // Source card
                    div()
                        .pl_2()
                        .pr_1()
                        .py_1()
                        .mb_0p5()
                        .rounded(theme.corner(3.0))
                        .border_l_2()
                        .border_color(cc)
                        .hover(|h| h.bg(c_border.opacity(0.3)))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(div().text_xs().text_color(c_dis).child(icon))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_secondary)
                                        .child(title),
                                )
                                .when(linked > 0, |d| {
                                    d.child(
                                        div()
                                            .px_1()
                                            .py_0p5()
                                            .rounded(theme.corner(3.0))
                                            .bg(c_accent.opacity(0.1))
                                            .text_size(px(9.0))
                                            .text_color(c_accent)
                                            .child(format!("{linked} facts")),
                                    )
                                })
                                .child(
                                    // Confidence pill
                                    div()
                                        .px_1()
                                        .py_0p5()
                                        .rounded(theme.corner(3.0))
                                        .bg(cc.opacity(0.12))
                                        .text_size(px(9.0))
                                        .text_color(cc)
                                        .child(match conf.as_str() {
                                            "high" => t.source_confidence_high,
                                            "primary" => t.source_confidence_primary,
                                            "low" => t.source_confidence_low,
                                            _ => t.source_confidence_medium,
                                        }),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "src-edit-{}",
                                            &sk_edit
                                        )))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(theme.corner(3.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .cursor_pointer()
                                        .hover(|h| {
                                            h.text_color(c_accent).bg(c_accent.opacity(0.08))
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::EditPersonSource {
                                                        person_id: pid_edit.clone(),
                                                        source_key: sk_edit.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("✎"),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "src-del-{}",
                                            &sk_del
                                        )))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(theme.corner(3.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .cursor_pointer()
                                        .hover(|h| h.text_color(c_error).bg(c_error.opacity(0.08)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::ConfirmDeletePersonSource {
                                                        person_id: pid_del.clone(),
                                                        source_key: sk_del.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("✕"),
                                ),
                        )
                        .when(!meta.is_empty(), |d| {
                            d.child(div().text_size(px(10.0)).text_color(c_dis).child(meta))
                        });
                scol = scol.child(source_row);
            }
        }

        scol.into_any_element()
    }

    /// Source editor modal.
    pub(crate) fn render_source_editor(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.explorer.source_editor.open {
            return div().into_any_element();
        }
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_accent = theme.tokens.colors.accent.default;
        let c_error = theme.tokens.colors.status.error;
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        let person_id = self.explorer.selected_person_id.clone().unwrap_or_default();
        let source_key = self
            .explorer
            .source_editor
            .editing_key
            .clone()
            .unwrap_or_else(|| {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                format!("local-src-{}-{}", &person_id, ts)
            });

        let source_type = self.explorer.source_editor.source_type.clone();
        let confidence = self.explorer.source_editor.confidence.clone();
        let is_editing = self.explorer.source_editor.editing_key.is_some();
        let sk_save = source_key.clone();
        let pid_save = person_id.clone();
        let _st_save = source_type.clone();
        let _co_save = confidence.clone();

        // Type options
        let type_opts: &[(&str, &str)] = &[
            ("unknown", t.source_type_unknown),
            ("book", t.source_type_book),
            ("website", t.source_type_website),
            ("certificate", t.source_type_certificate),
            ("census", t.source_type_census),
            ("newspaper", t.source_type_newspaper),
            ("oral", t.source_type_oral),
            ("photograph", t.source_type_photograph),
            ("archive", t.source_type_archive),
            ("other", t.source_type_other),
        ];

        let conf_opts: &[(&str, &str)] = &[
            ("low", t.source_confidence_low),
            ("medium", t.source_confidence_medium),
            ("high", t.source_confidence_high),
            ("primary", t.source_confidence_primary),
        ];

        let mut type_row = div().flex().flex_row().flex_wrap().gap_1();
        for (val, label) in type_opts {
            let v = val.to_string();
            let sel = source_type == v;
            let vc = v.clone();
            type_row = type_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if sel { c_accent } else { c_border })
                    .text_color(if sel { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(SourcesMsg::SetSourceType(vc.clone()), cx);
                        }),
                    )
                    .child(*label),
            );
        }

        let mut conf_row = div().flex().flex_row().gap_1();
        for (val, label) in conf_opts {
            let v = val.to_string();
            let sel = confidence == v;
            let vc = v.clone();
            conf_row = conf_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if sel { c_accent } else { c_border })
                    .text_color(if sel { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(SourcesMsg::SetSourceConfidence(vc.clone()), cx);
                        }),
                    )
                    .child(*label),
            );
        }

        // Fact links section
        let fact_types = [
            "birth",
            "death",
            "marriage",
            "residence",
            "occupation",
            "immigration",
            "naturalization",
            "other",
        ];
        let linked_types: std::collections::HashSet<String> = self
            .explorer
            .source_editor
            .fact_links
            .iter()
            .filter_map(|fl| fl.fact_type.clone())
            .collect();
        let mut fact_link_row = div().flex().flex_row().flex_wrap().gap_1();
        for ft in &fact_types {
            let ft_s = ft.to_string();
            let is_linked = linked_types.contains(ft_s.as_str());
            let ft_c = ft_s.clone();
            fact_link_row = fact_link_row.child(
                div()
                    .px_2()
                    .py_0p5()
                    .text_size(px(10.0))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_linked { c_accent } else { c_border })
                    .text_color(if is_linked { c_accent } else { c_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                SourcesMsg::ToggleFactLink {
                                    fact_type: ft_c.clone(),
                                },
                                cx,
                            );
                        }),
                    )
                    .child(ft_s.clone()),
            );
        }

        // Library search
        let lib_query_input = self.explorer.source_editor.library_query_input.clone();
        let lib_query = lib_query_input.read(cx).content().to_string();
        let lib_query_run = lib_query.clone();

        let source_title_text = if is_editing { t.source_edit } else { t.source_add };

        let save_btn = {
            button(theme, t.source_save, ButtonVariant::Primary, ControlSize::Sm, false)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        let form = this.collect_source_form(cx);
                        this.handle_message(
                            SourcesMsg::SavePersonSource {
                                person_id: pid_save.clone(),
                                source_key: sk_save.clone(),
                                form,
                            },
                            cx,
                        );
                    }),
                )
        };
        let cancel_btn = {
            button(theme, t.source_cancel, ButtonVariant::Secondary, ControlSize::Sm, false)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.handle_message(SourcesMsg::CancelPersonSource, cx);
                    }),
                )
        };
        let save_to_lib_btn = {
            button(theme, t.source_save_to_library, ButtonVariant::Ghost, ControlSize::Sm, false)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.handle_message(SourcesMsg::SaveSourceToLibrary, cx);
                    }),
                )
        };
        let btn_row = div()
            .flex()
            .flex_row()
            .gap_2()
            .justify_end()
            .pt_2()
            .child(save_to_lib_btn)
            .child(cancel_btn)
            .child(save_btn);

        let form_content = div()
            .id("source-editor-modal")
            .w(px(540.0))
            .max_h(px(720.0))
            .overflow_scroll()
            .flex()
            .flex_col()
            .gap_2()
            // Title
            .child(self.explorer.source_editor.title_input.clone())
            // Type
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.source_type_label),
            )
            .child(type_row)
            // Author / Publisher / Year
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(self.explorer.source_editor.author_input.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.explorer.source_editor.publisher_input.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .child(self.explorer.source_editor.year_input.clone()),
                    ),
            )
            // URL / Page
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(self.explorer.source_editor.url_input.clone()),
                    )
                    .child(
                        div()
                            .w(px(130.0))
                            .child(self.explorer.source_editor.page_input.clone()),
                    ),
            )
            // Repository / Date accessed
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(self.explorer.source_editor.repository_input.clone()),
                    )
                    .child(
                        div()
                            .w(px(140.0))
                            .child(self.explorer.source_editor.date_accessed_input.clone()),
                    ),
            )
            // Confidence
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.source_confidence_label),
            )
            .child(conf_row)
            // Linked facts
            .when(is_editing, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c_muted)
                        .child(t.source_linked_facts),
                )
                .child(fact_link_row)
            })
            // Notes
            .child(
                div()
                    .h(px(60.0))
                    .child(self.explorer.source_editor.notes_input.clone()),
            )
            // Library search
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(c_border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(c_muted).child(t.source_library))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(div().flex_1().child(lib_query_input.clone()))
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .text_xs()
                                    .text_color(c_accent)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                SourcesMsg::SearchSourceLibrary(
                                                    lib_query_run.clone(),
                                                ),
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("🔍"),
                            ),
                    )
                    .children(self.explorer.source_editor.library_results.iter().map(
                        |lr| {
                            let lk = lr.library_key.clone();
                            let lt = lr.title.clone();
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .py_0p5()
                                .child(
                                    div().flex_1().text_xs().text_color(c_muted).child(lt),
                                )
                                .child(
                                    div()
                                        .px_1()
                                        .text_size(px(10.0))
                                        .text_color(c_accent)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::ImportFromLibrary(
                                                        lk.clone(),
                                                    ),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(t.source_import_from_library),
                                )
                        },
                    )),
            )
            // Error
            .when_some(self.explorer.source_editor.error.clone(), |d, err| {
                d.child(div().text_xs().text_color(c_error).child(err))
            })
            // Buttons
            .child(btn_row);

        let inner_dialog: gpui::Div = if is_win95 {
            use crate::gui::theme::apply_raised_bevel_w95;
            use crate::gui::views::explorer_dialogs::w95_titlebar_close_btn;
            let bevel = &theme.tokens.colors.bevel;
            apply_raised_bevel_w95(
                div()
                    .w(px(540.0))
                    .flex()
                    .flex_col()
                    .bg(bevel.face),
                bevel,
            )
            .child(
                div()
                    .w_full()
                    .h(px(18.0))
                    .bg(theme.tokens.colors.accent.default)
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(3.0))
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.0))
                            .text_color(theme.tokens.colors.bevel.white)
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(source_title_text),
                    )
                    .child(
                        w95_titlebar_close_btn(theme)
                            .id("source_editor_close_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(SourcesMsg::CancelPersonSource, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form_content),
            )
        } else {
            div()
                .w(px(540.0))
                .bg(c_panel)
                .border_1()
                .border_color(c_border)
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_muted)
                        .child(source_title_text),
                )
                .child(form_content)
        };

        div()
            .absolute()
            .inset_0()
            .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: if is_win95 { 0.15 } else { 0.5 } })
            .flex()
            .items_center()
            .justify_center()
            .child(inner_dialog)
            .into_any_element()
    }

    pub(crate) fn render_source_delete_confirm_overlay(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        use crate::gui::views::explorer_dialogs::{w95_dialog_button, w95_dialog_button_danger, w95_titlebar_close_btn};
        let Some((ref pid, ref sk)) = self.explorer.source_delete_confirm else {
            return div().into_any_element();
        };
        let pid_yes = pid.clone();
        let sk_yes = sk.clone();
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        let panel = if is_win95 {
            use crate::gui::theme::w95_raised_bevel_wrap;
            let bevel = &theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(18.0))
                            .bg(theme.tokens.colors.accent.default)
                            .flex()
                            .flex_row()
                            .items_center()
                            .px(px(3.0))
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.tokens.colors.bevel.white)
                                    .child(t.source_delete_confirm),
                            )
                            .child(
                                w95_titlebar_close_btn(theme)
                                    .id("src_del_confirm_x")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.source_delete_confirm = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .p(px(12.0))
                            .flex()
                            .gap_1()
                            .justify_end()
                            .child(
                                w95_dialog_button_danger(theme, t.yes_delete)
                                    .id("src_del_confirm_yes")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.handle_message(
                                            SourcesMsg::DeletePersonSource {
                                                person_id: pid_yes.clone(),
                                                source_key: sk_yes.clone(),
                                            },
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                w95_dialog_button(theme, t.cancel)
                                    .id("src_del_confirm_no")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.source_delete_confirm = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
                bevel,
            )
            .w(px(280.0))
            .id("src_del_confirm_panel")
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        } else {
            div()
                .id("src_del_confirm_panel")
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
                        .child(t.source_delete_confirm),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            div()
                                .id("src_del_confirm_yes")
                                .px_3().py_1()
                                .bg(theme.tokens.colors.status.error)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .rounded(theme.corner(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        SourcesMsg::DeletePersonSource {
                                            person_id: pid_yes.clone(),
                                            source_key: sk_yes.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child(t.yes_delete),
                        )
                        .child(
                            div()
                                .id("src_del_confirm_no")
                                .px_3().py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .rounded(theme.corner(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explorer.source_delete_confirm = None;
                                    cx.notify();
                                }))
                                .child(t.cancel),
                        ),
                )
        };

        let backdrop_alpha = if is_win95 { 0.15 } else { 0.5 };
        div()
            .id("src_del_overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("src_del_backdrop")
                    .absolute()
                    .inset_0()
                    .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: backdrop_alpha })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.explorer.source_delete_confirm = None;
                        cx.notify();
                    })),
            )
            .child(div().relative().child(panel))
            .into_any_element()
    }

}
