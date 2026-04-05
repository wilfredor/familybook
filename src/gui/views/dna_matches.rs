/// DNA Matches tab (tab index 2) — full interactive table.
///
/// Layout:
///   Toolbar   — search input · filter button · stats · sort chips · pagination
///   Left 60%  — Sortable, paginated table (50 rows/page)
///   Right 40% — Match detail panel (segments list, metadata, link to Kinship)
use gpui::{Context, IntoElement, SharedString, div, prelude::*, px, rgb};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};
use familybook::dna::analysis::DnaMatchItem;
use familybook::dna::relationship_calc::calc_probabilities;

const PAGE_SIZE: usize = 50;

// ── helpers ───────────────────────────────────────────────────────────────────

/// Returns a background color for the score badge based on the priority score.
fn score_badge_bg(
    score: f32,
    c_accent: gpui::Hsla,
    c_muted: gpui::Hsla,
    c_subtle: gpui::Hsla,
) -> gpui::Hsla {
    if score >= 60.0 {
        c_accent
    } else if score >= 30.0 {
        gpui::Hsla {
            h: 0.11, // amber-ish
            s: 0.7,
            l: 0.45,
            a: 1.0,
        }
    } else if score >= 10.0 {
        c_muted
    } else {
        c_subtle
    }
}

/// Compute the largest segment cM for a match (max of centimorgans across all segments).
fn largest_segment_cm(m: &DnaMatchItem) -> f64 {
    m.segments
        .iter()
        .filter_map(|s| s.centimorgans)
        .fold(0.0_f64, f64::max)
}

/// Infer the most probable relationship from total shared cM.
/// Returns the top relationship name, or "—" if not determinable.
fn infer_relationship(total_cm: f64) -> &'static str {
    if total_cm <= 0.0 {
        return "—";
    }
    let candidates = calc_probabilities(total_cm, 0.0);
    candidates.first().map(|c| c.name).unwrap_or("—")
}

// ── colour helpers ────────────────────────────────────────────────────────────

fn side_color(side: Option<&str>) -> u32 {
    match side {
        Some("paternal") => 0x3B82F6,
        Some("maternal") => 0xEC4899,
        _ => 0x9CA3AF,
    }
}

fn side_label(side: Option<&str>) -> &'static str {
    match side {
        Some("paternal") => "Pat",
        Some("maternal") => "Mat",
        _ => "?",
    }
}

fn cm_tier_color(cm: f64) -> u32 {
    if cm >= 1800.0 {
        0xEF4444
    }
    // parent/child
    else if cm >= 850.0 {
        0xF97316
    }
    // sibling / grandparent
    else if cm >= 450.0 {
        0xF59E0B
    }
    // 1st cousin range
    else if cm >= 200.0 {
        0x22C55E
    }
    // 2nd cousin
    else if cm >= 90.0 {
        0x3B82F6
    }
    // 2nd-3rd cousin
    else if cm >= 35.0 {
        0x6366F1
    }
    // 3rd-4th cousin
    else {
        0x9CA3AF
    } // distant
}

// ── Sorting ───────────────────────────────────────────────────────────────────

fn has_x_segment(m: &DnaMatchItem) -> bool {
    m.segments.iter().any(|s| {
        let c = s.chromosome.trim().to_ascii_uppercase();
        c == "X" || c == "23" || c == "CHR X" || c == "CHRX"
    })
}

fn sort_matches<'a>(
    items: &'a [DnaMatchItem],
    col: u8,
    asc: bool,
    filter: &str,
    x_only: bool,
) -> Vec<&'a DnaMatchItem> {
    let f = filter.to_lowercase();
    let mut out: Vec<&DnaMatchItem> = items
        .iter()
        .filter(|m| f.is_empty() || m.match_name.to_lowercase().contains(&f))
        .filter(|m| !x_only || has_x_segment(m))
        .collect();

    out.sort_by(|a, b| {
        let ord = match col {
            1 => a.match_name.cmp(&b.match_name),
            2 => a
                .segments_count
                .unwrap_or(0)
                .cmp(&b.segments_count.unwrap_or(0)),
            3 => a
                .predicted_relationship
                .as_deref()
                .unwrap_or("")
                .cmp(b.predicted_relationship.as_deref().unwrap_or("")),
            4 => a
                .side
                .as_deref()
                .unwrap_or("")
                .cmp(b.side.as_deref().unwrap_or("")),
            5 => {
                // sort by largest segment cM desc
                let la = largest_segment_cm(a);
                let lb = largest_segment_cm(b);
                lb.partial_cmp(&la).unwrap_or(std::cmp::Ordering::Equal)
            }
            _ => {
                // col 0: cM
                let ca = a.total_cm.unwrap_or(0.0);
                let cb = b.total_cm.unwrap_or(0.0);
                cb.partial_cmp(&ca).unwrap_or(std::cmp::Ordering::Equal)
            }
        };
        if asc { ord } else { ord.reverse() }
    });

    // For col 0 (cM) the closure already handles direction; for others apply flip
    out
}

// ── Sort header chip ──────────────────────────────────────────────────────────

fn sort_chip(
    label: &'static str,
    col: u8,
    active_col: u8,
    asc: bool,
    theme: &crate::gui::theme::AppTheme,
    cx: &mut Context<GpuiRoot>,
) -> impl IntoElement {
    let is_active = col == active_col;
    let icon = if is_active {
        if asc { " ▲" } else { " ▼" }
    } else {
        ""
    };
    let c_accent = theme.tokens.colors.accent.default;
    let c_border = theme.tokens.colors.border.default;
    let c_panel = theme.tokens.colors.bg.panel;
    let c_muted = theme.tokens.colors.text.muted;
    let c_inv = theme.tokens.colors.text.inverse;
    div()
        .id(("sort_chip", col as usize))
        .px_2()
        .py_0p5()
        .border_1()
        .border_color(c_border)
        .text_xs()
        .cursor_pointer()
        .when(is_active, |d| d.bg(c_accent).text_color(c_inv))
        .when(!is_active, |d| {
            d.bg(c_panel)
                .text_color(c_muted)
                .hover(move |h| h.bg(c_panel).text_color(c_accent))
        })
        .child(format!("{label}{icon}"))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.handle_message(AppMessage::SetMatchesSort(col), cx);
        }))
}

// ── Main render ───────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_matches_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_hover = theme.tokens.colors.bg.hover;
        let bg_app = theme.tokens.colors.bg.app;

        let t = i18n::t(self.lang);
        let view_mode = self.dna.matches_ui.view_mode;
        let work_queue_mode = self.dna.matches_ui.work_queue_mode;
        let search_input = self.dna.matches_ui.search.clone();
        let filter = self.dna.matches_ui.filter.clone();
        let sort_col = self.dna.matches_ui.sort_col;
        let sort_asc = self.dna.matches_ui.sort_asc;
        let page = self.dna.matches_ui.page;
        let selected_name = self.dna.matches_ui.selected.clone();
        let x_dna_filter = self.dna.matches_ui.x_dna_filter;

        // ── View-mode toggle strip ────────────────────────────────────────────
        let mode_strip = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_1()
            .child(
                div()
                    .id("matches_mode_table")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(view_mode == 0, |d| d.bg(c_accent).text_color(c_inv))
                    .when(view_mode != 0, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_table)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::SetMatchesViewMode(0), cx);
                    })),
            )
            .child(
                div()
                    .id("matches_mode_painter")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(view_mode == 1, |d| d.bg(c_accent).text_color(c_inv))
                    .when(view_mode != 1, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_painter)
                    .on_click(cx.listener(|this, _, _, cx| {
                        // Exit work-queue mode when switching to painter.
                        this.dna.matches_ui.work_queue_mode = false;
                        this.handle_message(AppMessage::SetMatchesViewMode(1), cx);
                    })),
            )
            .child(
                div()
                    .id("matches_mode_queue")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(work_queue_mode, |d| d.bg(c_accent).text_color(c_inv))
                    .when(!work_queue_mode, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_work_queue)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::ToggleMatchWorkQueue, cx);
                    })),
            )
            .child(
                // ── X-DNA filter toggle ───────────────────────────────────────
                div()
                    .id("matches_mode_x_dna")
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .when(x_dna_filter, |d| {
                        d.bg(gpui::Hsla::from(gpui::rgb(0x14B8A6u32)))
                            .text_color(c_inv)
                    })
                    .when(!x_dna_filter, |d| {
                        d.border_1()
                            .border_color(c_border)
                            .text_color(c_muted)
                            .hover(move |h| h.bg(c_hover))
                    })
                    .child(t.dna_view_x_dna_filter)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::ToggleXDnaFilter, cx);
                    })),
            );

        // ── Work-queue mode ───────────────────────────────────────────────────
        if work_queue_mode {
            let queue_content = self.render_work_queue(cx).into_any_element();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(mode_strip)
                .child(div().flex_grow().overflow_hidden().child(queue_content))
                .into_any_element();
        }

        // ── Painter mode: render chromosome painter below the toggle ──────────
        if view_mode == 1 {
            let painter_content = self.render_dna_painter().into_any_element();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(mode_strip)
                .child(div().flex_grow().overflow_hidden().child(painter_content))
                .into_any_element();
        }

        let Some(resp) = self.dna.matches.as_ref() else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(mode_strip)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_dis)
                                .child(t.dna_no_matches_data),
                        ),
                )
                .into_any_element();
        };

        // ── Filter + sort ─────────────────────────────────────────────────────
        let sorted = sort_matches(&resp.items, sort_col, sort_asc, &filter, x_dna_filter);
        let total_filtered = sorted.len();
        let total_pages = (total_filtered + PAGE_SIZE - 1).max(1) / PAGE_SIZE;
        let page = page.min(total_pages.saturating_sub(1));
        let page_items: Vec<&DnaMatchItem> = sorted
            .into_iter()
            .skip(page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .collect();

        // ── Toolbar ───────────────────────────────────────────────────────────
        let stats_label = if filter.is_empty() {
            format!("{} matches", resp.items.len())
        } else {
            format!("{} / {} matches", total_filtered, resp.items.len())
        };

        let toolbar = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            // Row 1: search + stats
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().max_w(px(220.0)).child(search_input))
                    .child(
                        div()
                            .id("matches_filter_btn")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(c_border)
                            .bg(c_panel)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_accent)
                            .hover(move |h| h.bg(c_panel))
                            .child(t.dna_filter_label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let q = this
                                    .dna
                                    .matches_ui
                                    .search
                                    .read(cx)
                                    .content()
                                    .trim()
                                    .to_string();
                                this.handle_message(AppMessage::SetMatchesFilter(q), cx);
                            })),
                    )
                    .child(div().text_xs().text_color(c_muted).child(stats_label))
                    .child(div().ml_auto().text_xs().text_color(c_dis).child(format!(
                        "pág {} / {}",
                        page + 1,
                        total_pages.max(1)
                    ))),
            )
            // Row 2: sort chips
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .child(div().text_xs().text_color(c_dis).child(t.dna_sort_label))
                    .child(sort_chip(t.dna_sort_cm, 0, sort_col, sort_asc, theme, cx))
                    .child(sort_chip(t.dna_sort_name, 1, sort_col, sort_asc, theme, cx))
                    .child(sort_chip(t.dna_sort_segs, 2, sort_col, sort_asc, theme, cx))
                    .child(sort_chip(
                        t.dna_sort_relation,
                        3,
                        sort_col,
                        sort_asc,
                        theme,
                        cx,
                    ))
                    .child(sort_chip(t.dna_sort_side, 4, sort_col, sort_asc, theme, cx))
                    .child(sort_chip(
                        t.dna_sort_largest_seg,
                        5,
                        sort_col,
                        sort_asc,
                        theme,
                        cx,
                    )),
            );

        // ── Table ─────────────────────────────────────────────────────────────
        let tbl_header = div()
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
            .child(div().w(px(28.0)).child(t.col_number))
            .child(div().flex_1().child(t.col_name))
            .child(div().w(px(56.0)).child(t.col_cm))
            .child(div().w(px(38.0)).child(t.col_segs))
            .child(div().w(px(80.0)).child(t.col_relation))
            .child(div().w(px(80.0)).child(t.col_inferred_rel))
            .child(div().w(px(32.0)).child(t.col_side))
            // Link-status dot column (blank header)
            .child(div().w(px(14.0)));

        let mut tbl_body = div()
            .id("matches_tbl_scroll")
            .overflow_scroll()
            .scrollbar_width(px(6.0))
            .flex()
            .flex_col();

        if page_items.is_empty() {
            tbl_body = tbl_body.child(
                div().p_4().flex().items_center().justify_center().child(
                    div()
                        .text_xs()
                        .text_color(c_dis)
                        .child(t.dna_no_filter_results),
                ),
            );
        }

        for (i, m) in page_items.iter().enumerate() {
            let global_rank = page * PAGE_SIZE + i + 1;
            let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
            let is_selected = selected_name.as_deref() == Some(m.match_name.as_str());
            let cm_val = m.total_cm.unwrap_or(0.0);
            let cm_str = if cm_val > 0.0 {
                format!("{cm_val:.0}")
            } else {
                "—".to_string()
            };
            let segs_str = m
                .segments_count
                .map(|s| s.to_string())
                .unwrap_or_else(|| "—".to_string());
            let rel_str = m.predicted_relationship.as_deref().unwrap_or("—");
            let rel_display = if rel_str.len() > 12 {
                format!("{}…", &rel_str[..11])
            } else {
                rel_str.to_string()
            };
            let inferred_str = infer_relationship(cm_val);
            let inferred_display = if inferred_str.len() > 12 {
                format!("{}…", &inferred_str[..11])
            } else {
                inferred_str.to_string()
            };
            let s_color = side_color(m.side.as_deref());
            let s_label = side_label(m.side.as_deref());
            let cm_color = cm_tier_color(cm_val);
            let name_str = m.match_name.clone();
            let name_display = if name_str.len() > 24 {
                format!("{}…", &name_str[..23])
            } else {
                name_str.clone()
            };

            let row = div()
                .id(SharedString::from(format!("match_row_{i}")))
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(c_border)
                .cursor_pointer()
                .when(is_selected, |d| d.bg(c_accent))
                .when(!is_selected, |d| d.bg(row_bg).hover(move |h| h.bg(c_panel)))
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                // Rank
                .child(
                    div()
                        .w(px(28.0))
                        .text_xs()
                        .text_color(if is_selected { c_inv } else { c_dis })
                        .child(format!("{global_rank}")),
                )
                // Name
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(if is_selected { c_inv } else { c_primary })
                        .child(name_display),
                )
                // cM with tier dot
                .child(
                    div()
                        .w(px(56.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(gpui::Rgba::from(rgb(cm_color))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if is_selected { c_inv } else { c_primary })
                                .child(cm_str),
                        ),
                )
                // Segments
                .child(
                    div()
                        .w(px(38.0))
                        .text_xs()
                        .text_color(if is_selected { c_inv } else { c_muted })
                        .child(segs_str),
                )
                // Relationship (predicted/imported)
                .child(
                    div()
                        .w(px(80.0))
                        .text_xs()
                        .text_color(if is_selected { c_inv } else { c_muted })
                        .child(rel_display),
                )
                // Inferred relation (calculated from cM)
                .child(
                    div()
                        .w(px(80.0))
                        .text_xs()
                        .text_color(if is_selected { c_inv } else { c_accent })
                        .child(inferred_display),
                )
                // Side badge
                .child(
                    div().w(px(32.0)).child(
                        div()
                            .px_1()
                            .rounded(px(2.0))
                            .bg(gpui::Rgba::from(rgb(s_color)))
                            .text_xs()
                            .text_color(gpui::Hsla::from(rgb(0xFFFFFFu32)))
                            .child(s_label),
                    ),
                )
                // Link-status dot: green=accepted, amber=suggestion, dark=none
                .child({
                    let link_color: u32 = match self
                        .dna
                        .matches_ui
                        .link_status_map
                        .get(m.match_name.as_str())
                        .map(|s| s.as_str())
                    {
                        Some("accepted") => 0x22C55Eu32,
                        Some("pending") | Some("deferred") => 0xF59E0Bu32,
                        _ => 0u32,
                    };
                    let show_link_dot = link_color != 0;
                    div()
                        .w(px(14.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(show_link_dot, move |d| {
                            d.child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(gpui::Rgba::from(rgb(link_color))),
                            )
                        })
                })
                .on_click({
                    let name_key = name_str.clone();
                    cx.listener(move |this, _, _, cx| {
                        let new_sel = if this.dna.matches_ui.selected.as_deref() == Some(&name_key)
                        {
                            None
                        } else {
                            Some(name_key.clone())
                        };
                        this.handle_message(AppMessage::SelectMatch(new_sel), cx);
                    })
                });

            tbl_body = tbl_body.child(row);
        }

        // ── Pagination bar ────────────────────────────────────────────────────
        let pagination = div()
            .px_2()
            .py_1()
            .bg(c_panel)
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id("matches_prev_btn")
                    .px_2()
                    .py_0p5()
                    .border_1()
                    .border_color(c_border)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if page == 0 { c_dis } else { c_accent })
                    .child("←")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.dna.matches_ui.page > 0 {
                            this.handle_message(
                                AppMessage::SetMatchesPage(this.dna.matches_ui.page - 1),
                                cx,
                            );
                        }
                    })),
            )
            .child(div().text_xs().text_color(c_muted).child(format!(
                "{} – {} de {}",
                page * PAGE_SIZE + 1,
                (page * PAGE_SIZE + PAGE_SIZE).min(total_filtered),
                total_filtered,
            )))
            .child(
                div()
                    .id("matches_next_btn")
                    .px_2()
                    .py_0p5()
                    .border_1()
                    .border_color(c_border)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if page + 1 >= total_pages {
                        c_dis
                    } else {
                        c_accent
                    })
                    .child("→")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let cur = this.dna.matches_ui.page;
                        if cur + 1 < total_pages {
                            this.handle_message(AppMessage::SetMatchesPage(cur + 1), cx);
                        }
                    })),
            );

        // ── Left panel ────────────────────────────────────────────────────────
        let left = div()
            .flex()
            .flex_col()
            .w(gpui::relative(0.6))
            .border_r_1()
            .border_color(c_border)
            .child(tbl_header)
            .child(tbl_body)
            .child(pagination);

        // ── Right panel: detail ───────────────────────────────────────────────
        let right: gpui::AnyElement = if let Some(ref name) = selected_name {
            if let Some(m) = resp.items.iter().find(|x| &x.match_name == name) {
                self.render_match_detail_panel(m, cx)
            } else {
                div()
                    .flex_grow()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_dis)
                            .child(t.dna_match_not_found),
                    )
                    .into_any_element()
            }
        } else {
            div()
                .flex_grow()
                .flex()
                .items_center()
                .justify_center()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(c_muted)
                        .child(t.dna_select_match),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_dis)
                        .child(t.dna_select_match_hint),
                )
                .into_any_element()
        };

        let right_panel = div().flex().flex_col().w(gpui::relative(0.4)).child(right);

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(mode_strip)
            .child(toolbar)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(left)
                    .child(right_panel),
            )
            .into_any_element()
    }

    // ── Match detail panel ────────────────────────────────────────────────────

    fn render_match_detail_panel(
        &self,
        m: &DnaMatchItem,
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
        let c_success = theme.tokens.colors.status.success;

        let cm_val = m.total_cm.unwrap_or(0.0);
        let cm_color = cm_tier_color(cm_val);
        let s_color = side_color(m.side.as_deref());

        // ── Inferred relationship ─────────────────────────────────────────────
        let inferred_rel = infer_relationship(cm_val);

        // ── Header ────────────────────────────────────────────────────────────
        let header = div()
            .px_3()
            .py_2()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .text_color(c_primary)
                    .child(m.match_name.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .when(cm_val > 0.0, |d| {
                        d.child(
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
                                        .bg(gpui::Rgba::from(rgb(cm_color))),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_primary)
                                        .child(format!("{cm_val:.1} cM")),
                                ),
                        )
                    })
                    .when(m.segments_count.is_some(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(c_muted)
                                .child(format!("· {} segs.", m.segments_count.unwrap())),
                        )
                    })
                    .when(m.predicted_relationship.is_some(), |d| {
                        d.child(div().text_xs().text_color(c_muted).child(format!(
                            "· {}",
                            m.predicted_relationship.as_deref().unwrap()
                        )))
                    })
                    .when(m.side.is_some(), |d| {
                        d.child(
                            div()
                                .px_1()
                                .rounded(px(2.0))
                                .bg(gpui::Rgba::from(rgb(s_color)))
                                .text_xs()
                                .text_color(gpui::Hsla::from(rgb(0xFFFFFFu32)))
                                .child(m.side.as_deref().unwrap().to_string()),
                        )
                    }),
            )
            .when(cm_val > 0.0, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(div().text_xs().text_color(c_dis).child("→"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_accent)
                                .child(inferred_rel.to_string()),
                        ),
                )
            });

        // ── Segments table ────────────────────────────────────────────────────
        let seg_header = div()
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
            .child(div().w(px(28.0)).child(t.col_chr))
            .child(div().w(px(72.0)).child(t.col_start))
            .child(div().w(px(72.0)).child(t.col_end))
            .child(div().w(px(52.0)).child(t.col_cm))
            .child(div().flex_1().child(t.col_ancestry));

        let mut seg_body = div()
            .id("match_detail_segs_scroll")
            .overflow_scroll()
            .scrollbar_width(px(6.0))
            .flex()
            .flex_col();

        if m.segments.is_empty() {
            seg_body = seg_body.child(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(c_dis)
                    .child(t.dna_no_segments),
            );
        }

        for (i, seg) in m.segments.iter().enumerate() {
            let row_bg = if i % 2 == 0 { bg_app } else { c_panel };
            let seg_cm = seg
                .centimorgans
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| "—".to_string());
            let ancestry = seg.ancestry.as_deref().unwrap_or("—");
            let anc_display = if ancestry.len() > 14 {
                format!("{}…", &ancestry[..13])
            } else {
                ancestry.to_string()
            };
            let start_mbp = format!("{:.1}M", seg.start_pos as f64 / 1_000_000.0);
            let end_mbp = format!("{:.1}M", seg.end_pos as f64 / 1_000_000.0);

            seg_body = seg_body.child(
                div()
                    .px_2()
                    .py_0p5()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(28.0))
                            .text_xs()
                            .text_color(c_accent)
                            .child(seg.chromosome.clone()),
                    )
                    .child(
                        div()
                            .w(px(72.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(start_mbp),
                    )
                    .child(
                        div()
                            .w(px(72.0))
                            .text_xs()
                            .text_color(c_muted)
                            .child(end_mbp),
                    )
                    .child(
                        div()
                            .w(px(52.0))
                            .text_xs()
                            .text_color(c_primary)
                            .child(seg_cm),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(c_dis)
                            .child(anc_display),
                    ),
            );
        }

        // ── Ethnicity section ─────────────────────────────────────────────────
        // Check if the current person has ethnicity data that might relate to this match.
        // Match ethnicity would require the match to also be a person in our tree with
        // dna_ethnicity data imported. If not available, show a "no data" placeholder.
        let match_ethnicity_section = {
            // Try to find ethnicity data for the match by checking if person has data
            // and the match name could correspond to a known person. Currently we show
            // the placeholder since match-specific ethnicity lookup requires a DB query.
            let eth_title = div()
                .px_3()
                .pt_2()
                .pb_1()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .text_xs()
                .text_color(c_muted)
                .child(t.dna_match_ethnicity_title);

            let eth_body = div().px_3().py_1().flex().flex_col().gap_1();

            let eth_body = if let Some(eth) = self.dna.ethnicity.as_ref() {
                // Show person's own ethnicity as reference context
                let top_items: Vec<_> = eth.items.iter().take(5).collect();
                if top_items.is_empty() {
                    eth_body.child(
                        div()
                            .text_xs()
                            .text_color(c_dis)
                            .child(t.dna_match_no_ethnicity),
                    )
                } else {
                    let mut body = eth_body.child(
                        div()
                            .text_xs()
                            .text_color(c_dis)
                            .child(t.dna_match_no_ethnicity),
                    );
                    // Show reference person's ethnicity breakdown as context
                    for item in top_items {
                        let bar_pct = (item.percentage.clamp(0.0, 100.0) as f32) / 100.0;
                        let region_short = if item.region.len() > 20 {
                            format!("{}…", &item.region[..19])
                        } else {
                            item.region.clone()
                        };
                        body = body.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .text_xs()
                                        .text_color(c_muted)
                                        .child(region_short),
                                )
                                .child(
                                    div()
                                        .w(px(60.0))
                                        .h(px(6.0))
                                        .rounded(px(3.0))
                                        .bg(c_border)
                                        .child(
                                            div()
                                                .h_full()
                                                .rounded(px(3.0))
                                                .bg(c_success)
                                                .w(gpui::relative(bar_pct)),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(36.0))
                                        .text_xs()
                                        .text_color(c_dis)
                                        .child(format!("{:.1}%", item.percentage)),
                                ),
                        );
                    }
                    body
                }
            } else {
                eth_body.child(
                    div()
                        .text_xs()
                        .text_color(c_dis)
                        .child(t.dna_match_no_ethnicity),
                )
            };

            div().flex().flex_col().child(eth_title).child(eth_body)
        };

        // ── Footer buttons ────────────────────────────────────────────────────
        let footer = div()
            .px_2()
            .py_2()
            .bg(c_panel)
            .border_t_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .gap_2()
            .child(
                div()
                    .id("match_detail_kinship_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_accent)
                    .hover(move |h| h.bg(c_panel))
                    .child(t.dna_view_kinship)
                    .on_click(cx.listener(|this, _, _, cx| {
                        // Tab 6 = Análisis, sub_tab 0 = Parentesco / Kinship
                        this.handle_message(AppMessage::SetDnaTab(6), cx);
                        this.handle_message(AppMessage::SetAnalysisSubTab(0), cx);
                    })),
            )
            .child(
                div()
                    .id("match_detail_cluster_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(c_panel)
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c_muted)
                    .hover(move |h| h.bg(c_panel))
                    .child(t.dna_view_clusters)
                    .on_click(cx.listener(|this, _, _, cx| {
                        // Tab 6 = Análisis, sub_tab 1 = Clusters
                        this.handle_message(AppMessage::SetDnaTab(6), cx);
                        this.handle_message(AppMessage::SetAnalysisSubTab(1), cx);
                    })),
            );

        // ── Tree-link section ─────────────────────────────────────────────────
        let link_match_name = m.match_name.clone();
        let link_loading = self.dna.matches_ui.link_loading;
        let link_cands = &self.dna.matches_ui.link_candidates;

        let link_title_row = {
            let mn = link_match_name.clone();
            div()
                .px_3()
                .pt_2()
                .pb_1()
                .bg(c_panel)
                .border_b_1()
                .border_color(c_border)
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(c_muted)
                        .child(t.link_section_title),
                )
                .child(
                    div()
                        .id("link_suggest_btn")
                        .px_2()
                        .py_0p5()
                        .border_1()
                        .border_color(c_border)
                        .text_xs()
                        .cursor_pointer()
                        .text_color(c_accent)
                        .hover(move |h| h.bg(c_panel))
                        .child(t.link_suggest_btn)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_message(
                                AppMessage::SuggestMatchLinks {
                                    match_name: mn.clone(),
                                },
                                cx,
                            );
                        })),
                )
        };

        let mut link_body = div().flex().flex_col().px_3().py_1();

        if link_loading {
            link_body = link_body.child(div().text_xs().text_color(c_dis).child(t.link_loading));
        } else {
            for (i, (cand, status)) in link_cands.iter().enumerate() {
                let pid = cand.person_id.clone();
                let cname = cand.name.clone();
                let by = cand.birth_year;
                let score = cand.score;
                let reason = cand.reason.clone();
                let status_s = status.clone();
                let mn = link_match_name.clone();

                let name_label = if let Some(y) = by {
                    format!("{cname} ({} {y})", t.link_birth_label)
                } else {
                    cname.clone()
                };

                let dot_color: u32 = match status_s.as_str() {
                    "accepted" => 0x22C55Eu32,
                    "deferred" => 0x6B7280u32,
                    _ => 0xF59E0Bu32,
                };

                let accept_mn = mn.clone();
                let accept_pid = pid.clone();
                let reject_mn = mn.clone();
                let reject_pid = pid.clone();

                let cand_row = div()
                    .id(SharedString::from(format!("link_cand_{i}")))
                    .px_2()
                    .py_1()
                    .bg(if i % 2 == 0 { bg_app } else { c_panel })
                    .border_b_1()
                    .border_color(c_border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(gpui::Rgba::from(rgb(dot_color))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(c_primary)
                                    .child(name_label),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_dis)
                                    .child(format!("{score:.0}")),
                            ),
                    )
                    .when(!reason.is_empty(), |d| {
                        d.child(div().text_xs().text_color(c_dis).child(reason))
                    })
                    .when(status_s != "accepted", |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("link_accept_{i}")))
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .border_color(c_border)
                                        .text_xs()
                                        .cursor_pointer()
                                        .text_color(c_accent)
                                        .hover(move |h| h.bg(c_panel))
                                        .child(t.link_accept_btn)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                AppMessage::AcceptMatchLink {
                                                    match_name: accept_mn.clone(),
                                                    candidate_person_id: accept_pid.clone(),
                                                },
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("link_reject_{i}")))
                                        .px_2()
                                        .py_0p5()
                                        .border_1()
                                        .border_color(c_border)
                                        .text_xs()
                                        .cursor_pointer()
                                        .text_color(c_muted)
                                        .hover(move |h| h.bg(c_panel))
                                        .child(t.link_reject_btn)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_message(
                                                AppMessage::RejectMatchLink {
                                                    match_name: reject_mn.clone(),
                                                    candidate_person_id: reject_pid.clone(),
                                                },
                                                cx,
                                            );
                                        })),
                                ),
                        )
                    });

                link_body = link_body.child(cand_row);
            }

            // Defer button when there are pending suggestions
            let has_pending = link_cands.iter().any(|(_, s)| s == "pending");
            if has_pending {
                let mn_defer = link_match_name.clone();
                link_body = link_body.child(
                    div().flex().flex_row().justify_end().pt_1().child(
                        div()
                            .id("link_defer_btn")
                            .px_2()
                            .py_0p5()
                            .border_1()
                            .border_color(c_border)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c_dis)
                            .hover(move |h| h.bg(c_panel))
                            .child(t.link_defer_btn)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::DeferMatchLink {
                                        match_name: mn_defer.clone(),
                                    },
                                    cx,
                                );
                            })),
                    ),
                );
            }
        }

        let tree_link_section = div()
            .flex()
            .flex_col()
            .child(link_title_row)
            .child(link_body);

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .text_xs()
                    .text_color(c_muted)
                    .px_3()
                    .pt_1()
                    .child(format!("{} segmentos", m.segments.len())),
            )
            .child(seg_header)
            .child(seg_body)
            .child(match_ethnicity_section)
            .child(tree_link_section)
            .child(footer)
            .into_any_element()
    }

    // ── Work Queue (Cola de trabajo — Fase 3) ─────────────────────────────────

    pub(crate) fn render_work_queue(&mut self, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let theme = &self.theme;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_primary = theme.tokens.colors.text.primary;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inv = theme.tokens.colors.text.inverse;
        let c_hover = theme.tokens.colors.bg.hover;
        let c_subtle = theme.tokens.colors.bg.panel_muted;
        let bg_app = theme.tokens.colors.bg.app;

        let t = i18n::t(self.lang);
        let loading = self.dna.matches_ui.priorities_loading;
        let scores = self.dna.matches_ui.priority_scores.clone();
        let reasons = self.dna.matches_ui.priority_reasons.clone();
        let analyzed = self.dna.matches_ui.analyzed_set.clone();
        let person_id = self.dna.person_id.clone();

        // ── Header bar with Recalculate button ───────────────────────────────
        let recalc_btn = {
            let pid = person_id.clone();
            div()
                .id("queue_recalc")
                .px_2()
                .py_1()
                .rounded(px(3.0))
                .text_xs()
                .cursor_pointer()
                .border_1()
                .border_color(c_border)
                .text_color(c_muted)
                .hover(move |h| h.bg(c_hover))
                .child(if loading {
                    t.dna_queue_calculating
                } else {
                    t.dna_queue_recalculate
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(ref p) = pid {
                        this.handle_message(
                            AppMessage::RecalculateMatchPriorities {
                                person_id: p.clone(),
                            },
                            cx,
                        );
                    }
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
            .justify_between()
            .child(div().text_xs().text_color(c_muted).child(t.dna_queue_hint))
            .child(recalc_btn);

        if loading {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(header)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_sm()
                                .text_color(c_muted)
                                .child(t.dna_queue_calculating),
                        ),
                );
        }

        // ── Build sorted queue (top 20) ───────────────────────────────────────
        let Some(resp) = self.dna.matches.as_ref() else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(header)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_queue_empty)),
                );
        };

        // Sort all matches by priority score (desc), take top 20.
        let mut queue: Vec<&DnaMatchItem> = resp.items.iter().collect();
        queue.sort_by(|a, b| {
            let sa = scores.get(&a.match_name).copied().unwrap_or(0.0);
            let sb = scores.get(&b.match_name).copied().unwrap_or(0.0);
            sb.total_cmp(&sa)
        });
        queue.truncate(20);

        if queue.is_empty() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg_app)
                .child(header)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_muted).child(t.dna_queue_empty)),
                );
        }

        // ── Column header row ─────────────────────────────────────────────────
        let col_header = div()
            .flex()
            .flex_row()
            .px_3()
            .py_1()
            .bg(c_subtle)
            .border_b_1()
            .border_color(c_border)
            .child(div().w(px(30.0)).text_xs().text_color(c_muted).child("#"))
            .child(
                div()
                    .flex_grow()
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_name),
            )
            .child(
                div()
                    .w(px(60.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.col_cm),
            )
            .child(
                div()
                    .w(px(55.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_queue_score),
            )
            .child(
                div()
                    .w(px(180.0))
                    .text_xs()
                    .text_color(c_muted)
                    .child(t.dna_queue_reasons),
            )
            .child(div().w(px(110.0)));

        // ── Rows ──────────────────────────────────────────────────────────────
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for (rank, m) in queue.iter().enumerate() {
            let mn = m.match_name.clone();
            let score = scores.get(&m.match_name).copied().unwrap_or(0.0);
            let reason_list = reasons.get(&m.match_name).cloned().unwrap_or_default();
            let reason_str = reason_list.join(" · ");
            let is_analyzed = analyzed.contains(&m.match_name);
            let cm_label = m
                .total_cm
                .map(|c| format!("{:.0}", c))
                .unwrap_or_else(|| "—".to_string());

            let mark_label = if is_analyzed {
                t.dna_queue_unmark_analyzed
            } else {
                t.dna_queue_mark_analyzed
            };

            let pid_for_btn = person_id.clone();
            let mn_for_btn = mn.clone();
            let row_bg = if is_analyzed { c_subtle } else { c_panel };

            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(c_border)
                .bg(row_bg)
                .hover(move |h| h.bg(c_hover))
                // rank
                .child(
                    div()
                        .w(px(30.0))
                        .text_xs()
                        .text_color(c_muted)
                        .child(format!("{}", rank + 1)),
                )
                // name
                .child(
                    div()
                        .flex_grow()
                        .text_sm()
                        .text_color(if is_analyzed { c_muted } else { c_primary })
                        .child(SharedString::from(mn.clone())),
                )
                // cM
                .child(
                    div()
                        .w(px(60.0))
                        .text_xs()
                        .text_color(c_muted)
                        .child(SharedString::from(cm_label)),
                )
                // score badge
                .child(
                    div().w(px(55.0)).flex().items_center().child(
                        div()
                            .px_1()
                            .rounded(px(3.0))
                            .text_xs()
                            .bg(score_badge_bg(score, c_accent, c_muted, c_subtle))
                            .text_color(if score >= 30.0 { c_inv } else { c_muted })
                            .child(format!("{:.0}", score)),
                    ),
                )
                // reasons
                .child(
                    div()
                        .w(px(180.0))
                        .text_xs()
                        .text_color(c_muted)
                        .overflow_hidden()
                        .child(SharedString::from(reason_str)),
                )
                // mark analyzed button
                .child(
                    div()
                        .id(SharedString::from(format!("queue_mark_{}", rank)))
                        .w(px(110.0))
                        .px_2()
                        .py_1()
                        .rounded(px(3.0))
                        .text_xs()
                        .cursor_pointer()
                        .border_1()
                        .border_color(c_border)
                        .text_color(c_muted)
                        .hover(move |h| h.bg(c_hover))
                        .child(mark_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(ref p) = pid_for_btn {
                                this.handle_message(
                                    AppMessage::ToggleMatchAnalyzed {
                                        person_id: p.clone(),
                                        match_name: mn_for_btn.clone(),
                                    },
                                    cx,
                                );
                            }
                        })),
                )
                .into_any_element();

            rows.push(row);
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(header)
            .child(col_header)
            .child(
                div()
                    .flex_grow()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .children(rows),
            )
    }
}
