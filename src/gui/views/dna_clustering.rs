/// Cluster Analysis tab (tab index 10).
///
/// Uses IBD segment overlap to group DNA matches into clusters.
/// Each cluster likely corresponds to one ancestral line (grandparent /
/// great-grandparent branch).  The algorithm is the computational equivalent
/// of the "Leeds Method".
///
/// Layout:
///   Top bar   — stats + "Calcular clusters" button + threshold display.
///   Left 40%  — Cluster list sorted by total cM; click to select.
///   Right 60% — Cluster detail: match list + mini chromosome coverage map.
use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use familybook::dna::clustering::{ClusterStats, MatchCluster, compute_clusters};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

// ── Chromosome ordering (used by coverage map) ────────────────────────────────

const CHROMS: [&str; 23] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "X",
];
/// (cen_start_mbp, cen_end_mbp, chr_total_mbp) — hg38
const CEN: [(f32, f32, f32); 23] = [
    (120.7, 128.2, 248.9),
    (91.8, 96.0, 242.2),
    (87.9, 93.9, 198.3),
    (48.1, 51.1, 190.2),
    (46.5, 49.5, 181.5),
    (58.5, 61.0, 170.8),
    (58.0, 61.5, 159.3),
    (43.1, 46.8, 145.1),
    (43.0, 50.3, 138.4),
    (38.0, 41.6, 133.8),
    (51.0, 56.0, 135.1),
    (34.0, 37.8, 133.3),
    (16.0, 17.9, 114.4),
    (16.0, 18.0, 107.0),
    (17.0, 20.0, 102.0),
    (35.3, 46.7, 90.3),
    (22.2, 26.2, 83.3),
    (15.4, 21.0, 80.4),
    (24.5, 27.7, 58.6),
    (26.4, 30.0, 64.4),
    (10.9, 13.0, 46.7),
    (13.7, 16.0, 50.8),
    (60.6, 65.4, 154.3),
];

fn chr_idx(c: &str) -> Option<usize> {
    CHROMS.iter().position(|&x| x == c)
}

// ── Main render ───────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_clustering(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_hover = theme.tokens.colors.bg.hover;

        // Guard: matches must be loaded
        let Some(ref resp) = self.dna.matches else {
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
                        .child(t.dna_cluster_load_hint),
                )
                .into_any_element();
        };

        let n_items = resp.items.len();
        let computed = self.dna.analysis_ui.clusters_computed;
        let min_match = self.dna.analysis_ui.cluster_min_match_cm;
        let min_seg = self.dna.analysis_ui.cluster_min_seg_cm;
        let show_sing = self.dna.analysis_ui.cluster_show_singletons;

        // Compute stats for the summary bar (cheap — just count)
        let stats: Option<ClusterStats> = if computed {
            let (_, s) = compute_clusters(&resp.items, min_match, min_seg);
            Some(s)
        } else {
            None
        };

        // ── Top bar ───────────────────────────────────────────────────────────
        let mut bar = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            // Compute button
            .child(
                div()
                    .id("compute_clusters_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_hover))
                    .child(if computed {
                        t.dna_cluster_recalc
                    } else {
                        t.dna_cluster_calc
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::ComputeClusters, cx);
                    })),
            )
            // Threshold info
            .child(div().text_xs().text_color(c_muted).child(format!(
                "\u{2265}{min_match:.0} cM/match \u{b7} \u{2265}{min_seg:.0} cM/seg"
            )));

        if let Some(ref s) = stats {
            bar = bar
                .child(cluster_chip(
                    &s.total_clusters.to_string(),
                    "Clusters",
                    c_muted,
                    theme,
                ))
                .child(cluster_chip(
                    &s.largest_cluster.to_string(),
                    "Mayor",
                    c_muted,
                    theme,
                ))
                .child(cluster_chip(
                    &s.connected_matches.to_string(),
                    "Agrupados",
                    c_muted,
                    theme,
                ))
                .child(cluster_chip(
                    &s.singleton_clusters.to_string(),
                    "Singletons",
                    c_muted,
                    theme,
                ))
                .child(cluster_chip(
                    &s.analyzed_matches.to_string(),
                    "Analizados",
                    c_muted,
                    theme,
                ));

            // Toggle singletons button
            bar = bar.child(
                div()
                    .id("toggle_singletons_btn")
                    .ml_auto()
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(if show_sing { c_hover } else { c_panel })
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if show_sing { c_accent } else { c_muted })
                    .hover(move |h| h.bg(c_hover))
                    .child(if show_sing {
                        t.dna_cluster_hide_singletons
                    } else {
                        t.dna_cluster_show_singletons
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::ToggleClusterSingletons, cx);
                    })),
            );
        }

        if !computed {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(bar)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(c_muted)
                                        .child(format!("{n_items} {}", t.cluster_loaded_matches)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_dis)
                                        .child(t.dna_cluster_run_hint),
                                ),
                        ),
                )
                .into_any_element();
        }

        let selected = self.dna.analysis_ui.cluster_selected;
        let left = self.render_cluster_list(cx);
        let right = if let Some(idx) = selected {
            self.render_cluster_detail(idx, cx)
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.dna_cluster_select_hint),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(bar)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .w(gpui::relative(0.40))
                            .h_full()
                            .border_r_1()
                            .border_color(c_border)
                            .child(left),
                    )
                    .child(div().flex_1().h_full().child(right)),
            )
            .into_any_element()
    }

    // ── Cluster list ──────────────────────────────────────────────────────────

    fn render_cluster_list(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_accent = theme.tokens.colors.accent.default;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_muted = theme.tokens.colors.text.muted;
        let show_sing = self.dna.analysis_ui.cluster_show_singletons;
        let selected = self.dna.analysis_ui.cluster_selected;

        let clusters: Vec<&MatchCluster> = self
            .dna
            .analysis_ui
            .clusters
            .iter()
            .filter(|c| show_sing || c.match_names.len() > 1)
            .collect();

        let mut col = div()
            .size_full()
            .id("cluster_list_scroll")
            .overflow_scroll()
            .scrollbar_width(px(8.0))
            .flex()
            .flex_col()
            .bg(bg_app);

        // Header
        col = col.child(
            div()
                .px_2()
                .py_1()
                .bg(theme.tokens.colors.bg.panel)
                .border_b_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(div().w(px(26.0)).child(t.col_number))
                .child(div().w(px(80.0)).child(t.col_cluster))
                .child(div().w(px(50.0)).child(t.col_matches))
                .child(div().w(px(60.0)).child(t.col_total_cm))
                .child(div().flex_1().child(t.col_chromosomes)),
        );

        if clusters.is_empty() {
            return col
                .child(
                    div()
                        .p_3()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.disabled)
                        .child(t.dna_cluster_no_results),
                )
                .into_any_element();
        }

        for (list_idx, cluster) in clusters.iter().enumerate() {
            let cid = cluster.cluster_id;
            let is_sel = selected == Some(cid);
            let n = cluster.match_names.len();
            let color = cluster.color_hex;
            let total_cm = cluster.total_cm;
            let is_renaming = self.dna.analysis_ui.cluster_renaming == Some(cid);

            // Display name: user label > "Cluster N"
            let display_label = cluster
                .user_label
                .clone()
                .unwrap_or_else(|| t.cluster_label.replacen("{}", &(cid + 1).to_string(), 1));

            // Chromosome badges (up to 8)
            let chr_badges: Vec<String> = cluster.chromosomes.iter().take(8).cloned().collect();
            let more_chrs = cluster.chromosomes.len().saturating_sub(8);

            let row_bg = if is_sel {
                theme.tokens.colors.bg.hover
            } else {
                bg_app
            };
            let _ = list_idx;

            // ── Inline rename row ────────────────────────────────────────────
            if is_renaming {
                let rename_input = self.dna.analysis_ui.cluster_rename_input.clone();
                col = col.child(
                    div()
                        .id(SharedString::from(format!("cluster_rename_{cid}")))
                        .px_2()
                        .py_1()
                        .bg(c_hover)
                        .border_b_1()
                        .border_color(c_border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .w(px(12.0))
                                .h(px(12.0))
                                .rounded_full()
                                .bg(gpui::Rgba::from(rgb(color))),
                        )
                        .child(div().flex_1().h(px(20.0)).child(rename_input))
                        // Confirm
                        .child(
                            div()
                                .id(SharedString::from(format!("rename_ok_{cid}")))
                                .px_1()
                                .border_1()
                                .border_color(c_border)
                                .text_xs()
                                .text_color(c_accent)
                                .cursor_pointer()
                                .hover(move |h| h.bg(c_hover))
                                .child(t.dna_cluster_rename_confirm)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(AppMessage::ConfirmRenameCluster(cid), cx);
                                })),
                        )
                        // Cancel
                        .child(
                            div()
                                .id(SharedString::from(format!("rename_x_{cid}")))
                                .px_1()
                                .border_1()
                                .border_color(c_border)
                                .text_xs()
                                .text_color(c_muted)
                                .cursor_pointer()
                                .hover(move |h| h.bg(c_hover))
                                .child(t.dna_cluster_rename_cancel)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.handle_message(AppMessage::CancelRenameCluster, cx);
                                })),
                        ),
                );
                continue;
            }

            col = col.child(
                div()
                    .id(SharedString::from(format!("cluster_{cid}")))
                    .px_2()
                    .py_1()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .hover(move |h| h.bg(c_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new = if this.dna.analysis_ui.cluster_selected == Some(cid) {
                            None
                        } else {
                            Some(cid)
                        };
                        this.handle_message(AppMessage::SelectCluster(new), cx);
                    }))
                    // Color swatch
                    .child(
                        div()
                            .w(px(12.0))
                            .h(px(12.0))
                            .rounded_full()
                            .bg(gpui::Rgba::from(rgb(color))),
                    )
                    // Cluster label + rename button
                    .child(
                        div()
                            .w(px(80.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .flex_1()
                                    .text_color(if is_sel {
                                        c_accent
                                    } else {
                                        theme.tokens.colors.text.primary
                                    })
                                    .child(display_label),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("rename_btn_{cid}")))
                                    .px_0p5()
                                    .text_xs()
                                    .text_color(c_muted)
                                    .cursor_pointer()
                                    .hover(move |h| h.text_color(c_accent))
                                    .child(t.dna_cluster_rename)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.handle_message(
                                            AppMessage::BeginRenameCluster(cid),
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    // Match count
                    .child(
                        div()
                            .w(px(50.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(n.to_string()),
                    )
                    // Total cM
                    .child(
                        div()
                            .w(px(60.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("{total_cm:.0}")),
                    )
                    // Chromosome badges
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_0p5()
                            .children(chr_badges.iter().map(|c| {
                                div()
                                    .px_1()
                                    .rounded(px(2.0))
                                    .bg(gpui::Rgba::from(rgb(color)))
                                    .text_xs()
                                    .text_color(rgb(0xFFFFFFu32))
                                    .child(c.clone())
                            }))
                            .when(more_chrs > 0, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.disabled)
                                        .child(format!("+{more_chrs}")),
                                )
                            }),
                    ),
            );
        }

        col.into_any_element()
    }

    // ── Cluster detail ────────────────────────────────────────────────────────

    fn render_cluster_detail(&self, cluster_id: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_hover = theme.tokens.colors.bg.hover;

        let Some(cluster) = self
            .dna
            .analysis_ui
            .clusters
            .iter()
            .find(|c| c.cluster_id == cluster_id)
        else {
            return div()
                .size_full()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.dna_cluster_not_found),
                )
                .into_any_element();
        };

        let color = cluster.color_hex;
        let n = cluster.match_names.len();
        let total_cm = cluster.total_cm;

        // Look up full match data for the matches in this cluster
        let members: Vec<&familybook::dna::analysis::DnaMatchItem> =
            if let Some(ref resp) = self.dna.matches {
                resp.items
                    .iter()
                    .filter(|m| cluster.match_names.contains(&m.match_name))
                    .collect()
            } else {
                Vec::new()
            };

        // Sort by total_cm descending; excluded matches go to the bottom
        let excluded = &self.dna.analysis_ui.cluster_excluded;
        let mut members = members;
        members.sort_by(|a, b| {
            let a_ex = excluded.contains(&a.match_name);
            let b_ex = excluded.contains(&b.match_name);
            match (a_ex, b_ex) {
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => b
                    .total_cm
                    .partial_cmp(&a.total_cm)
                    .unwrap_or(std::cmp::Ordering::Equal),
            }
        });

        // ── Header ────────────────────────────────────────────────────────────
        let display_name = cluster.user_label.clone().unwrap_or_else(|| {
            t.cluster_label
                .replacen("{}", &(cluster_id + 1).to_string(), 1)
        });
        let branch_now = cluster.branch.clone();

        let branch_btn = |label: &'static str, value: &'static str, active: bool, cid: usize| {
            let c_btn_bg = if active { c_accent } else { c_panel };
            let c_btn_txt = if active {
                gpui::Rgba::from(rgb(0xFFFFFFu32)).into()
            } else {
                c_muted
            };
            div()
                .id(SharedString::from(format!("branch_{cid}_{value}")))
                .px_1()
                .py_0p5()
                .border_1()
                .border_color(c_border)
                .rounded(px(2.0))
                .text_xs()
                .cursor_pointer()
                .bg(c_btn_bg)
                .text_color(c_btn_txt)
                .hover(move |h| h.bg(c_hover))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(
                        AppMessage::SetClusterBranch {
                            cluster_id: cid,
                            branch: value.to_string(),
                        },
                        cx,
                    );
                }))
        };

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
                    .w(px(14.0))
                    .h(px(14.0))
                    .rounded_full()
                    .bg(gpui::Rgba::from(rgb(color))),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child(format!(
                        "{} — {} matches · {total_cm:.0} cM",
                        display_name, n
                    )),
            )
            // Branch buttons
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_muted)
                            .child(t.dna_cluster_branch_label),
                    )
                    .child(branch_btn(
                        t.dna_cluster_branch_maternal,
                        "maternal",
                        branch_now.as_deref() == Some("maternal"),
                        cluster_id,
                    ))
                    .child(branch_btn(
                        t.dna_cluster_branch_paternal,
                        "paternal",
                        branch_now.as_deref() == Some("paternal"),
                        cluster_id,
                    ))
                    .child(branch_btn(
                        t.dna_cluster_branch_unknown,
                        "",
                        branch_now.is_none(),
                        cluster_id,
                    )),
            )
            .child(div().ml_auto().text_xs().text_color(c_muted).child(format!(
                "{} {}",
                t.cluster_chromosomes_label,
                cluster.chromosomes.join(", ")
            )));

        // ── Chromosome coverage map ───────────────────────────────────────────
        // Show all 23 chromosomes with segment coverage colored by this cluster.
        const SCALE: f32 = 0.55;
        const CHR_H: f32 = 6.0;
        const MAX_W: f32 = 137.0;

        let mut seg_map: [Vec<(i64, i64)>; 23] = std::array::from_fn(|_| Vec::new());
        for m in &members {
            for seg in &m.segments {
                if let Some(ci) = chr_idx(&seg.chromosome) {
                    seg_map[ci].push((seg.start_pos, seg.end_pos));
                }
            }
        }

        let mut cov_grid = div()
            .px_3()
            .py_2()
            .bg(bg_app)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_0p5();

        cov_grid = cov_grid.child(
            div()
                .text_xs()
                .text_color(c_muted)
                .mb_1()
                .child(t.dna_cluster_coverage),
        );

        let mut chr_row = div().flex().flex_row().flex_wrap().gap_1();
        for (ci, &chr_name) in CHROMS.iter().enumerate() {
            let (cen_start, cen_end, total_mbp) = CEN[ci];
            let segs = seg_map[ci].clone();
            let has_segs = !segs.is_empty();
            let cen_x0 = cen_start * SCALE;
            let cen_x1 = cen_end * SCALE;
            let color_c = color;

            let bar = canvas(
                move |_, _, _| {},
                move |_b, _, window: &mut gpui::Window, _| {
                    // Background
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(0.0), px(0.0)),
                            gpui::size(px(total_mbp * SCALE), px(CHR_H)),
                        ),
                        rgb(0xE5E7EB),
                    ));
                    // Centromere
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(px(cen_x0), px(0.0)),
                            gpui::size(px((cen_x1 - cen_x0).max(2.0)), px(CHR_H)),
                        ),
                        rgb(0xEF4444u32),
                    ));
                    // Cluster segments
                    for &(start_bp, end_bp) in &segs {
                        let chr_len = total_mbp;
                        let x0 = (start_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * SCALE);
                        let x1 = (end_bp as f32 / 1_000_000.0 / chr_len) * (chr_len * SCALE);
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(x0), px(0.0)),
                                gpui::size(px((x1 - x0).max(2.0)), px(CHR_H)),
                            ),
                            gpui::Rgba::from(rgb(color_c)),
                        ));
                    }
                },
            )
            .w(px(MAX_W))
            .h(px(CHR_H));

            chr_row = chr_row.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .child(bar)
                    .child(
                        div()
                            .text_xs()
                            .text_color(if has_segs { c_accent } else { c_dis })
                            .child(chr_name.to_string()),
                    ),
            );
        }
        cov_grid = cov_grid.child(chr_row);

        // ── Match list ────────────────────────────────────────────────────────
        let mut match_col = div().flex().flex_col().bg(bg_app);

        match_col = match_col.child(
            div()
                .px_2()
                .py_1()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .gap_1()
                .text_xs()
                .text_color(c_muted)
                .child(div().flex_1().child(t.col_match))
                .child(div().w(px(65.0)).child(t.col_total_cm))
                .child(div().w(px(55.0)).child(t.col_segs))
                .child(div().w(px(80.0)).child(t.col_pred_rel))
                .child(div().w(px(55.0))),
        );

        let excluded_set = self.dna.analysis_ui.cluster_excluded.clone();
        for (row_idx, m) in members.iter().enumerate() {
            let is_excluded = excluded_set.contains(&m.match_name);
            let row_bg = if is_excluded {
                c_panel
            } else if row_idx % 2 == 0 {
                bg_app
            } else {
                c_panel
            };
            let total_cm = m.total_cm.unwrap_or(0.0);
            let n_segs = m.segments.len();
            let rel = m.predicted_relationship.as_deref().unwrap_or("—");
            let name_raw = m.match_name.clone();
            let name = if m.match_name.len() > 28 {
                format!("{}…", &m.match_name[..26])
            } else {
                m.match_name.clone()
            };
            let side_color = match m.side.as_deref() {
                Some("paternal") => rgb(0x3B82F6u32),
                Some("maternal") => rgb(0xEC4899u32),
                _ => rgb(0x9CA3AFu32),
            };
            let side_label = m.side.clone().unwrap_or_else(|| "?".to_string());
            let exclude_label = if is_excluded {
                t.dna_cluster_include_match
            } else {
                t.dna_cluster_exclude_match
            };
            let c_text = if is_excluded { c_dis } else { c_primary };

            match_col = match_col.child(
                div()
                    .id(SharedString::from(format!("cm_{cluster_id}_{row_idx}")))
                    .px_2()
                    .py_1()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .px_1()
                                    .rounded(px(2.0))
                                    .bg(side_color)
                                    .text_xs()
                                    .text_color(rgb(0xFFFFFFu32))
                                    .child(side_label),
                            )
                            .child(div().text_xs().text_color(c_text).child(name))
                            .when(is_excluded, |d| {
                                d.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(gpui::Hsla::from(rgb(0xF59E0Bu32)))
                                        .text_xs()
                                        .text_color(rgb(0xFFFFFFu32))
                                        .child(t.dna_cluster_outlier_badge),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(65.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(format!("{total_cm:.1}")),
                    )
                    .child(
                        div()
                            .w(px(55.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(n_segs.to_string()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_xs()
                            .text_color(c_dis)
                            .child(rel.to_string()),
                    )
                    // Exclude/include toggle
                    .child(
                        div()
                            .id(SharedString::from(format!("excl_{cluster_id}_{row_idx}")))
                            .w(px(55.0))
                            .text_xs()
                            .cursor_pointer()
                            .text_color(if is_excluded { c_accent } else { c_muted })
                            .hover(move |h| h.text_color(c_accent))
                            .child(exclude_label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::ToggleMatchExcluded(name_raw.clone()),
                                    cx,
                                );
                            })),
                    ),
            );
        }

        // ── Assemble ─────────────────────────────────────────────────────────
        let _ = cx;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(header)
            .child(cov_grid)
            .child(
                div()
                    .flex_grow()
                    .id("cluster_detail_scroll")
                    .overflow_scroll()
                    .scrollbar_width(px(8.0))
                    .child(match_col),
            )
            .into_any_element()
    }
}

// ── Helpers ────────────────────────────────────────────────────────────────────

fn cluster_chip(
    value: &str,
    label: &str,
    label_color: gpui::Hsla,
    theme: &crate::gui::theme::AppTheme,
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
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(label_color)
                .child(label.to_string()),
        )
}
