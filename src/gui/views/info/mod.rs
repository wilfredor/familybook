/// Info / Dashboard view.
///
/// Displays an app-wide overview: stat cards, birth-decade bar chart,
/// database table counts, and person analytics derived from in-memory data.
use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::ThemeMode;

mod db_stats;
mod people_stats;
mod sync_stats;

// ── Year extraction ───────────────────────────────────────────────────────────

/// Pull the first plausible 4-digit year (1200–2100) out of a date string.
pub(super) fn extract_year(s: &str) -> Option<i32> {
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
pub(super) fn birth_decades(
    lookup: &[familybook::db::people::PersonLookupRow],
) -> Vec<(i32, usize)> {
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

pub(super) fn stat_card(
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

// ── Helpers ───────────────────────────────────────────────────────────────────

pub(super) fn format_count(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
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

        // ── Panels ────────────────────────────────────────────────────────────
        let chart_section =
            self.render_db_chart_section(t, c_border, c_panel, c_muted, c_dis, c_accent);

        let left_col = self.render_db_stats_panel(t, c_border, c_panel, c_muted, c_primary, c_dis);

        let right_col =
            self.render_people_stats_panel(t, theme, c_border, c_panel, c_muted, c_primary, c_dis);

        let columns = div()
            .flex()
            .flex_row()
            .gap_2()
            .mx_3()
            .mt_2()
            .child(left_col)
            .child(right_col);

        // ── Extended stats sections ───────────────────────────────────────────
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
                    .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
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
}
