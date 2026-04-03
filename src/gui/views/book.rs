use gpui::{Context, IntoElement, div, prelude::*};

use crate::gui::views::tree::pick_save_path;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_book(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let book_loading = self.book_loading;
        let markdown_preview: gpui::AnyElement = if let Some(md) = &self.book_markdown {
            let preview = md.chars().take(5000).collect::<String>();
            div()
                .id("book-preview")
                .flex_grow()
                .overflow_scroll()
                .scrollbar_width(gpui::px(8.0))
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .text_xs()
                .text_color(theme.tokens.colors.text.secondary)
                .child(preview)
                .into_any_element()
        } else {
            div()
                .flex_grow()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.tokens.colors.bg.app)
                .text_sm()
                .text_color(theme.tokens.colors.text.disabled)
                .child(if book_loading {
                    t.book_loading
                } else {
                    t.book_empty
                })
                .into_any_element()
        };

        let has_markdown = self.book_markdown.is_some();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .p_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(t.book_title),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("book_regen")
                                    .px_3()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.bg.panel)
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .when(book_loading, |d| {
                                        d.bg(theme.tokens.colors.border.default)
                                            .text_color(theme.tokens.colors.text.disabled)
                                    })
                                    .child(if book_loading {
                                        t.book_regenerating
                                    } else {
                                        t.book_regen
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.book_loading {
                                            return;
                                        }
                                        this.book_loaded = false;
                                        this.book_markdown = None;
                                        this.load_book_if_needed(cx);
                                    })),
                            )
                            .when(has_markdown && !book_loading, |d| {
                                d.child(
                                    div()
                                        .id("book_pdf")
                                        .px_3()
                                        .py_1()
                                        .bg(theme.tokens.colors.accent.default)
                                        .text_color(theme.tokens.colors.text.inverse)
                                        .text_sm()
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                        .child(t.book_save_pdf)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let Some(md) = this.book_markdown.clone() else {
                                                return;
                                            };
                                            let Some(path) = pick_save_path("familybook.pdf")
                                            else {
                                                return;
                                            };
                                            let pandoc = "/opt/homebrew/bin/pandoc";
                                            if !std::path::Path::new(pandoc).exists() {
                                                let t2 = crate::gui::i18n::t(this.lang);
                                                this.set_error(t2.book_pandoc_missing);
                                                cx.notify();
                                                return;
                                            }
                                            use std::io::Write;
                                            let mut child = match std::process::Command::new(pandoc)
                                                .args([
                                                    "-f",
                                                    "markdown",
                                                    "-o",
                                                    path.to_str().unwrap_or("familybook.pdf"),
                                                ])
                                                .stdin(std::process::Stdio::piped())
                                                .spawn()
                                            {
                                                Ok(c) => c,
                                                Err(err) => {
                                                    this.set_error(format!(
                                                        "iniciar pandoc: {err:#}"
                                                    ));
                                                    cx.notify();
                                                    return;
                                                }
                                            };
                                            if let Some(stdin) = child.stdin.as_mut() {
                                                let _ = stdin.write_all(md.as_bytes());
                                            }
                                            match child.wait() {
                                                Ok(status) if status.success() => {
                                                    let _ = open::that_detached(&path);
                                                    let t3 = crate::gui::i18n::t(this.lang);
                                                    this.set_info(format!(
                                                        "{}: {}",
                                                        t3.book_pdf_saved,
                                                        path.display()
                                                    ));
                                                }
                                                Ok(status) => {
                                                    this.set_error(format!(
                                                        "pandoc error: {}",
                                                        status
                                                    ));
                                                }
                                                Err(err) => {
                                                    this.set_error(format!(
                                                        "esperar pandoc: {err:#}"
                                                    ));
                                                }
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
            .child(markdown_preview)
    }
}
