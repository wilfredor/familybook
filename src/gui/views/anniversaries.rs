use gpui::{IntoElement, MouseButton, SharedString, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, i18n};
use familybook::db::anniversaries::AnniversaryEntry;

impl GpuiRoot {
    pub(crate) fn render_anniversaries(&mut self, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let loading = self.anniversaries_loading;
        let entries = self.anniversaries.clone();
        let window = self.anniversaries_window;

        let c_bg = theme.tokens.colors.bg.app;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.bg.panel_muted;
        let c_text = theme.tokens.colors.text.primary;
        let c_sec = theme.tokens.colors.text.secondary;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_success = theme.tokens.colors.status.success;
        let c_warn = theme.tokens.colors.status.warning;
        let c_error = theme.tokens.colors.status.error;
        let c_border = theme.tokens.colors.border.default;

        // ── Toolbar ───────────────────────────────────────────────────────────
        let toolbar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(c_border)
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c_text)
                    .child(t.anniversaries_title),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c_dim)
                    .child(t.anniversaries_window_label),
            )
            .child(window_btn(theme, window, 7, cx))
            .child(window_btn(theme, window, 30, cx))
            .child(window_btn(theme, window, 90, cx))
            .child(
                button(theme, "↺", ButtonVariant::Subtle, ControlSize::Xs, loading)
                    .id("anniversaries_reload_btn")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.anniversaries_loaded = false;
                        this.handle_message(AppMessage::LoadAnniversaries, cx);
                    })),
            );

        // ── Content ───────────────────────────────────────────────────────────
        let content: gpui::AnyElement = if loading {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(c_dim)
                .child("Cargando…")
                .into_any_element()
        } else if entries.is_empty() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    div()
                        .text_2xl()
                        .text_color(c_dim)
                        .child("📅"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dim)
                        .child(t.anniversaries_empty),
                )
                .into_any_element()
        } else {
            let mut col = div()
                .id("anniversaries_scroll")
                .flex_1()
                .overflow_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .p_3();

            // Group entries by days_until, rendering a section header per distinct value.
            let mut last_days: Option<u32> = None;
            for entry in &entries {
                let du = entry.days_until;

                // Emit section header when days_until changes.
                if last_days != Some(du) {
                    last_days = Some(du);
                    let header_label = match du {
                        0 => t.anniversaries_today.to_string(),
                        1 => t.anniversaries_tomorrow.to_string(),
                        n => format!("En {n} días"),
                    };
                    let header_color = match du {
                        0 => c_success,
                        1 => c_warn,
                        _ => c_dim,
                    };
                    col = col.child(
                        div()
                            .mt_2()
                            .mb_0p5()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(header_color)
                            .child(header_label),
                    );
                }

                col = col.child(anniversary_row(
                    entry,
                    c_accent, c_success, c_warn, c_error, c_sec, c_dim,
                    c_panel, c_muted, c_border,
                    cx,
                ));
            }

            col.into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_bg)
            .child(toolbar)
            .child(content)
    }
}

// ── Helper widgets ────────────────────────────────────────────────────────────

fn window_btn(
    theme: &crate::gui::theme::AppTheme,
    current: u32,
    value: u32,
    cx: &mut gpui::Context<GpuiRoot>,
) -> gpui::AnyElement {
    let active = current == value;
    let label: &'static str = match value { 7 => "7d", 30 => "30d", _ => "90d" };
    button(
        theme,
        label,
        if active { ButtonVariant::Secondary } else { ButtonVariant::Subtle },
        ControlSize::Xs,
        false,
    )
    .id(SharedString::from(format!("ann_win_{value}")))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.handle_message(AppMessage::AnniversariesSetWindow(value), cx);
    }))
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn anniversary_row(
    entry: &AnniversaryEntry,
    c_accent: gpui::Hsla,
    _c_success: gpui::Hsla,
    _c_warn: gpui::Hsla,
    c_error: gpui::Hsla,
    c_sec: gpui::Hsla,
    c_dim: gpui::Hsla,
    c_panel: gpui::Hsla,
    c_muted: gpui::Hsla,
    c_border: gpui::Hsla,
    cx: &mut gpui::Context<GpuiRoot>,
) -> gpui::AnyElement {
    let (dot_color, event_emoji) = match entry.event_type.as_str() {
        "birth"    => (_c_success, "🎂"),
        "death"    => (c_dim,      "✝"),
        "marriage" => (_c_warn,    "💍"),
        _          => (c_dim,      "•"),
    };

    let name = entry.name.clone().unwrap_or_else(|| entry.person_id.clone());

    let year_hint: Option<String> = entry.original_year.map(|orig| {
        // Use 2026 as reference year (compile-time approximation for elapsed years).
        let years = 2026_i32 - orig;
        if entry.event_type == "birth" {
            format!("cumpliría {years}")
        } else {
            format!("hace {years} años")
        }
    });

    let date_label = format!("{}/{}", entry.month, entry.day);

    let nav_pid = entry.person_id.clone();
    let row_id = SharedString::from(format!("ann_row_{}_{}", entry.event_type, entry.person_id));

    let mut row = div()
        .id(row_id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(px(4.0))
        .bg(c_panel)
        .border_1()
        .border_color(c_border)
        .hover(|h| h.bg(c_muted))
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded_full()
                .bg(dot_color)
                .flex_shrink_0(),
        )
        .child(
            div()
                .text_sm()
                .flex_shrink_0()
                .child(event_emoji),
        )
        .child(
            div()
                .flex_1()
                .text_xs()
                .text_color(c_accent)
                .cursor_pointer()
                .hover(|h| h.text_color(c_sec))
                .truncate()
                .child(name)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            AppMessage::NavigateToPerson(nav_pid.clone()),
                            cx,
                        );
                    }),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(c_dim)
                .flex_shrink_0()
                .child(date_label),
        );

    // Spouse name for marriages
    if let Some(ref spouse) = entry.related_name {
        let spouse_pid = entry.related_person_id.clone().unwrap_or_default();
        let spouse_clone = spouse.clone();
        row = row
            .child(
                div()
                    .text_xs()
                    .text_color(c_dim)
                    .flex_shrink_0()
                    .child("×"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c_accent)
                    .cursor_pointer()
                    .flex_shrink_0()
                    .child(spouse_clone)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if !spouse_pid.is_empty() {
                                this.handle_message(
                                    AppMessage::NavigateToPerson(spouse_pid.clone()),
                                    cx,
                                );
                            }
                        }),
                    ),
            );
    }

    if let Some(hint) = year_hint {
        row = row.child(
            div()
                .text_xs()
                .text_color(c_error.opacity(0.7))
                .flex_shrink_0()
                .child(hint),
        );
    }

    row.into_any_element()
}
