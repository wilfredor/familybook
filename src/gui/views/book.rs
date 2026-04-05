use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::views::tree::pick_save_path;
use crate::gui::{GpuiRoot, i18n, messages::AppMessage};

impl GpuiRoot {
    pub(crate) fn render_book(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let book_loading = self.book_loading;
        let view_tab = self.book_view_tab;
        let has_content = self.book_markdown.is_some();

        // ── Tab bar ───────────────────────────────────────────────────────────
        let tab_bar = div()
            .flex()
            .flex_row()
            .gap_0p5()
            .pb_1()
            .border_b_1()
            .border_color(theme.tokens.colors.border.default)
            .child(
                div()
                    .id("book-tab-preview")
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .border_b_2()
                    .border_color(if view_tab == 0 {
                        theme.tokens.colors.accent.default
                    } else {
                        gpui::transparent_black()
                    })
                    .text_color(if view_tab == 0 {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child("Vista previa")
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SetBookViewTab(0), cx);
                    })),
            )
            .child(
                div()
                    .id("book-tab-source")
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .border_b_2()
                    .border_color(if view_tab == 1 {
                        theme.tokens.colors.accent.default
                    } else {
                        gpui::transparent_black()
                    })
                    .text_color(if view_tab == 1 {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.text.muted
                    })
                    .child("Fuente Markdown")
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SetBookViewTab(1), cx);
                    })),
            );

        // ── Toolbar ───────────────────────────────────────────────────────────
        let toolbar = div()
            .flex()
            .flex_row()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.primary)
                            .child(t.book_title),
                    )
                    .when(has_content, |d| {
                        if let Some(ref structured) = self.book_structured {
                            let count = structured.total_persons;
                            let root_name = structured.root_name.clone();
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child(format!("{count} personas · raíz: {root_name}")),
                            )
                        } else {
                            d
                        }
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("book-intro-wrap")
                            .w(px(220.0))
                            .child(self.book_intro_input.clone()),
                    )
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
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                if this.book_loading { return; }
                                this.book_loaded = false;
                                this.book_markdown = None;
                                this.book_structured = None;
                                this.load_book_if_needed(cx);
                            })),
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
                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                    let intro = this.book_intro_input.read(cx).content().to_string();
                                    let base_md = this.book_markdown.clone().unwrap_or_default();
                                    let full_md = if intro.trim().is_empty() {
                                        base_md
                                    } else {
                                        format!("{intro}\n\n{base_md}")
                                    };
                                    let Some(path) = pick_save_path("familybook.pdf") else { return; };
                                    let pandoc = "/opt/homebrew/bin/pandoc";
                                    if !std::path::Path::new(pandoc).exists() {
                                        let t2 = crate::gui::i18n::t(this.lang);
                                        this.set_error(t2.book_pandoc_missing);
                                        cx.notify();
                                        return;
                                    }
                                    use std::io::Write;
                                    let mut child = match std::process::Command::new(pandoc)
                                        .args(["-f", "markdown", "-o", path.to_str().unwrap_or("familybook.pdf")])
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
                                        let _ = stdin.write_all(full_md.as_bytes());
                                    }
                                    match child.wait() {
                                        Ok(status) if status.success() => {
                                            let _ = open::that_detached(&path);
                                            let t3 = crate::gui::i18n::t(this.lang);
                                            this.set_info(format!("{}: {}", t3.book_pdf_saved, path.display()));
                                        }
                                        Ok(status) => { this.set_error(format!("pandoc error: {status}")); }
                                        Err(err) => { this.set_error(format!("esperar pandoc: {err:#}")); }
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            );

        // ── Content panes ─────────────────────────────────────────────────────
        let content_pane: gpui::AnyElement = if book_loading {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.book_loading)
                .into_any_element()
        } else if view_tab == 1 {
            // ── Tab 1: Markdown source ────────────────────────────────────────
            self.render_book_markdown_tab()
        } else {
            // ── Tab 0: Visual preview ─────────────────────────────────────────
            self.render_book_visual_tab(cx)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .p_3()
            .gap_2()
            .child(toolbar)
            .child(tab_bar)
            .child(content_pane)
    }

    // ── Tab 0: visual book preview ────────────────────────────────────────────

    fn render_book_visual_tab(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(ref structured) = self.book_structured else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.book_empty)
                .into_any_element();
        };

        let selected_pid = self.book_selected_pid.clone();

        // Split: left = TOC, right = person cards
        div()
            .flex_1()
            .flex()
            .flex_row()
            .gap_2()
            .overflow_hidden()
            // ── Left: TOC ────────────────────────────────────────────────────
            .child(
                div()
                    .id("book-toc")
                    .w(px(200.0))
                    .flex_shrink_0()
                    .overflow_scroll()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.secondary)
                            .pb_1()
                            .border_b_1()
                            .border_color(theme.tokens.colors.border.default)
                            .child("Índice")
                    )
                    .children(structured.persons.iter().map(|person| {
                        let pid = person.person_id.clone();
                        let pid2 = pid.clone();
                        let is_selected = selected_pid.as_deref() == Some(pid.as_str());
                        let is_root = person.is_root;
                        let name = person.name.clone();
                        let generation_val = person.generation;
                        div()
                            .id(("toc-item", pid.as_str().len()))
                            .px_2()
                            .py_0p5()
                            .text_size(px(11.0))
                            .cursor_pointer()
                            .rounded(px(3.0))
                            .bg(if is_selected {
                                theme.tokens.colors.bg.selected
                            } else {
                                gpui::transparent_black()
                            })
                            .text_color(if is_root {
                                theme.tokens.colors.accent.default
                            } else {
                                theme.tokens.colors.text.secondary
                            })
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .child(format!("{}{name}", if is_root { "\u{2B50} " } else if generation_val < 0 { "\u{2191} " } else if generation_val > 0 { "\u{2193} " } else { "  " }))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                this.handle_message(AppMessage::BookScrollToPerson(pid2.clone()), cx);
                            }))
                    })),
            )
            // ── Right: person cards ──────────────────────────────────────────
            .child(
                div()
                    .id("book-cards")
                    .flex_1()
                    .overflow_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(structured.persons.iter().map(|person| {
                        let is_selected = selected_pid.as_deref() == Some(person.person_id.as_str());
                        render_person_card(person, is_selected, theme)
                    }))
                    .child(
                        // Footer with generation date
                        div()
                            .pt_2()
                            .pb_4()
                            .text_size(px(10.0))
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(format!(
                                "Generado el {} · {} personas",
                                structured.today,
                                structured.total_persons
                            )),
                    ),
            )
            .into_any_element()
    }

    // ── Tab 1: Markdown source ────────────────────────────────────────────────

    fn render_book_markdown_tab(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let Some(ref md) = self.book_markdown else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.disabled)
                .child(t.book_empty)
                .into_any_element();
        };

        div()
            .id("book-source")
            .flex_1()
            .overflow_scroll()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .p_3()
            .text_size(px(11.0))
            .font_family("monospace")
            .text_color(theme.tokens.colors.text.secondary)
            .child(md.clone())
            .into_any_element()
    }
}

// ── Person card renderer ──────────────────────────────────────────────────────

fn render_person_card(
    person: &familybook::db::book::BookPersonView,
    is_selected: bool,
    theme: &crate::gui::theme::AppTheme,
) -> gpui::Div {
    let gen_arrow = if person.generation < 0 {
        format!("Gen. {}", person.generation)
    } else if person.generation > 0 {
        format!("Gen. +{}", person.generation)
    } else {
        "Gen. 0 (raíz)".to_string()
    };

    let gender_icon = match person.gender.as_deref() {
        Some("M") => "♂",
        Some("F") => "♀",
        _ => "",
    };

    let mut card = div()
        .p_3()
        .bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(if is_selected || person.is_root {
            theme.tokens.colors.accent.default
        } else {
            theme.tokens.colors.border.default
        })
        .rounded(px(4.0))
        .flex()
        .flex_col()
        .gap_1();

    // Header row: name + generation badge
    card = card.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if person.is_root {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.text.primary
                    })
                    .child(if person.is_root {
                        format!("⭐ {}", person.name)
                    } else {
                        format!("{} {}", gender_icon, person.name).trim().to_string()
                    }),
            )
            .child(
                div()
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.0))
                    .text_size(px(10.0))
                    .bg(theme.tokens.colors.border.default)
                    .text_color(theme.tokens.colors.text.muted)
                    .child(gen_arrow),
            )
            .when(person.lifespan.is_some(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(person.lifespan.clone().unwrap_or_default()),
                )
            }),
    );

    // Facts row
    let has_dates = person.birth_date.is_some() || person.death_date.is_some();
    if has_dates {
        let mut fact_parts = Vec::new();
        if let Some(ref bd) = person.birth_date {
            let bp = person.birth_place.as_deref().unwrap_or("");
            if bp.is_empty() {
                fact_parts.push(format!("✦ {bd}"));
            } else {
                fact_parts.push(format!("✦ {bd} · {bp}"));
            }
        }
        if let Some(ref dd) = person.death_date {
            let dp = person.death_place.as_deref().unwrap_or("");
            if dp.is_empty() {
                fact_parts.push(format!("† {dd}"));
            } else {
                fact_parts.push(format!("† {dd} · {dp}"));
            }
        }
        card = card.child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.secondary)
                .child(fact_parts.join("   ")),
        );
    }

    // Family section
    let has_family = !person.parents.is_empty()
        || !person.spouses.is_empty()
        || !person.children.is_empty();
    if has_family {
        card = card.child(
            div()
                .pt_1()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_x_3()
                .gap_y_0p5()
                .when(!person.parents.is_empty(), |d| {
                    let names: Vec<_> = person.parents.iter().map(|(_, n)| n.as_str()).collect();
                    d.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Padres: {}", names.join(", "))),
                    )
                })
                .when(!person.spouses.is_empty(), |d| {
                    let names: Vec<_> = person.spouses.iter().map(|(_, n)| n.as_str()).collect();
                    d.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Cónyuge(s): {}", names.join(", "))),
                    )
                })
                .when(!person.children.is_empty(), |d| {
                    let names: Vec<_> = person.children.iter().map(|(_, n)| n.as_str()).collect();
                    d.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Hijos: {}", names.join(", "))),
                    )
                }),
        );
    }

    // Notes (first 2)
    if !person.notes.is_empty() {
        for note in person.notes.iter().take(2) {
            let trimmed = note.trim();
            if !trimmed.is_empty() {
                card = card.child(
                    div()
                        .pt_1()
                        .text_size(px(11.0))
                        .text_color(theme.tokens.colors.text.secondary)
                        .italic()
                        .child(format!("\u{201C}{trimmed}\u{201D}")),
                );
            }
        }
    }

    // Sources (first 2)
    if !person.sources.is_empty() {
        let src_list: Vec<_> = person.sources.iter().take(2).map(String::as_str).collect();
        card = card.child(
            div()
                .text_size(px(10.0))
                .text_color(theme.tokens.colors.text.disabled)
                .child(format!("Fuentes: {}", src_list.join(" · "))),
        );
    }

    card
}
