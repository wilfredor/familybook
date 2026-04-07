use gpui::{Context, IntoElement, MouseButton, div, prelude::*};

use crate::gui::views::tree::pick_save_path;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_book(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let book_loading = self.book_loading;
        let has_content = self.book_markdown.is_some();

        // ── Toolbar ───────────────────────────────────────────────────────────
        let toolbar = div()
            .flex()
            .flex_row()
            .gap_2()
            .items_center()
            .child(
                div().flex().flex_1().items_center().child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.tokens.colors.text.primary)
                        .child(t.book_title),
                ),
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
                            .text_xs()
                            .text_color(if book_loading {
                                theme.tokens.colors.text.disabled
                            } else {
                                theme.tokens.colors.text.secondary
                            })
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(if book_loading {
                                t.book_regenerating
                            } else {
                                t.book_regen
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    if this.book_loading {
                                        return;
                                    }
                                    this.book_loaded = false;
                                    this.book_markdown = None;
                                    this.load_book_if_needed(cx);
                                }),
                            ),
                    )
                    .when(has_content && !book_loading, |d| {
                        d.child(
                            div()
                                .id("book_pdf")
                                .px_3()
                                .py_1()
                                .bg(theme.tokens.colors.accent.default)
                                .text_color(theme.tokens.colors.text.inverse)
                                .text_xs()
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                .child(t.book_save_pdf)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        let md = this.book_markdown.clone().unwrap_or_default();
                                        let Some(path) = pick_save_path("familybook.pdf") else {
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
                                                this.set_error(format!("iniciar pandoc: {err:#}"));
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
                                                this.set_error(format!("pandoc error: {status}"));
                                            }
                                            Err(err) => {
                                                this.set_error(format!("esperar pandoc: {err:#}"));
                                            }
                                        }
                                        cx.notify();
                                    }),
                                ),
                        )
                    }),
            );

        // ── Status pane ───────────────────────────────────────────────────────
        let status_pane: gpui::AnyElement = if book_loading {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.book_loading)
                .into_any_element()
        } else if has_content {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.muted)
                .child(t.book_ready)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.book_empty)
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .p_3()
            .gap_2()
            .child(toolbar)
            .child(status_pane)
    }
}
