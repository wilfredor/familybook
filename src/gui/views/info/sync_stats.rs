/// Sync statistics panel — last sync run, queue status, FamilySearch connection info,
/// and the extended expandable stats sections (geography, longevity, surnames).
use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, messages::UiMsg};

impl GpuiRoot {
    pub(super) fn render_extended_stats_sections(
        &self,
        t: &'static crate::gui::i18n::Translations,
        _theme: &crate::gui::theme::AppTheme,
        c_border: gpui::Hsla,
        c_panel: gpui::Hsla,
        c_muted: gpui::Hsla,
        c_primary: gpui::Hsla,
        c_dis: gpui::Hsla,
        c_accent: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let geo_expanded = self.layout.stats_geo_expanded;
        let lon_expanded = self.layout.stats_longevity_expanded;
        let sur_expanded = self.layout.stats_surnames_expanded;

        // ── Geography ─────────────────────────────────────────────────────────
        let geo_section: gpui::AnyElement = {
            let header = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_1()
                .py_0p5()
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.handle_message(UiMsg::ToggleStatsSection(0), cx);
                    }),
                )
                .child(div().text_xs().text_color(c_muted).child(if geo_expanded {
                    "▾"
                } else {
                    "▸"
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_muted)
                        .child(t.stats_section_geography),
                );

            let mut section = div()
                .mx_3()
                .mt_2()
                .p_2()
                .bg(c_panel)
                .border_1()
                .border_color(c_border)
                .flex()
                .flex_col()
                .child(header);

            if geo_expanded {
                if let Some(stats) = &self.extended_stats {
                    let max_count = stats
                        .place_distribution
                        .iter()
                        .map(|(_, c)| *c)
                        .max()
                        .unwrap_or(1)
                        .max(1) as f32;
                    for (place, count) in &stats.place_distribution {
                        let pct = *count as f32 / max_count;
                        let bar = div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .mt_0p5()
                            .child(
                                div()
                                    .w(px(140.0))
                                    .text_xs()
                                    .text_color(c_muted)
                                    .overflow_hidden()
                                    .child(place.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(8.0))
                                    .bg(c_border)
                                    .flex()
                                    .child(div().h_full().w(gpui::relative(pct)).bg(c_accent)),
                            )
                            .child(
                                div()
                                    .w(px(30.0))
                                    .text_size(px(10.0))
                                    .text_color(c_dis)
                                    .child(count.to_string()),
                            );
                        section = section.child(bar);
                    }
                } else if self.extended_stats_loading {
                    section = section.child(
                        div()
                            .text_xs()
                            .text_color(c_dis)
                            .mt_1()
                            .child(t.loading_stats),
                    );
                } else {
                    section = section.child(div().text_xs().text_color(c_dis).mt_1().child("—"));
                }
            }
            section.into_any_element()
        };

        // ── Longevity ─────────────────────────────────────────────────────────
        let lon_section: gpui::AnyElement = {
            let header = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_1()
                .py_0p5()
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.handle_message(UiMsg::ToggleStatsSection(1), cx);
                    }),
                )
                .child(div().text_xs().text_color(c_muted).child(if lon_expanded {
                    "▾"
                } else {
                    "▸"
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_muted)
                        .child(t.stats_section_longevity),
                );

            let mut section = div()
                .mx_3()
                .mt_2()
                .p_2()
                .bg(c_panel)
                .border_1()
                .border_color(c_border)
                .flex()
                .flex_col()
                .child(header);

            if lon_expanded {
                if let Some(stats) = &self.extended_stats {
                    // avg / median summary row
                    let summary = div()
                        .flex()
                        .flex_row()
                        .gap_3()
                        .mt_1()
                        .child(div().text_xs().text_color(c_muted).child(format!(
                                "{}: {}",
                                t.stats_avg_lifespan,
                                stats
                                    .lifespan_avg
                                    .map(|v| format!("{:.1} {}", v, t.stats_years))
                                    .unwrap_or_else(|| "—".to_string())
                            )))
                        .child(div().text_xs().text_color(c_muted).child(format!(
                                "{}: {}",
                                t.stats_median_lifespan,
                                stats
                                    .lifespan_median
                                    .map(|v| format!("{:.0} {}", v, t.stats_years))
                                    .unwrap_or_else(|| "—".to_string())
                            )));
                    section = section.child(summary);

                    // Histogram bars
                    let max_count = stats
                        .lifespan_histogram
                        .iter()
                        .map(|(_, c)| *c)
                        .max()
                        .unwrap_or(1)
                        .max(1) as f32;
                    for (decade, count) in &stats.lifespan_histogram {
                        let pct = *count as f32 / max_count;
                        let bar = div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .mt_0p5()
                            .child(
                                div()
                                    .w(px(60.0))
                                    .text_xs()
                                    .text_color(c_muted)
                                    .child(format!("{}-{}", decade, decade + 9)),
                            )
                            .child(
                                div().flex_1().h(px(8.0)).bg(c_border).flex().child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(pct))
                                        .bg(gpui::Hsla::from(rgb(0x10B981_u32))),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(30.0))
                                    .text_size(px(10.0))
                                    .text_color(c_dis)
                                    .child(count.to_string()),
                            );
                        section = section.child(bar);
                    }
                } else if self.extended_stats_loading {
                    section = section.child(
                        div()
                            .text_xs()
                            .text_color(c_dis)
                            .mt_1()
                            .child(t.loading_stats),
                    );
                } else {
                    section = section.child(div().text_xs().text_color(c_dis).mt_1().child("—"));
                }
            }
            section.into_any_element()
        };

        // ── Surnames ──────────────────────────────────────────────────────────
        let sur_section: gpui::AnyElement = {
            let header = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_1()
                .py_0p5()
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.handle_message(UiMsg::ToggleStatsSection(2), cx);
                    }),
                )
                .child(div().text_xs().text_color(c_muted).child(if sur_expanded {
                    "▾"
                } else {
                    "▸"
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_muted)
                        .child(t.stats_section_surnames),
                );

            let mut section = div()
                .mx_3()
                .mt_2()
                .p_2()
                .bg(c_panel)
                .border_1()
                .border_color(c_border)
                .flex()
                .flex_col()
                .child(header);

            if sur_expanded {
                if let Some(stats) = &self.extended_stats {
                    let max_count = stats
                        .surname_counts
                        .iter()
                        .map(|(_, c)| *c)
                        .max()
                        .unwrap_or(1)
                        .max(1) as f32;
                    for (surname, count) in &stats.surname_counts {
                        let pct = *count as f32 / max_count;
                        let bar = div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .mt_0p5()
                            .child(
                                div()
                                    .w(px(100.0))
                                    .text_xs()
                                    .text_color(c_primary)
                                    .overflow_hidden()
                                    .child(surname.clone()),
                            )
                            .child(
                                div().flex_1().h(px(8.0)).bg(c_border).flex().child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(pct))
                                        .bg(gpui::Hsla::from(rgb(0x8B5CF6_u32))),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(30.0))
                                    .text_size(px(10.0))
                                    .text_color(c_dis)
                                    .child(count.to_string()),
                            );
                        section = section.child(bar);
                    }
                } else if self.extended_stats_loading {
                    section = section.child(
                        div()
                            .text_xs()
                            .text_color(c_dis)
                            .mt_1()
                            .child(t.loading_stats),
                    );
                } else {
                    section = section.child(div().text_xs().text_color(c_dis).mt_1().child("—"));
                }
            }
            section.into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .pb_2()
            .child(geo_section)
            .child(lon_section)
            .child(sur_section)
    }
}
