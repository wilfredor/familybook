use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::SourcesMsg,
};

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

        let mut scol = div()
            .p_3()
            .bg(c_panel)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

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
                    div()
                        .id("source_add_btn_header")
                        .px_2()
                        .py_0p5()
                        .rounded(theme.corner(3.0))
                        .border_1()
                        .border_color(c_accent.opacity(0.4))
                        .text_size(px(10.0))
                        .text_color(c_accent)
                        .cursor_pointer()
                        .hover(|h| h.bg(c_accent.opacity(0.08)))
                        .child(t.source_add)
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

                let confirm_del = self
                    .explorer
                    .source_delete_confirm
                    .as_ref()
                    .map(|(_, k)| k == &sk_del)
                    .unwrap_or(false);

                let nk_yes = sk_del.clone();
                let pid_yes = pid_del.clone();
                let nk_confirm_no = sk_del.clone();

                let source_row = if confirm_del {
                    div()
                        .rounded(theme.corner(4.0))
                        .border_1()
                        .border_color(c_error.opacity(0.5))
                        .bg(c_error.opacity(0.06))
                        .p_2()
                        .mb_0p5()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_error)
                                .child(t.source_delete_confirm),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.corner(3.0))
                                        .bg(c_error)
                                        .text_xs()
                                        .text_color(gpui::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 1.0,
                                            a: 1.0,
                                        })
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    SourcesMsg::DeletePersonSource {
                                                        person_id: pid_yes.clone(),
                                                        source_key: nk_yes.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(t.yes_delete),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.corner(3.0))
                                        .border_1()
                                        .border_color(c_border)
                                        .text_xs()
                                        .text_color(c_muted)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.explorer.source_delete_confirm = None;
                                                let _ = nk_confirm_no.clone();
                                                cx.notify();
                                            }),
                                        )
                                        .child(t.cancel),
                                ),
                        )
                } else {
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
                        })
                };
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

        div()
            .absolute()
            .inset_0()
            .bg(gpui::Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.5,
            })
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("source-editor-modal")
                    .w(px(540.0))
                    .max_h(px(720.0))
                    .overflow_scroll()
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
                            .child(if is_editing {
                                t.source_edit
                            } else {
                                t.source_add
                            }),
                    )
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
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .justify_end()
                            .pt_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .text_xs()
                                    .text_color(c_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.handle_message(
                                                SourcesMsg::SaveSourceToLibrary,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(t.source_save_to_library),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .border_1()
                                    .border_color(c_border)
                                    .text_xs()
                                    .text_color(c_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.handle_message(SourcesMsg::CancelPersonSource, cx);
                                        }),
                                    )
                                    .child(t.source_cancel),
                            )
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .bg(c_accent)
                                    .text_xs()
                                    .text_color(gpui::Hsla {
                                        h: 0.0,
                                        s: 0.0,
                                        l: 1.0,
                                        a: 1.0,
                                    })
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
                                    .child(t.source_save),
                            ),
                    ),
            )
            .into_any_element()
    }

}
