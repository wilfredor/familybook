/// DNA Summary dashboard (tab index 0).
///
/// A cross-tab overview: data-availability badges, stat cards pulled from every
/// loaded sub-module (matches, ethnicity, haplogroups, SNPs, ROH, clusters),
/// top-matches mini-list, top-ethnicity mini-bars, and quick-navigate buttons.
use gpui::{Context, IntoElement, div, prelude::*, px, rgb};

use crate::gui::messages::DnaMsg;
use crate::gui::{GpuiRoot, i18n};
use crate::gui::theme::AppTheme;

// ── colour helpers ────────────────────────────────────────────────────────────

fn avail_color(ok: bool) -> u32 {
    if ok { 0x22C55E } else { 0xE5E7EB }
}

/// Availability badge: coloured dot + label.
fn avail_badge(label: String, ok: bool, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    let color = avail_color(ok);
    let c_muted = theme.tokens.colors.text.muted;
    let c_dis = theme.tokens.colors.text.disabled;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded_full()
                .bg(gpui::Rgba::from(rgb(color))),
        )
        .child(
            div()
                .text_xs()
                .text_color(if ok { c_muted } else { c_dis })
                .child(label),
        )
}

/// Stat card: big number + label + optional sub-label.
fn stat_card(
    value: &str,
    label: &'static str,
    sub: Option<String>,
    color: u32,
    tab_target: u8,
    theme: &crate::gui::theme::AppTheme,
    cx: &mut Context<GpuiRoot>,
) -> impl IntoElement {
    let c_border = theme.tokens.colors.border.default;
    let c_panel = theme.tokens.colors.bg.panel;
    let c_muted = theme.tokens.colors.text.muted;
    let c_dis = theme.tokens.colors.text.disabled;
    let value_s = value.to_string();
    div()
        .id(("dna_stat_card", tab_target as usize))
        .flex_1()
        .p_2()
        .bg(c_panel)
        .border_1()
        .border_color(c_border)
        .rounded(theme.corner(4.0))
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .text_lg()
                .text_color(gpui::Rgba::from(rgb(color)))
                .child(value_s),
        )
        .child(div().text_xs().text_color(c_muted).child(label))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.handle_message(DnaMsg::SetDnaTab(tab_target), cx);
        }))
        .when(sub.is_some(), move |d| {
            d.child(
                div()
                    .text_xs()
                    .text_color(c_dis)
                    .child(sub.clone().unwrap_or_default()),
            )
        })
}

// ── Main render ───────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_summary_dashboard(
        &mut self,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let bg_app = theme.tokens.colors.bg.app;

        // ── Gather data ───────────────────────────────────────────────────────
        let summary = self.dna.summary.as_ref();
        let matches = self.dna.matches.as_ref();
        let ethnicity = self.dna.ethnicity.as_ref();
        let haplogroups = self.dna.haplogroups.as_ref();

        let match_count = matches.map(|m| m.items.len()).unwrap_or(0);
        let top_match = matches.and_then(|m| m.items.first());
        let top_match_cm = top_match.and_then(|m| m.total_cm).unwrap_or(0.0);
        let top_match_name = top_match.map(|m| m.match_name.as_str()).unwrap_or("—");

        let eth_count = ethnicity.map(|e| e.items.len()).unwrap_or(0);
        let top_eth = ethnicity.and_then(|e| e.items.first());

        let y_haplo = haplogroups
            .and_then(|h| h.y_haplogroup.as_deref())
            .unwrap_or("—");
        let mt_haplo = haplogroups
            .and_then(|h| h.mt_haplogroup.as_deref())
            .unwrap_or("—");

        let snp_total = self.dna.chr_ui.total;
        let snp_annot = self
            .dna
            .chr_ui
            .genome_stats
            .as_ref()
            .map(|s| s.annotated_snps)
            .unwrap_or(0);
        let het_rate = self.dna.chr_ui.genome_stats.as_ref().map(|s| s.het_rate);

        let roh_count = self.dna.analysis_ui.roh_segments.len();
        let roh_mbp = self
            .dna
            .analysis_ui
            .roh_summary
            .as_ref()
            .map(|s| s.total_roh_mbp)
            .unwrap_or(0.0);
        let roh_auto = self
            .dna
            .analysis_ui
            .roh_summary
            .as_ref()
            .map(|s| s.autozygosity_pct)
            .unwrap_or(0.0);

        let cluster_count = self.dna.analysis_ui.clusters.len();
        let largest_cl = self
            .dna
            .analysis_ui
            .clusters
            .iter()
            .map(|c| c.match_names.len())
            .max()
            .unwrap_or(0);

        let source_str = summary
            .and_then(|s| s.source.as_deref())
            .unwrap_or(t.dna_source_unknown)
            .to_string();

        // ── Header ────────────────────────────────────────────────────────────
        let header = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(c_primary)
                    .child(t.dna_summary_title),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(format!("{} {source_str}", t.dna_source_prefix)),
            )
            .child({
                let person_label = self
                    .dna
                    .person_id
                    .as_deref()
                    .and_then(|pid| {
                        self.explorer
                            .person_lookup
                            .iter()
                            .find(|p| p.person_id == pid)
                            .and_then(|p| p.name.as_deref())
                    })
                    .unwrap_or("—")
                    .to_string();
                div()
                    .ml_auto()
                    .text_xs()
                    .text_color(c_accent)
                    .child(person_label)
            });

        // ── Availability badges ───────────────────────────────────────────────
        let (has_seg, has_snp, has_eth, has_haplo, has_matches_flag) = summary
            .map(|s| {
                (
                    s.has_segments,
                    s.has_raw_snps,
                    s.has_ethnicity,
                    s.has_haplogroups,
                    s.has_matches,
                )
            })
            .unwrap_or((false, false, false, false, false));

        let avail_row = div()
            .px_3()
            .py_2()
            .bg(bg_app)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(div().text_xs().text_color(c_muted).child(t.dna_data_label))
            .child(avail_badge(
                t.dna_badge_segments.to_string(),
                has_seg,
                theme,
            ))
            .child(avail_badge(t.dna_badge_snps.to_string(), has_snp, theme))
            .child(avail_badge(
                t.dna_badge_ethnicity.to_string(),
                has_eth,
                theme,
            ))
            .child(avail_badge(
                t.dna_badge_haplogroups.to_string(),
                has_haplo,
                theme,
            ))
            .child(avail_badge(
                t.dna_badge_matches.to_string(),
                has_matches_flag,
                theme,
            ));

        // ── Stat cards row ────────────────────────────────────────────────────
        let seg_count = summary.map(|s| s.segment_count).unwrap_or(0);
        let seg_total_cm = summary.map(|s| s.segment_total_cm).unwrap_or(0.0);

        let match_sub = if match_count > 0 {
            Some(format!(
                "{} {} ({:.0} cM)",
                t.dna_card_top_prefix,
                truncate(top_match_name, 18),
                top_match_cm
            ))
        } else {
            None
        };

        let snp_sub = if snp_total > 0 {
            het_rate.map(|h| format!("Het: {:.1}%", h * 100.0))
        } else {
            None
        };

        let roh_sub = if roh_count > 0 {
            Some(format!("{:.1} Mbp \u{00b7} {:.2}%", roh_mbp, roh_auto))
        } else {
            None
        };

        let cluster_sub = if cluster_count > 0 {
            Some(format!(
                "{} {} matches",
                t.dna_card_largest_cluster, largest_cl
            ))
        } else {
            None
        };

        let seg_sub = if seg_count > 0 {
            Some(format!("{} {:.0} cM", t.dna_card_total_cm, seg_total_cm))
        } else {
            None
        };

        let top_eth_sub = top_eth.map(|e| {
            format!(
                "{} {} {:.0}%",
                t.dna_card_top_prefix,
                truncate(&e.region, 14),
                e.percentage
            )
        });

        let cards_row = div()
            .px_3()
            .pt_2()
            .pb_1()
            .flex()
            .flex_row()
            .gap_2()
            .child(stat_card(
                &fmt_count(match_count),
                t.dna_card_matches,
                match_sub,
                0x3B82F6,
                2,
                theme,
                cx,
            ))
            .child(stat_card(
                &fmt_count(seg_count),
                t.dna_card_ibd_segments,
                seg_sub,
                0x06B6D4,
                4,
                theme,
                cx,
            ))
            .child(stat_card(
                &fmt_snp(snp_total),
                t.dna_card_snps,
                snp_sub,
                0x8B5CF6,
                6,
                theme,
                cx,
            ))
            .child(stat_card(
                &fmt_count(eth_count),
                t.dna_card_regions,
                top_eth_sub,
                0x10B981,
                1,
                theme,
                cx,
            ))
            .child(stat_card(
                &fmt_count(roh_count),
                t.dna_card_roh,
                roh_sub,
                0xF59E0B,
                6,
                theme,
                cx,
            ))
            .child(stat_card(
                &fmt_count(cluster_count),
                t.dna_card_clusters,
                cluster_sub,
                0xEF4444,
                10,
                theme,
                cx,
            ));

        // ── Two-column lower section ──────────────────────────────────────────

        // Left: Top matches
        let mut top_matches_col = div()
            .flex()
            .flex_col()
            .w(gpui::relative(0.5))
            .border_r_1()
            .border_color(c_border);

        top_matches_col = top_matches_col.child(
            div()
                .px_3()
                .py_1()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .text_xs()
                .text_color(c_muted)
                .child(t.dna_top_matches_hint),
        );

        if let Some(resp) = self.dna.matches.as_ref() {
            for (i, m) in resp.items.iter().take(8).enumerate() {
                let cm = m.total_cm.unwrap_or(0.0);
                let side = m.side.as_deref().unwrap_or("?");
                let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
                let name_trunc = truncate(&m.match_name, 26).to_string();
                let side_color = match side {
                    "paternal" => 0x3B82F6u32,
                    "maternal" => 0xEC4899u32,
                    _ => 0x9CA3AFu32,
                };
                top_matches_col = top_matches_col.child(
                    div()
                        .id(("sum_match_row", i))
                        .px_3()
                        .py_1()
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(c_border)
                        .cursor_pointer()
                        .hover(move |h| h.bg(c_panel))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(20.0))
                                .text_xs()
                                .text_color(c_dis)
                                .child(format!("{}", i + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(c_primary)
                                .child(name_trunc),
                        )
                        .child(
                            div()
                                .w(px(60.0))
                                .text_xs()
                                .text_color(c_accent)
                                .child(format!("{cm:.0} cM")),
                        )
                        .child(
                            div()
                                .px_1()
                                .rounded(theme.corner(2.0))
                                .bg(gpui::Rgba::from(rgb(side_color)))
                                .text_xs()
                                .text_color(gpui::Hsla::from(rgb(0xFFFFFFu32)))
                                .child(if side == "paternal" {
                                    "P"
                                } else if side == "maternal" {
                                    "M"
                                } else {
                                    "?"
                                }),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(DnaMsg::SetDnaTab(2), cx);
                        })),
                );
            }
        } else {
            top_matches_col = top_matches_col.child(
                div()
                    .px_3()
                    .py_4()
                    .text_xs()
                    .text_color(c_dis)
                    .child(t.dna_no_matches_loaded),
            );
        }

        // Right: Top ethnicity with coloured bars + haplogroups
        let mut right_col = div().flex().flex_col().w(gpui::relative(0.5));

        right_col = right_col.child(
            div()
                .px_3()
                .py_1()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .text_xs()
                .text_color(c_muted)
                .child(t.dna_ethnicity_hint),
        );

        if let Some(eth) = self.dna.ethnicity.as_ref() {
            for (i, item) in eth.items.iter().take(8).enumerate() {
                let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
                let bar_w = (item.percentage / 100.0 * 140.0).max(2.0) as f32;
                let color = region_color(&item.region);
                let pct_str = format!("{:.1}%", item.percentage);
                let reg = truncate(&item.region, 24).to_string();
                right_col = right_col.child(
                    div()
                        .id(("sum_eth_row", i))
                        .px_3()
                        .py_1()
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(c_border)
                        .cursor_pointer()
                        .hover(move |h| h.bg(c_panel))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().text_xs().text_color(c_muted).child(reg))
                        .child(
                            div()
                                .w(px(140.0))
                                .h(px(8.0))
                                .rounded(theme.corner(2.0))
                                .bg(gpui::Rgba::from(rgb(0xE5E7EBu32)))
                                .child(
                                    div()
                                        .h(px(8.0))
                                        .w(px(bar_w))
                                        .rounded(theme.corner(2.0))
                                        .bg(gpui::Rgba::from(rgb(color))),
                                ),
                        )
                        .child(
                            div()
                                .w(px(44.0))
                                .text_xs()
                                .text_color(c_accent)
                                .child(pct_str),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(DnaMsg::SetDnaTab(1), cx);
                        })),
                );
            }
        } else {
            right_col = right_col.child(
                div()
                    .px_3()
                    .py_4()
                    .text_xs()
                    .text_color(c_dis)
                    .child(t.dna_no_ethnicity),
            );
        }

        // ── Haplogroups + SNP annotation strip ───────────────────────────────
        let haplo_row = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_haplogroups_label),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(div().text_xs().text_color(c_dis).child(t.dna_y_paternal))
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(theme.corner(3.0))
                            .bg(gpui::Rgba::from(rgb(0x3B82F6u32)))
                            .text_xs()
                            .text_color(gpui::Hsla::from(rgb(0xFFFFFFu32)))
                            .child(y_haplo.to_string()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(div().text_xs().text_color(c_dis).child(t.dna_mt_maternal))
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(theme.corner(3.0))
                            .bg(gpui::Rgba::from(rgb(0xEC4899u32)))
                            .text_xs()
                            .text_color(gpui::Hsla::from(rgb(0xFFFFFFu32)))
                            .child(mt_haplo.to_string()),
                    ),
            )
            .when(snp_annot > 0, move |d| {
                d.child(div().ml_auto().text_xs().text_color(c_dis).child(format!(
                    "{} {}",
                    fmt_count(snp_annot as usize),
                    t.dna_snps_annotated
                )))
            });

        // ── Missing-data shortcuts ────────────────────────────────────────────
        // Show a compact hint row for each data type that is completely absent.
        let missing_hint = t.dna_missing_import_hint;
        let mut missing_row = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .items_center();

        let any_missing = !has_seg || !has_snp || !has_eth || !has_haplo || !has_matches_flag;
        if any_missing {
            if !has_seg {
                missing_row = missing_row.child(missing_shortcut(
                    t.dna_badge_segments,
                    missing_hint,
                    4,
                    c_dis,
                    c_border,
                    theme,
                    cx,
                ));
            }
            if !has_snp {
                missing_row = missing_row.child(missing_shortcut(
                    t.dna_badge_snps,
                    missing_hint,
                    4,
                    c_dis,
                    c_border,
                    theme,
                    cx,
                ));
            }
            if !has_eth {
                missing_row = missing_row.child(missing_shortcut(
                    t.dna_badge_ethnicity,
                    missing_hint,
                    1,
                    c_dis,
                    c_border,
                    theme,
                    cx,
                ));
            }
            if !has_haplo {
                missing_row = missing_row.child(missing_shortcut(
                    t.dna_badge_haplogroups,
                    missing_hint,
                    1,
                    c_dis,
                    c_border,
                    theme,
                    cx,
                ));
            }
            if !has_matches_flag {
                missing_row = missing_row.child(missing_shortcut(
                    t.dna_badge_matches,
                    missing_hint,
                    2,
                    c_dis,
                    c_border,
                    theme,
                    cx,
                ));
            }
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(header)
            .child(avail_row)
            .child(cards_row)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(top_matches_col)
                    .child(right_col),
            )
            .when(any_missing, |d| d.child(missing_row))
            .child(haplo_row)
            .into_any_element()
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Compact "missing data" pill that navigates to `tab` on click.
fn missing_shortcut(
    data_name: &'static str,
    hint: &'static str,
    tab: u8,
    c_dis: gpui::Hsla,
    c_border: gpui::Hsla,
    theme: &AppTheme,
    cx: &mut Context<GpuiRoot>,
) -> impl IntoElement {
    div()
        .id(("missing_hint", tab as usize))
        .px_2()
        .py_0p5()
        .border_1()
        .border_color(c_border)
        .rounded(theme.corner(4.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .w(px(6.0))
                .h(px(6.0))
                .rounded_full()
                .bg(gpui::Rgba::from(rgb(0xE5E7EBu32))),
        )
        .child(
            div()
                .text_xs()
                .text_color(c_dis)
                .child(format!("{data_name}: {hint}")),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.handle_message(DnaMsg::SetDnaTab(tab), cx);
        }))
}

pub(crate) fn region_color(region: &str) -> u32 {
    let r = region.to_lowercase();
    if r.contains("euro")
        || r.contains("brit")
        || r.contains("scan")
        || r.contains("german")
        || r.contains("iberi")
        || r.contains("mediter")
        || r.contains("franc")
        || r.contains("ital")
        || r.contains("east euro")
    {
        0x3B82F6
    } else if r.contains("africa")
        || r.contains("nigeri")
        || r.contains("senegam")
        || r.contains("ghani")
        || r.contains("congol")
        || r.contains("east afr")
    {
        0xF59E0B
    } else if r.contains("americ")
        || r.contains("latin")
        || r.contains("carib")
        || r.contains("mexic")
        || r.contains("andean")
        || r.contains("indigenous")
    {
        0x22C55E
    } else if r.contains("east asia")
        || r.contains("china")
        || r.contains("japan")
        || r.contains("korea")
        || r.contains("southeast")
        || r.contains("malay")
    {
        0xEF4444
    } else if r.contains("middl")
        || r.contains("arab")
        || r.contains("jewish")
        || r.contains("levant")
        || r.contains("anatol")
        || r.contains("ashkenaz")
    {
        0x8B5CF6
    } else if r.contains("south asia")
        || r.contains("india")
        || r.contains("pakistan")
        || r.contains("bangla")
        || r.contains("sri lanka")
    {
        0xF97316
    } else if r.contains("central asia") || r.contains("mongol") || r.contains("siberi") {
        0x6366F1
    } else {
        0x9CA3AF
    }
}

fn truncate(s: &str, max: usize) -> &str {
    if s.len() <= max { s } else { &s[..max] }
}

fn fmt_count(n: usize) -> String {
    if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn fmt_snp(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.0}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
