use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};

use crate::gui::messages::UiMsg;
use crate::gui::views::tree::find_person_lookup_matches;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_global_search_palette(
        &mut self,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = &self.theme;
        let reduce_fx = t.reduce_effects;
        let tr = i18n::t(self.lang);

        let c_overlay = gpui::Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.6,
        };
        let c_bg = t.tokens.colors.bg.panel;
        let c_border = t.tokens.colors.border.default;
        let c_bg_hover = t.tokens.colors.bg.hover;
        let c_accent = t.tokens.colors.accent.default;
        let c_primary = t.tokens.colors.text.primary;
        let c_secondary = t.tokens.colors.text.secondary;
        let c_dim = t.tokens.colors.text.disabled;

        let query = self
            .global_search_input
            .read(cx)
            .content()
            .trim()
            .to_string();
        let results = if query.is_empty() {
            Vec::new()
        } else {
            find_person_lookup_matches(&self.explorer.person_lookup, &query, 8)
        };

        let search_input = self.global_search_input.clone();

        // ── Backdrop ──────────────────────────────────────────────────────────
        let backdrop = div()
            .id("global_search_backdrop")
            .absolute()
            .inset_0()
            .bg(c_overlay)
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(UiMsg::ToggleGlobalSearch, cx);
            }));

        // ── Palette panel ─────────────────────────────────────────────────────
        let mut panel = div()
            .w(px(480.0))
            .flex()
            .flex_col()
            .bg(c_bg)
            .border_1()
            .border_color(c_border)
            .rounded(t.corner(6.0))
            .when(!reduce_fx, |d| d.shadow_lg())
            .overflow_hidden();

        // Search input row
        panel = panel.child(
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .border_b_1()
                .border_color(c_border)
                .child(div().text_xs().text_color(c_dim).child("🔍"))
                .child(search_input.clone()),
        );

        // Results
        if query.is_empty() {
            panel = panel.child(
                div()
                    .px_4()
                    .py_3()
                    .text_xs()
                    .text_color(c_dim)
                    .child(tr.search_placeholder),
            );
        } else if results.is_empty() {
            panel = panel.child(
                div()
                    .px_4()
                    .py_3()
                    .text_xs()
                    .text_color(c_dim)
                    .child(format!("{} \"{query}\"", tr.search_no_results)),
            );
        } else {
            for (i, person) in results.iter().enumerate() {
                let pid = person.person_id.clone();
                let name = person.name.clone().unwrap_or_else(|| pid.clone());

                // Build compact life dates string
                let dates: String = {
                    let birth = person
                        .birth_date
                        .as_deref()
                        .and_then(|d| d.get(..4))
                        .unwrap_or("");
                    let death = person
                        .death_date
                        .as_deref()
                        .and_then(|d| d.get(..4))
                        .unwrap_or("");
                    match (birth, death) {
                        ("", "") => String::new(),
                        (b, "") => format!("{} {b}", tr.search_born_prefix),
                        ("", d) => format!("{} {d}", tr.search_died_prefix),
                        (b, d) => format!("{b} \u{2013} {d}"),
                    }
                };

                let is_last = i == results.len() - 1;

                panel = panel.child(
                    div()
                        .id(SharedString::from(format!("gsearch_result_{i}")))
                        .px_4()
                        .py_2()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .cursor_pointer()
                        .when(!is_last, |d| d.border_b_1().border_color(c_border))
                        .hover(move |h| h.bg(c_bg_hover))
                        .child(div().text_xs().text_color(c_primary).flex_1().child(name))
                        .when(!dates.is_empty(), move |d| {
                            d.child(
                                div()
                                    .text_size(px(9.0))
                                    .text_color(c_dim)
                                    .child(dates.clone()),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(UiMsg::GlobalSearchNavigate(pid.clone()), cx);
                        })),
                );
            }
        }

        // Footer hint
        panel = panel.child(
            div()
                .px_4()
                .py_1p5()
                .border_t_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_dim)
                        .child(tr.search_open_hint),
                )
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_secondary)
                        .child("  \u{b7}  "),
                )
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_dim)
                        .child(tr.search_close_hint),
                )
                .child(div().flex_1())
                .child(div().text_size(px(9.0)).text_color(c_accent).child("Cmd+K")),
        );

        // ── Wrapper: backdrop + centered panel ───────────────────────────────
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .pt(px(80.0))
            .child(backdrop)
            .child(div().relative().child(panel))
            .into_any_element()
    }
}
