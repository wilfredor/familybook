use gpui::{Context, IntoElement, div, prelude::*, rgb};

use crate::gui::GpuiRoot;
use crate::gui::views::tree::pick_save_path;

impl GpuiRoot {
    pub(crate) fn render_book(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let book_loading = self.book_loading;
        let markdown_preview: gpui::AnyElement = if let Some(md) = &self.book_markdown {
            let preview = md.chars().take(5000).collect::<String>();
            div()
                .id("book-preview")
                .flex_grow()
                .overflow_scroll()
                .p_3()
                .bg(rgb(0x21252B))
                .border_1()
                .border_color(rgb(0x3E4451))
                .text_xs()
                .text_color(rgb(0x9DA5B4))
                .child(preview)
                .into_any_element()
        } else {
            div()
                .flex_grow()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x282C34))
                .text_sm()
                .text_color(rgb(0x5C6370))
                .child(if book_loading {
                    "Cargando libro..."
                } else {
                    "No hay libro generado."
                })
                .into_any_element()
        };

        let has_markdown = self.book_markdown.is_some();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x282C34))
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
                            .text_color(rgb(0xABB2BF))
                            .child("Libro de familia"),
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
                                    .border_color(rgb(0x3E4451))
                                    .bg(rgb(0x21252B))
                                    .text_sm()
                                    .text_color(rgb(0x9DA5B4))
                                    .cursor_pointer()
                                    .hover(|h| h.bg(rgb(0x2C313C)))
                                    .when(book_loading, |d| {
                                        d.bg(rgb(0x3E4451)).text_color(rgb(0x5C6370))
                                    })
                                    .child(if book_loading {
                                        "\u{21BA} Regenerando..."
                                    } else {
                                        "\u{21BA} Regenerar"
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
                                        .bg(rgb(0x61AFEF))
                                        .text_color(rgb(0x1D2126))
                                        .text_sm()
                                        .cursor_pointer()
                                        .hover(|h| h.bg(rgb(0x529AD7)))
                                        .child("Guardar PDF")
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
                                                this.set_error(
                                                    "pandoc no disponible en /opt/homebrew/bin/pandoc",
                                                );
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
                                                    this.set_info(format!(
                                                        "PDF guardado: {}",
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
