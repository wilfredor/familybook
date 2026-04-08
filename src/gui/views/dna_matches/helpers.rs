use gpui::{Context, IntoElement, div, prelude::*};

use crate::gui::messages::DnaMsg;
use crate::gui::GpuiRoot;
use familybook::dna::analysis::DnaMatchItem;
use familybook::dna::relationship_calc::calc_probabilities;

pub(super) const PAGE_SIZE: usize = 50;

// ── helpers ───────────────────────────────────────────────────────────────────

/// Returns a background color for the score badge based on the priority score.
pub(super) fn score_badge_bg(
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
pub(super) fn largest_segment_cm(m: &DnaMatchItem) -> f64 {
    m.segments
        .iter()
        .filter_map(|s| s.centimorgans)
        .fold(0.0_f64, f64::max)
}

/// Infer the most probable relationship from total shared cM.
/// Returns the top relationship name, or "—" if not determinable.
pub(super) fn infer_relationship(total_cm: f64) -> &'static str {
    if total_cm <= 0.0 {
        return "—";
    }
    let candidates = calc_probabilities(total_cm, 0.0);
    candidates.first().map(|c| c.name).unwrap_or("—")
}

// ── colour helpers ────────────────────────────────────────────────────────────

pub(super) fn side_color(side: Option<&str>) -> u32 {
    match side {
        Some("paternal") => 0x3B82F6,
        Some("maternal") => 0xEC4899,
        _ => 0x9CA3AF,
    }
}

pub(super) fn side_label(side: Option<&str>) -> &'static str {
    match side {
        Some("paternal") => "Pat",
        Some("maternal") => "Mat",
        _ => "?",
    }
}

// ── Sorting ───────────────────────────────────────────────────────────────────

pub(super) fn has_x_segment(m: &DnaMatchItem) -> bool {
    m.segments.iter().any(|s| {
        let c = s.chromosome.trim().to_ascii_uppercase();
        c == "X" || c == "23" || c == "CHR X" || c == "CHRX"
    })
}

pub(super) fn sort_matches<'a>(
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

pub(super) fn sort_chip(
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
            this.handle_message(DnaMsg::SetMatchesSort(col), cx);
        }))
}
