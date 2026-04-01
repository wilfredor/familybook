use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::AppTheme;
use crate::gui::views::tree::find_person_lookup_matches;

pub(crate) fn dna_flag_row(label: &str, value: bool, theme: &AppTheme, t: &'static i18n::Translations) -> impl IntoElement {
    let (text, color) = if value {
        (t.dna_available, theme.tokens.colors.status.success)
    } else {
        (t.dna_unavailable, theme.tokens.colors.text.secondary)
    };
    div()
        .flex()
        .gap_2()
        .text_xs()
        .child(
            div()
                .w(px(180.0))
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
        .child(div().text_color(color).child(text))
}

impl GpuiRoot {
    pub(crate) fn render_dna(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let loaded = self.dna.loaded;
        let loading = self.dna.loading;
        let picker_open = self.dna.person_picker_open;
        let can_load = self.explorer.person_detail.is_some();
        let person_name = self
            .dna.person_id
            .as_ref()
            .and_then(|pid| self.explorer.person_lookup.iter().find(|p| &p.person_id == pid))
            .and_then(|p| p.name.clone())
            .or_else(|| self.dna.person_id.clone())
            .unwrap_or_else(|| "None".to_string());

        // Living-only lookup for picker
        let living_people: Vec<_> = self
            .explorer.person_lookup
            .iter()
            .filter(|p| p.death_date.is_none())
            .cloned()
            .collect();

        let search_query = self.dna.person_search.read(cx).content().trim().to_string();
        let search_matches = if picker_open && !search_query.is_empty() {
            find_person_lookup_matches(&living_people, &search_query, 8)
        } else {
            Vec::new()
        };
        let dna_search_input = self.dna.person_search.clone();

        let mut header_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_col()
            .gap_2();

        // Top row: label + current name + Cambiar button
        header_col = header_col.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(t.dna_person),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(person_name),
                )
                .child(
                    div()
                        .id("dna_change_person_btn")
                        .px_2()
                        .py_1()
                        .border_1()
                        .border_color(theme.tokens.colors.border.default)
                        .bg(if picker_open {
                            theme.tokens.colors.bg.hover
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .text_xs()
                        .text_color(theme.tokens.colors.accent.default)
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .child(if picker_open { "✕" } else { t.dna_change })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(AppMessage::ToggleDnaPersonPicker, cx);
                            if !this.dna.person_picker_open {
                                this.dna.person_search.update(cx, |i, _| i.set_content(""));
                            }
                        })),
                ),
        );

        // Picker panel (only when open)
        if picker_open {
            let mut picker = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .bg(theme.tokens.colors.bg.app)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(px(4.0))
                .child(dna_search_input.clone());

            if search_query.is_empty() {
                picker = picker.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child("Type a name to search living people..."),
                );
            } else if search_matches.is_empty() {
                picker = picker.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_no_matches),
                );
            } else {
                for (i, candidate) in search_matches.iter().enumerate() {
                    let cname = candidate
                        .name
                        .clone()
                        .unwrap_or_else(|| candidate.person_id.clone());
                    let cpid = candidate.person_id.clone();
                    picker = picker.child(
                        div()
                            .id(SharedString::from(format!("dna_pick_{i}")))
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.primary)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.accent.default)
                            })
                            .child(cname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dna.person_picker_open = false;
                                this.dna.person_search.update(cx, |i, _| i.set_content(""));
                                this.load_dna_for_person(cpid.clone(), cx);
                            })),
                    );
                }
            }

            header_col = header_col.child(picker);
        }

        let header = header_col;

        let import_row = div()
            .px_3()
            .py_2()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.dna_import),
            )
            .child(
                div()
                    .id("dna_import_segments_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Segmentos")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_segments(cx) {
                            this.set_error(format!("import DNA segments: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_raw_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("SNPs raw")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_raw_snps(cx) {
                            this.set_error(format!("importar SNPs raw: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_ethnicity_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child(t.dna_ethnicity_section)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_ethnicity(cx) {
                            this.set_error(format!("import DNA ethnicity: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_haplogroups_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Haplogrupos")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_haplogroups(cx) {
                            this.set_error(format!("import DNA haplogroups: {err:#}"));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("dna_import_matches_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.panel)
                    .text_xs()
                    .cursor_pointer()
                    .when(!can_load || loading, |d| {
                        d.text_color(theme.tokens.colors.text.disabled)
                    })
                    .when(can_load && !loading, |d| {
                        d.text_color(theme.tokens.colors.accent.default)
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    })
                    .child("Matches")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.dna.loading || this.explorer.person_detail.is_none() {
                            return;
                        }
                        if let Err(err) = this.import_dna_matches(cx) {
                            this.set_error(format!("importar matches ADN: {err:#}"));
                        }
                        cx.notify();
                    })),
            );

        if !loaded {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(theme.tokens.colors.bg.app)
                .child(header)
                .child(import_row)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(theme.tokens.colors.text.disabled).child(if loading {
                            "Loading DNA data..."
                        } else {
                            "No DNA data loaded. Select a person in People and click 'Load DNA'."
                        })),
                )
                .into_any_element();
        }

        let tab = self.dna.tab;
        let tabs: [(u8, &str); 6] = [
            (0u8, t.dna_tab_summary),
            (1u8, t.dna_tab_ethnicity),
            (2u8, t.dna_tab_matches),
            (3u8, t.dna_tab_painter),
            (4u8, t.dna_tab_haplogroups),
            (5u8, t.dna_tab_traits),
        ];
        let mut tab_bar = div()
            .flex()
            .flex_row()
            .gap_1()
            .px_3()
            .py_1()
            .bg(theme.tokens.colors.bg.app)
            .border_color(theme.tokens.colors.border.default);
        for (idx, label) in tabs {
            let is_active = tab == idx;
            tab_bar = tab_bar.child(
                div()
                    .id(("dna_tab", idx as usize))
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .when(is_active, |d| {
                        d.bg(theme.tokens.colors.accent.default)
                            .text_color(theme.tokens.colors.text.inverse)
                    })
                    .when(!is_active, |d| {
                        d.bg(theme.tokens.colors.bg.panel)
                            .text_color(theme.tokens.colors.text.secondary)
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(AppMessage::SetDnaTab(idx), cx);
                    })),
            );
        }

        let content: gpui::AnyElement = match self.dna.tab {
            0 => self.render_dna_summary().into_any_element(),
            1 => self.render_dna_ethnicity().into_any_element(),
            2 => self.render_dna_matches().into_any_element(),
            3 => self.render_dna_painter().into_any_element(),
            4 => self.render_dna_haplogroups().into_any_element(),
            5 => self.render_dna_traits().into_any_element(),
            _ => div().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(header)
            .child(import_row)
            .child(tab_bar)
            .child(div().flex_grow().overflow_hidden().child(content))
            .into_any_element()
    }

    pub(crate) fn render_dna_summary(&self) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let summary = self.dna.summary.as_ref();
        let mut col = div()
            .size_full()
            .id("dna_summary_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();

        if let Some(s) = summary {
            let source_str = s
                .source
                .clone()
                .unwrap_or_else(|| "Desconocida".to_string());
            col = col
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(format!("Fuente: {source_str}")),
                )
                .child(dna_flag_row("DNA Segments", s.has_segments, theme, t))
                .child(dna_flag_row("SNPs raw", s.has_raw_snps, theme, t))
                .child(dna_flag_row("Ethnicity", s.has_ethnicity, theme, t))
                .child(dna_flag_row("Haplogroups", s.has_haplogroups, theme, t))
                .child(dna_flag_row("Matches", s.has_matches, theme, t));
        } else {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No summary data."),
            );
        }

        col
    }

    pub(crate) fn render_dna_ethnicity(&self) -> impl IntoElement {
        let theme = &self.theme;
        let mut col = div()
            .size_full()
            .id("dna_eth_scroll")
            .overflow_scroll()
            .scrollbar_width(gpui::px(8.0))
            .p_3()
            .flex()
            .flex_col()
            .gap_1();

        let Some(eth) = self.dna.ethnicity.as_ref() else {
            return col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No ethnicity data."),
            );
        };

        if eth.items.is_empty() {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("No ethnicity data."),
            );
            return col;
        }

        for item in &eth.items {
            let bar_w = (item.percentage * 2.5).clamp(2.0, 250.0) as f32;
            col = col.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .py_0p5()
                    .child(
                        div()
                            .w(px(180.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(item.region.clone()),
                    )
                    .child(
                        div()
                            .h(px(12.0))
                            .w(px(bar_w))
                            .bg(theme.tokens.colors.accent.default),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{:.1}%", item.percentage)),
                    ),
            );
        }

        col
    }

}
