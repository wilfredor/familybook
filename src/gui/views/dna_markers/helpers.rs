use gpui::{IntoElement, div, prelude::*, px, rgb};

// ── Colour helpers ────────────────────────────────────────────────────────────

pub(super) fn genotype_color(genotype: &str) -> u32 {
    match genotype {
        g if g.contains('-') => 0x6B7280,
        "AA" | "CC" | "GG" | "TT" => 0x10B981,
        _ => 0x3B82F6,
    }
}

pub(super) fn category_badge_color(cat: &str) -> u32 {
    match cat {
        "health" => 0xEF4444,
        "physical" => 0x8B5CF6,
        "behavior" => 0xF59E0B,
        _ => 0x6B7280,
    }
}

/// Map Ensembl consequence term to a background colour for the badge.
pub(super) fn consequence_color(cons: &str) -> u32 {
    if cons.contains("stop")
        || cons.contains("frameshift")
        || cons.contains("splice_acceptor")
        || cons.contains("splice_donor")
    {
        0xEF4444 // red — high impact
    } else if cons.contains("missense") || cons.contains("inframe") || cons.contains("start_lost") {
        0xF59E0B // amber — moderate
    } else if cons.contains("synonymous") || cons.contains("splice_region") {
        0x22C55E // green — low
    } else if cons.contains("upstream")
        || cons.contains("downstream")
        || cons.contains("intron")
        || cons.contains("UTR")
    {
        0x6B7280 // grey — modifier
    } else {
        0x6B7280
    }
}

pub(super) const PAGE_SIZE: usize = 100;

// ── Small layout helpers ──────────────────────────────────────────────────────

pub(super) fn legend_dot_hex(hex: u32, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(div().w(px(10.0)).h(px(10.0)).bg(rgb(hex)))
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
}

pub(super) fn stat_chip_fn(value: &str, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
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

pub(super) fn detail_row_fn(
    label: &str,
    value: &str,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_2()
        .text_xs()
        .child(
            div()
                .w(px(80.0))
                .text_color(theme.tokens.colors.text.muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_color(theme.tokens.colors.text.primary)
                .child(value.to_string()),
        )
}

pub(super) fn qc_chip(value: &str, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_0p5()
        .items_baseline()
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label.to_string()),
        )
}

/// Returns a one-line ROH genealogical interpretation based on autozygosity %.
pub(super) fn roh_interpretation(autozygosity_pct: f64) -> &'static str {
    if autozygosity_pct >= 6.25 {
        "Autozigosidad elevada: posible endogamia reciente (padres relacionados en ~3–4 grados)."
    } else if autozygosity_pct >= 1.5 {
        "Autozigosidad moderada: ascendencia de población pequeña o parentesco lejano esperado."
    } else if autozygosity_pct >= 0.5 {
        "Autozigosidad baja: dentro del rango típico de poblaciones outbred."
    } else {
        "Autozigosidad muy baja o sin ROH detectados: sin indicios de endogamia reciente."
    }
}
