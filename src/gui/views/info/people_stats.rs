/// People statistics panel — person counts breakdown, oldest/newest birth, DNA analytics.
use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::GpuiRoot;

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

impl GpuiRoot {
    /// People analytics panel (right column).
    pub(super) fn render_people_stats_panel(
        &self,
        t: &'static crate::gui::i18n::Translations,
        theme: &crate::gui::theme::AppTheme,
        c_border: gpui::Hsla,
        c_panel: gpui::Hsla,
        c_muted: gpui::Hsla,
        c_primary: gpui::Hsla,
        _c_dis: gpui::Hsla,
    ) -> impl IntoElement {
        let lookup = &self.explorer.person_lookup;
        let person_count = lookup.len();

        let with_birth = lookup.iter().filter(|p| p.birth_date.is_some()).count();
        let with_death = lookup.iter().filter(|p| p.death_date.is_some()).count();
        let with_fs = lookup.iter().filter(|p| p.fs_id.is_some()).count();
        let (earliest_birth, latest_birth) = {
            let years: Vec<i32> = lookup
                .iter()
                .filter_map(|p| p.birth_date.as_ref().and_then(|d| super::extract_year(d)))
                .collect();
            (years.iter().copied().min(), years.iter().copied().max())
        };

        let pct = |n: usize| -> String {
            if person_count == 0 {
                "—".to_string()
            } else {
                format!("{:.0}%", n as f64 / person_count as f64 * 100.0)
            }
        };

        div()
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
                super::format_count(with_birth),
                pct(with_birth),
                theme,
            ))
            .child(analytics_row(
                "Con fecha de fallecimiento",
                super::format_count(with_death),
                pct(with_death),
                theme,
            ))
            .child(analytics_row(
                "Vinculados a FamilySearch",
                super::format_count(with_fs),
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
                                    .map(|m| super::format_count(m.items.len()))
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
                                .child(super::format_count(self.dna.chr_ui.total)),
                        ),
                )
            })
    }
}
