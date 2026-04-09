/// Kinship Analysis tab (tab index 8).
///
/// Layout:
///   Top bar   — genome-wide kinship summary chips.
///   Left 55%  — Match list sorted by total cM, with predicted relationship badges.
///               Clicking a row shows segment details on the right.
///   Right 45% — Toggle between:
///               a) Selected match detail: total cM, segments, chromosome map.
///               b) Triangulation groups: chromosome regions covered by ≥ 2 matches.
use gpui::{Context, IntoElement, SharedString, div, prelude::*, px, rgb};

use crate::gui::i18n;
use familybook::dna::kinship::{
    RELATIONSHIP_TIERS, compute_kinship_stats, find_triangulation_groups, predict_relationship,
    relationship_color,
};

use crate::gui::GpuiRoot;
use crate::gui::theme::ThemeMode;
use crate::gui::messages::DnaMsg;

// ── Chromosome order helper ───────────────────────────────────────────────────

fn chr_sort_key(c: &str) -> u32 {
    c.parse::<u32>().unwrap_or(if c == "X" {
        23
    } else if c == "Y" {
        24
    } else {
        25
    })
}

// ── Main render ──────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_kinship(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_hover = theme.tokens.colors.bg.hover;
        let show_tri = self.dna.analysis_ui.kinship_show_tri;

        // Guard: matches must be loaded.
        let Some(ref matches_resp) = self.dna.matches else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.dna_kinship_load_hint),
                )
                .into_any_element();
        };

        let items = &matches_resp.items;

        if items.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.dna_kinship_no_matches),
                )
                .into_any_element();
        }

        // Compute triangulation groups lazily (first time tab is viewed or on demand).
        if !self.dna.analysis_ui.tri_computed {
            let groups = find_triangulation_groups(items);
            self.dna.analysis_ui.tri_groups = groups;
            self.dna.analysis_ui.tri_computed = true;
        }

        let stats = compute_kinship_stats(items, &self.dna.analysis_ui.tri_groups);
        let selected = self.dna.analysis_ui.kinship_selected;

        // ── Summary bar ───────────────────────────────────────────────────────
        let summary_bar = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(kinship_chip(
                &stats.total_matches.to_string(),
                t.kinship_chip_matches,
                c_muted,
                c_accent,
            ))
            .child(kinship_chip(
                &format!("{:.0}", stats.total_unique_cm),
                t.kinship_chip_total_cm,
                c_muted,
                c_accent,
            ))
            .child(kinship_chip(
                &stats.close_matches.to_string(),
                t.kinship_chip_close,
                c_muted,
                rgb(0xEF4444),
            ))
            .child(kinship_chip(
                &stats.medium_matches.to_string(),
                t.kinship_chip_medium,
                c_muted,
                rgb(0xF59E0B),
            ))
            .child(kinship_chip(
                &stats.distant_matches.to_string(),
                t.kinship_chip_distant,
                c_muted,
                rgb(0x22C55E),
            ))
            .child(kinship_chip(
                &stats.tri_groups_total.to_string(),
                t.kinship_chip_tri_groups,
                c_muted,
                rgb(0x8B5CF6),
            ))
            .child(kinship_chip(
                &stats.tri_groups_3plus.to_string(),
                t.kinship_chip_tri_3,
                c_muted,
                rgb(0x6366F1),
            ))
            .child(
                div()
                    .id("tri_compute_btn")
                    .ml_auto()
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if show_tri { c_accent } else { c_muted })
                    .hover(move |h| h.bg(c_hover))
                    .child(if show_tri {
                        t.dna_kinship_match_detail
                    } else {
                        t.dna_kinship_triang_groups
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(DnaMsg::ToggleKinshipPanel, cx);
                    })),
            );

        // ── Panels ────────────────────────────────────────────────────────────
        let left_panel = self.render_match_list(cx);
        let right_panel = if show_tri {
            self.render_triangulation_panel(cx)
        } else {
            self.render_match_detail(selected, cx)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(summary_bar)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .w(gpui::relative(0.55))
                            .h_full()
                            .border_r_1()
                            .border_color(c_border)
                            .child(left_panel),
                    )
                    .child(div().flex_1().h_full().child(right_panel)),
            )
            .into_any_element()
    }

    // ── Match list ────────────────────────────────────────────────────────────

    fn render_match_list(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let items = match &self.dna.matches {
            Some(r) => &r.items,
            None => return div().into_any_element(),
        };

        let mut col = div()
            .size_full()
            .id("kinship_match_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col();

        // Header
        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().flex_1().child(t.col_name))
                .child(div().w(px(65.0)).child(t.col_total_cm))
                .child(div().w(px(35.0)).child(t.col_segs))
                .child(div().flex_1().child(t.col_est_relation)),
        );

        for (i, item) in items.iter().enumerate() {
            let selected = self.dna.analysis_ui.kinship_selected == Some(i);
            let total_cm = item.total_cm.unwrap_or(0.0);
            let color_hex = relationship_color(total_cm);
            let rel_label = predict_relationship(total_cm);
            let seg_count = item.segments.len();

            let row_bg = if selected {
                theme.tokens.colors.bg.hover
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let hover_bg = theme.tokens.colors.bg.hover;

            // Side indicator dot
            let side_color = match item.side.as_deref() {
                Some("maternal") => 0xEC4899u32,
                Some("paternal") => 0x3B82F6u32,
                _ => 0x9CA3AFu32,
            };

            col = col.child(
                div()
                    .id(SharedString::from(format!("km_{i}")))
                    .px_2()
                    .py_0p5()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |h| h.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new = if this.dna.analysis_ui.kinship_selected == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        this.handle_message(DnaMsg::SelectKinshipMatch(new), cx);
                    }))
                    .child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(rgb(side_color)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.primary)
                            .child(item.match_name.clone()),
                    )
                    .child(
                        div()
                            .w(px(65.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .child(format!("{:.1}", total_cm)),
                    )
                    .child(
                        div()
                            .w(px(35.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(seg_count.to_string()),
                    )
                    .child(
                        div().flex_1().flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(theme.corner(2.0))
                                .bg(rgb(color_hex))
                                .text_xs()
                                .text_color(rgb(0xFFFFFF))
                                .child(rel_label),
                        ),
                    ),
            );
        }

        col.into_any_element()
    }

    // ── Match detail panel ────────────────────────────────────────────────────

    fn render_match_detail(
        &self,
        selected: Option<usize>,
        _cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);

        let item = selected.and_then(|i| self.dna.matches.as_ref()?.items.get(i));

        let Some(item) = item else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_select_match_segments),
                )
                .into_any_element();
        };

        let total_cm = item.total_cm.unwrap_or(0.0);
        let rel_label = predict_relationship(total_cm);
        let color_hex = relationship_color(total_cm);
        let seg_count = item.segments.len();

        // Chromosome coverage mini-map (canvas-based bar per chromosome).
        // Group segments by chromosome, collect ranges.
        let mut by_chr: std::collections::BTreeMap<String, Vec<(i64, i64)>> =
            std::collections::BTreeMap::new();
        for seg in &item.segments {
            by_chr
                .entry(seg.chromosome.clone())
                .or_default()
                .push((seg.start_pos, seg.end_pos));
        }
        let mut chr_list: Vec<(String, Vec<(i64, i64)>)> = by_chr.into_iter().collect();
        chr_list.sort_by_key(|(c, _)| chr_sort_key(c));

        // Build the segment list.
        let mut segs_col = div().flex().flex_col().gap_0p5();
        let mut sorted_segs: Vec<_> = item.segments.iter().collect();
        sorted_segs.sort_by_key(|s| (chr_sort_key(&s.chromosome), s.start_pos));

        segs_col = segs_col.child(
            div()
                .px_1()
                .py_0p5()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(30.0)).child(t.col_chr))
                .child(div().w(px(90.0)).child(t.col_start))
                .child(div().w(px(90.0)).child(t.col_end))
                .child(div().w(px(55.0)).child(t.col_cm))
                .child(div().flex_1().child(t.col_side)),
        );

        for seg in &sorted_segs {
            let cm_str = seg
                .centimorgans
                .map(|c| format!("{c:.2}"))
                .unwrap_or_else(|| "—".into());
            segs_col = segs_col.child(
                div()
                    .px_1()
                    .py_0p5()
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .text_xs()
                    .child(
                        div()
                            .w(px(30.0))
                            .text_color(theme.tokens.colors.accent.default)
                            .child(seg.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(90.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{}", seg.start_pos)),
                    )
                    .child(
                        div()
                            .w(px(90.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{}", seg.end_pos)),
                    )
                    .child(
                        div()
                            .w(px(55.0))
                            .text_color(theme.tokens.colors.text.primary)
                            .child(cm_str),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(seg.branch_side.clone().unwrap_or_else(|| "—".into())),
                    ),
            );
        }

        div()
            .size_full()
            .id("match_detail_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col()
            .p_2()
            .gap_2()
            // Header
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(item.match_name.clone()),
                    )
                    .child(
                        div()
                            .px_1()
                            .rounded(theme.corner(2.0))
                            .bg(rgb(color_hex))
                            .text_xs()
                            .text_color(rgb(0xFFFFFF))
                            .child(rel_label),
                    )
                    .when_some(item.side.clone(), |d, side| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(format!("{} {side}", t.kinship_side_label)),
                        )
                    }),
            )
            // Stats chips
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(detail_chip(
                        &format!("{:.1} cM", total_cm),
                        t.kinship_total_cm_chip,
                        theme,
                    ))
                    .child(detail_chip(
                        &seg_count.to_string(),
                        t.dna_roh_segments,
                        theme,
                    ))
                    .when_some(
                        item.segments
                            .iter()
                            .filter_map(|s| s.centimorgans)
                            .reduce(f64::max),
                        |d, max_cm| {
                            d.child(detail_chip(
                                &format!("{max_cm:.2}"),
                                t.kinship_longest_seg,
                                theme,
                            ))
                        },
                    )
                    .child(detail_chip(
                        &chr_list.len().to_string(),
                        t.col_chromosomes,
                        theme,
                    )),
            )
            // Chromosome coverage
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.dna_chr_coverage),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .children(chr_list.iter().map(|(chr, _)| {
                        div()
                            .px_1()
                            .rounded(theme.corner(2.0))
                            .bg(rgb(0x3B82F6))
                            .text_xs()
                            .text_color(rgb(0xFFFFFF))
                            .child(format!("chr{chr}"))
                    })),
            )
            // Segment table
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(t.dna_shared_segments),
            )
            .child(segs_col)
            .into_any_element()
    }

    // ── Triangulation groups panel ────────────────────────────────────────────

    fn render_triangulation_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let groups = &self.dna.analysis_ui.tri_groups;

        if groups.is_empty() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_no_triang),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_triang_hint),
                )
                .into_any_element();
        }

        let tri_3plus = groups.iter().filter(|g| g.match_names.len() >= 3).count();
        let pairs = groups.iter().filter(|g| g.match_names.len() == 2).count();

        let mut col = div()
            .size_full()
            .id("tri_scroll")
            .overflow_scroll()
            .scrollbar_width(px(if theme.mode == ThemeMode::Win95 { 16.0 } else { 8.0 }))
            .flex()
            .flex_col();

        // Summary
        col = col.child(
            div()
                .px_2()
                .py_2()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.dna_triang_groups_title),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .flex_wrap()
                        .child(detail_chip(
                            &groups.len().to_string(),
                            "Grupos totales",
                            theme,
                        ))
                        .child(detail_chip(
                            &tri_3plus.to_string(),
                            "Grupos ≥3 matches",
                            theme,
                        ))
                        .child(detail_chip(&pairs.to_string(), "Pares", theme)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_triang_desc),
                ),
        );

        // Header
        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(30.0)).child(t.col_chr))
                .child(div().w(px(80.0)).child(t.col_start_mbp))
                .child(div().w(px(80.0)).child(t.col_end_mbp))
                .child(div().w(px(55.0)).child(t.col_mbp))
                .child(div().w(px(30.0)).child(t.col_n))
                .child(div().flex_1().child(t.col_matches)),
        );

        for (i, group) in groups.iter().enumerate() {
            let start_mbp = group.start_bp as f64 / 1_000_000.0;
            let end_mbp = group.end_bp as f64 / 1_000_000.0;
            let len_mbp = group.length_mbp();
            let n = group.match_names.len();
            let bg_color: gpui::Hsla = if n >= 3 {
                gpui::Hsla::from(rgb(0xEDE9FE)) // purple tint for true triangulation
            } else if i % 2 == 0 {
                theme.tokens.colors.bg.app
            } else {
                theme.tokens.colors.bg.panel
            };
            let n_color = if n >= 3 { 0x7C3AEDu32 } else { 0x6B7280u32 };

            col = col.child(
                div()
                    .px_2()
                    .py_0p5()
                    .bg(bg_color)
                    .border_b_1()
                    .border_color(theme.tokens.colors.bg.hover)
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_start()
                    .text_xs()
                    .child(
                        div()
                            .w(px(30.0))
                            .text_color(theme.tokens.colors.accent.default)
                            .child(group.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{start_mbp:.2}")),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{end_mbp:.2}")),
                    )
                    .child(
                        div()
                            .w(px(55.0))
                            .text_color(theme.tokens.colors.text.primary)
                            .child(format!("{len_mbp:.2}")),
                    )
                    .child(
                        div().w(px(30.0)).flex().items_center().child(
                            div()
                                .px_1()
                                .rounded(theme.corner(2.0))
                                .bg(rgb(n_color))
                                .text_color(rgb(0xFFFFFF))
                                .child(n.to_string()),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_0p5()
                            .children(group.match_names.iter().map(|name| {
                                div()
                                    .px_1()
                                    .rounded(theme.corner(2.0))
                                    .bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child(name.clone())
                            })),
                    ),
            );
        }

        // Relationship reference table.
        col = col.child(
            div()
                .mt_2()
                .p_2()
                .bg(theme.tokens.colors.bg.panel)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .child(t.dna_shared_cm_ref),
                )
                .children(RELATIONSHIP_TIERS.iter().map(|tier| {
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded_full()
                                .bg(rgb(tier.color_hex)),
                        )
                        .child(
                            div()
                                .w(px(200.0))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(tier.label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(if tier.max_cm == f64::MAX {
                                    format!("≥ {:.0} cM", tier.min_cm)
                                } else {
                                    format!("{:.0}–{:.0} cM", tier.min_cm, tier.max_cm)
                                }),
                        )
                }))
                .child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_shared_cm_source),
                ),
        );

        let _ = cx;
        col.into_any_element()
    }
}

// ── Small helpers ─────────────────────────────────────────────────────────────

fn kinship_chip(
    value: &str,
    label: &str,
    label_color: gpui::Hsla,
    value_color: impl Into<gpui::Hsla>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .px_2()
        .py_1()
        .child(
            div()
                .text_sm()
                .text_color(value_color.into())
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(label_color)
                .child(label.to_string()),
        )
}

fn detail_chip(value: &str, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .px_2()
        .py_1()
        .bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .rounded(theme.corner(4.0))
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
}
