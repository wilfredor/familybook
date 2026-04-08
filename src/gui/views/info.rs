/// Info / Dashboard view.
///
/// Displays an app-wide overview: stat cards, birth-decade bar chart,
/// database table counts, and person analytics derived from in-memory data.
use gpui::{Context, IntoElement, canvas, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n, messages::UiMsg};

// ── Year extraction ───────────────────────────────────────────────────────────

/// Pull the first plausible 4-digit year (1200–2100) out of a date string.
fn extract_year(s: &str) -> Option<i32> {
    let bytes = s.as_bytes();
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i].is_ascii_digit() {
            let slice = &s[i..i + 4];
            if let Ok(y) = slice.parse::<i32>() {
                if (1200..=2100).contains(&y) {
                    return Some(y);
                }
            }
        }
    }
    None
}

/// Group birth years from `person_lookup` into decades, sorted ascending.
fn birth_decades(lookup: &[familybook::db::people::PersonLookupRow]) -> Vec<(i32, usize)> {
    let mut map: std::collections::BTreeMap<i32, usize> = Default::default();
    for p in lookup {
        if let Some(ref bd) = p.birth_date {
            if let Some(y) = extract_year(bd) {
                *map.entry(y / 10 * 10).or_insert(0) += 1;
            }
        }
    }
    map.into_iter().collect()
}

// ── Stat card ────────────────────────────────────────────────────────────────

fn stat_card(
    value: String,
    label: &'static str,
    color: u32,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    let c_border = theme.tokens.colors.border.default;
    let c_panel = theme.tokens.colors.bg.panel;
    let c_muted = theme.tokens.colors.text.muted;
    div()
        .flex_1()
        .p_3()
        .bg(c_panel)
        .border_1()
        .border_color(c_border)
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xl()
                .text_color(gpui::Hsla::from(rgb(color)))
                .child(value),
        )
        .child(div().text_xs().text_color(c_muted).child(label))
}

// ── Main render ───────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_info(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let bg_app = theme.tokens.colors.bg.app;

        let lookup = &self.explorer.person_lookup;
        let person_count = lookup.len();

        // ── Person analytics (computed from lookup, no extra DB query) ─────────
        let with_birth = lookup.iter().filter(|p| p.birth_date.is_some()).count();
        let with_death = lookup.iter().filter(|p| p.death_date.is_some()).count();
        let with_fs = lookup.iter().filter(|p| p.fs_id.is_some()).count();
        let (earliest_birth, latest_birth) = {
            let years: Vec<i32> = lookup
                .iter()
                .filter_map(|p| p.birth_date.as_ref().and_then(|d| extract_year(d)))
                .collect();
            (years.iter().copied().min(), years.iter().copied().max())
        };

        // ── DB status counts ──────────────────────────────────────────────────
        let rel_count = self
            .db_status
            .as_ref()
            .and_then(|s| s.counts.get("relationships").copied())
            .unwrap_or(0) as usize;
        let media_count = self
            .db_status
            .as_ref()
            .and_then(|s| s.counts.get("media_items").copied())
            .unwrap_or(0) as usize;
        let sync_count = self
            .db_status
            .as_ref()
            .and_then(|s| s.counts.get("sync_runs").copied())
            .unwrap_or(0) as usize;

        // ── Births-by-decade data ─────────────────────────────────────────────
        let decades = birth_decades(lookup);
        let max_count = decades.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);

        // ── Top stat cards ────────────────────────────────────────────────────
        let stat_row = div()
            .flex()
            .flex_row()
            .gap_2()
            .px_3()
            .pt_3()
            .child(stat_card(
                format_count(person_count),
                "Personas",
                0x3B82F6,
                theme,
            ))
            .child(stat_card(
                format_count(rel_count),
                "Relaciones",
                0x10B981,
                theme,
            ))
            .child(stat_card(
                format_count(media_count),
                "Multimedia",
                0x8B5CF6,
                theme,
            ))
            .child(stat_card(
                format_count(sync_count),
                "Sincron.",
                0xF59E0B,
                theme,
            ));

        // ── Birth decade bar chart ────────────────────────────────────────────
        // Bar positions are computed inside the canvas using actual bounds width
        // so the chart is fully responsive.
        const CHART_H: f32 = 80.0;
        const PAD_T: f32 = 4.0;
        const BAR_GAP: f32 = 2.0;
        let max_c = max_count as f32;

        // Pass (decade, count) pairs into the canvas closure
        let decades_for_canvas: Vec<(i32, usize)> = decades.clone();

        let chart_element: gpui::AnyElement = if decades.is_empty() {
            div()
                .h(px(CHART_H + PAD_T + 4.0))
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_xs().text_color(c_dis).child(t.info_no_births))
                .into_any_element()
        } else {
            let accent_color = c_accent;

            canvas(
                move |_, _, _| {},
                move |bounds, _, window: &mut gpui::Window, _| {
                    let origin_x = f32::from(bounds.origin.x);
                    let origin_y = f32::from(bounds.origin.y);
                    let chart_w = f32::from(bounds.size.width);
                    let n_bars = decades_for_canvas.len().max(1);
                    let bar_w_px = ((chart_w / n_bars as f32) - BAR_GAP).max(4.0);

                    for (i, (_, count)) in decades_for_canvas.iter().enumerate() {
                        let bh = (*count as f32 / max_c) * CHART_H;
                        if bh < 0.5 {
                            continue;
                        }
                        let x = i as f32 * (bar_w_px + BAR_GAP);
                        let y = PAD_T + CHART_H - bh;
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(origin_x + x), px(origin_y + y)),
                                gpui::size(px(bar_w_px), px(bh)),
                            ),
                            accent_color,
                        ));
                    }
                },
            )
            .w_full()
            .h(px(CHART_H + PAD_T + 4.0))
            .into_any_element()
        };

        // Decade label row (below chart — text elements since canvas can't render fonts)
        let label_row: gpui::AnyElement = if !decades.is_empty() {
            let mut row = div().flex().flex_row();
            for (decade, count) in decades.iter() {
                row = row.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .text_center()
                                .child(format!("{}'s", decade)),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(c_dis)
                                .text_center()
                                .child(count.to_string()),
                        ),
                );
            }
            row.into_any_element()
        } else {
            div().into_any_element()
        };

        let chart_section = div()
            .mx_3()
            .mt_2()
            .p_2()
            .bg(c_panel)
            .border_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.info_births_chart),
            )
            .child(chart_element)
            .child(label_row);

        // ── Two-column lower section ──────────────────────────────────────────

        // Left: DB table counts
        let db_counts: gpui::AnyElement = if let Some(status) = &self.db_status {
            let mut col = div().flex().flex_col().gap_0p5();
            let mut sorted: Vec<_> = status.counts.iter().collect();
            sorted.sort_by_key(|(k, _)| k.as_str());
            for (table, count) in &sorted {
                let label = match table.as_str() {
                    "persons" => t.table_persons,
                    "relationships" => t.table_relationships,
                    "person_notes" => t.table_person_notes,
                    "person_sources" => t.table_person_sources,
                    "person_memories" => t.table_person_memories,
                    "media_items" => t.table_media_items,
                    "sync_runs" => t.table_sync_runs,
                    "sync_queue" => t.table_sync_queue,
                    "dna_segments" => t.table_dna_segments,
                    "dna_raw_snps" => t.table_dna_raw_snps,
                    "dna_matches" => t.table_dna_matches,
                    "dna_snp_annotations" => t.table_dna_snp_annotations,
                    _ => t.table_other,
                };
                if label == t.table_other {
                    continue;
                }
                col = col.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .child(div().flex_1().text_color(c_muted).child(label))
                        .child(
                            div()
                                .w(px(70.0))
                                .text_color(c_primary)
                                .child(format_count(*(*count) as usize)),
                        ),
                );
            }
            col.into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(c_dis)
                .child(t.loading_stats)
                .into_any_element()
        };

        let left_col = div()
            .w(gpui::relative(0.5))
            .p_3()
            .bg(c_panel)
            .border_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .mb_1()
                    .child(t.info_db_tables),
            )
            .child(db_counts);

        // Right: Person analytics
        let pct = |n: usize| -> String {
            if person_count == 0 {
                "—".to_string()
            } else {
                format!("{:.0}%", n as f64 / person_count as f64 * 100.0)
            }
        };

        fn analytics_row(
            label: &'static str,
            value: String,
            pct_str: String,
            theme: &crate::gui::theme::AppTheme,
        ) -> impl IntoElement {
            let c_muted = theme.tokens.colors.text.muted;
            let c_primary = theme.tokens.colors.text.primary;
            let c_dis = theme.tokens.colors.text.disabled;
            div()
                .flex()
                .flex_row()
                .gap_2()
                .text_xs()
                .child(div().flex_1().text_color(c_muted).child(label))
                .child(div().w(px(55.0)).text_color(c_primary).child(value))
                .child(div().w(px(45.0)).text_color(c_dis).child(pct_str))
        }

        let right_col = div()
            .w(gpui::relative(0.5))
            .p_3()
            .bg(c_panel)
            .border_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .mb_1()
                    .child(t.info_people_stats),
            )
            .child(analytics_row(
                "Con fecha de nacimiento",
                format_count(with_birth),
                pct(with_birth),
                theme,
            ))
            .child(analytics_row(
                "Con fecha de fallecimiento",
                format_count(with_death),
                pct(with_death),
                theme,
            ))
            .child(analytics_row(
                "Vinculados a FamilySearch",
                format_count(with_fs),
                pct(with_fs),
                theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .text_xs()
                    .mt_1()
                    .child(
                        div()
                            .flex_1()
                            .text_color(c_muted)
                            .child(t.info_oldest_birth),
                    )
                    .child(
                        div().w(px(100.0)).text_color(c_primary).child(
                            earliest_birth
                                .map(|y| y.to_string())
                                .unwrap_or_else(|| "—".to_string()),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .text_color(c_muted)
                            .child(t.info_newest_birth),
                    )
                    .child(
                        div().w(px(100.0)).text_color(c_primary).child(
                            latest_birth
                                .map(|y| y.to_string())
                                .unwrap_or_else(|| "—".to_string()),
                        ),
                    ),
            )
            .when(self.dna.loaded, |d| {
                d.child(
                    div()
                        .mt_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(c_border)
                        .text_xs()
                        .text_color(c_muted)
                        .child(format!(
                            "ADN cargado: {}",
                            self.dna.person_id.as_deref().unwrap_or("—")
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .child(div().flex_1().text_color(c_muted).child(t.info_dna_matches))
                        .child(
                            div().w(px(100.0)).text_color(c_primary).child(
                                self.dna
                                    .matches
                                    .as_ref()
                                    .map(|m| format_count(m.items.len()))
                                    .unwrap_or_else(|| "—".to_string()),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .child(div().flex_1().text_color(c_muted).child(t.info_snps_loaded))
                        .child(
                            div()
                                .w(px(100.0))
                                .text_color(c_primary)
                                .child(format_count(self.dna.chr_ui.total)),
                        ),
                )
            });

        let columns = div()
            .flex()
            .flex_row()
            .gap_2()
            .mx_3()
            .mt_2()
            .child(left_col)
            .child(right_col);

        // ── Extended stats sections (Fase 15) ─────────────────────────────────
        let ext_stats_area = self.render_extended_stats_sections(
            t, theme, c_border, c_panel, c_muted, c_primary, c_dis, c_accent, cx,
        );

        // ── DB path footer ────────────────────────────────────────────────────
        let footer = div()
            .px_3()
            .py_2()
            .mt_2()
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_2()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.info_database_label),
            )
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(c_dis)
                    .child(self.db_path.display().to_string()),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(
                div()
                    .id("info-scroll")
                    .flex_grow()
                    .overflow_scroll()
                    .scrollbar_width(px(8.0))
                    .flex()
                    .flex_col()
                    .pb_3()
                    .child(stat_row)
                    .child(chart_section)
                    .child(columns)
                    .child(ext_stats_area),
            )
            .child(footer)
    }

    fn render_extended_stats_sections(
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
        let geo_expanded = self.stats_geo_expanded;
        let lon_expanded = self.stats_longevity_expanded;
        let sur_expanded = self.stats_surnames_expanded;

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

// ── Helpers ───────────────────────────────────────────────────────────────────

fn format_count(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
