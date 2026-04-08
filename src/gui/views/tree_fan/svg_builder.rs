use std::collections::HashSet;
use std::fmt::Write as _;
use std::f32::consts::PI;
use std::hash::{Hash, Hasher};

use super::{
    FanChartGeometry, FanSectorGeometry, FanWorldBounds, FanPalette,
    FanLabelDensity, FanLabelMetrics, FanChartStyle,
    FAN_SVG_OVERSAMPLE, FAN_FONT_FAMILY, FAN_RING_GAP,
    wrap_name_lines,
};
use super::geometry::{
    fan_ring_inner, fan_ring_outer, angle_for_slot_boundary, branch_bucket_for_slot,
    fan_label_metrics, sector_svg_path, arc_svg_path, fan_svg_point,
};
use crate::gui::{GpuiRoot, theme::ThemeMode};

#[allow(dead_code)] // kept for future export/runtime comparison utilities
pub(super) fn build_fan_chart_svg(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    fan_style: FanChartStyle,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) -> String {
    match fan_style {
        FanChartStyle::Traditional => {
            build_traditional_fan_chart_svg(geometry, bounds, palette, selected_id, path_ids)
        }
        FanChartStyle::FamilySearch => {
            build_familysearch_fan_chart_svg(geometry, bounds, palette, selected_id, path_ids)
        }
    }
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn build_traditional_fan_chart_svg(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) -> String {
    let mut svg = String::new();
    let view_width = bounds.width();
    let view_height = bounds.height();
    let svg_width = (view_width * FAN_SVG_OVERSAMPLE).max(1.0);
    let svg_height = (view_height * FAN_SVG_OVERSAMPLE).max(1.0);

    let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="0 0 {:.2} {:.2}">"#,
        svg_width, svg_height, view_width, view_height
    );

    for ring in 1..=geometry.ancestor_rings {
        let total_slots = 1_u32 << ring;
        let inner_radius = fan_ring_inner(geometry, ring);
        let outer_radius = fan_ring_outer(geometry, ring);
        for slot_index in 0..total_slots {
            let branch_bucket = branch_bucket_for_slot(slot_index, total_slots);
            let start_angle = angle_for_slot_boundary(
                slot_index,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let end_angle = angle_for_slot_boundary(
                slot_index + 1,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let path = sector_svg_path(
                geometry.origin,
                bounds,
                inner_radius,
                outer_radius,
                start_angle,
                end_angle,
            );
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.35"/>"#,
                path,
                palette.branch_backgrounds[branch_bucket],
                palette.branch_strokes[branch_bucket].opacity(0.54),
            );
        }
    }

    for sector in &geometry.sectors {
        let is_selected = selected_id.is_some_and(|selected| selected == sector.person_id.as_str());
        let is_path = path_ids.contains(&sector.person_id);
        let branch_index = sector.branch_bucket.min(3);
        let fill = if is_selected {
            palette.selected_fill
        } else if is_path {
            palette.path_fill
        } else {
            palette.branch_fills[branch_index]
        };
        let stroke = if is_selected {
            palette.selected_stroke
        } else if is_path {
            palette.path_stroke
        } else {
            palette.branch_strokes[branch_index]
        };
        let path = sector_svg_path(
            geometry.origin,
            bounds,
            sector.inner_radius,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        let _ = writeln!(
            svg,
            r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.55"/>"#,
            path, fill, stroke
        );
    }

    let root_center = fan_svg_point(geometry.origin, bounds);
    let _ = writeln!(
        svg,
        r#"  <circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{}" stroke="{}" stroke-width="1.8"/>"#,
        root_center.x,
        root_center.y,
        geometry.core_radius,
        palette.root_fill,
        if selected_id == Some(geometry.root_person_id.as_str()) {
            palette.selected_stroke
        } else if path_ids.contains(&geometry.root_person_id) {
            palette.path_stroke
        } else {
            palette.root_stroke
        },
    );

    push_root_label_svg(&mut svg, geometry, bounds, palette);
    for sector in &geometry.sectors {
        push_sector_label_svg(&mut svg, sector, bounds, palette, selected_id, path_ids);
    }

    svg.push_str("</svg>");
    svg
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn build_familysearch_fan_chart_svg(
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) -> String {
    let mut svg = String::new();
    let view_width = bounds.width();
    let view_height = bounds.height();
    let svg_width = (view_width * FAN_SVG_OVERSAMPLE).max(1.0);
    let svg_height = (view_height * FAN_SVG_OVERSAMPLE).max(1.0);

    let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="0 0 {:.2} {:.2}">"#,
        svg_width, svg_height, view_width, view_height
    );

    for ring in 1..=geometry.ancestor_rings {
        let total_slots = 1_u32 << ring;
        let inner_radius = fan_ring_inner(geometry, ring);
        let outer_radius = fan_ring_outer(geometry, ring);
        for slot_index in 0..total_slots {
            let start_angle = angle_for_slot_boundary(
                slot_index,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let end_angle = angle_for_slot_boundary(
                slot_index + 1,
                total_slots,
                geometry.left_angle,
                geometry.right_angle,
            );
            let path = sector_svg_path(
                geometry.origin,
                bounds,
                inner_radius,
                outer_radius,
                start_angle,
                end_angle,
            );
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.15"/>"#,
                path, palette.neutral_fill, palette.separator_stroke,
            );
        }
    }

    for sector in &geometry.sectors {
        let is_selected = selected_id.is_some_and(|selected| selected == sector.person_id.as_str());
        let is_path = path_ids.contains(&sector.person_id);
        let branch_index = sector.branch_bucket.min(3);
        let fill = if is_selected {
            palette.selected_fill
        } else if is_path {
            palette.path_fill
        } else {
            palette.neutral_fill
        };
        let stroke = if is_selected {
            palette.selected_stroke
        } else if is_path {
            palette.path_stroke
        } else {
            palette.separator_stroke
        };
        let path = sector_svg_path(
            geometry.origin,
            bounds,
            sector.inner_radius,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        let _ = writeln!(
            svg,
            r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.2"/>"#,
            path, fill, stroke
        );

        let accent = if is_selected {
            palette.selected_stroke
        } else if is_path {
            palette.path_stroke
        } else {
            palette.branch_strokes[branch_index]
        };
        let arc_path = arc_svg_path(
            geometry.origin,
            bounds,
            sector.outer_radius,
            sector.start_angle,
            sector.end_angle,
        );
        let _ = writeln!(
            svg,
            r#"  <path d="{}" fill="none" stroke="{}" stroke-width="2.8" stroke-linecap="round"/>"#,
            arc_path, accent
        );
    }

    push_familysearch_descendant_stub_svg(&mut svg, geometry, bounds, palette);

    let root_center = fan_svg_point(geometry.origin, bounds);
    let _ = writeln!(
        svg,
        r#"  <circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{}" stroke="{}" stroke-width="1.8"/>"#,
        root_center.x,
        root_center.y,
        geometry.core_radius,
        palette.root_fill,
        if selected_id == Some(geometry.root_person_id.as_str()) {
            palette.selected_stroke
        } else if path_ids.contains(&geometry.root_person_id) {
            palette.path_stroke
        } else {
            palette.root_stroke
        },
    );

    push_root_label_svg(&mut svg, geometry, bounds, palette);
    for sector in &geometry.sectors {
        push_sector_label_svg(&mut svg, sector, bounds, palette, selected_id, path_ids);
    }

    svg.push_str("</svg>");
    svg
}

#[allow(dead_code)] // kept for future export/runtime comparison utilities
fn push_familysearch_descendant_stub_svg(
    svg: &mut String,
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
) {
    let start_angle = 4.0 * PI / 3.0;
    let end_angle = 5.0 * PI / 3.0;
    let inner_base = geometry.core_radius + 10.0;
    let ring_step = 42.0;

    for ring in 0..2 {
        let inner_radius = inner_base + ring as f32 * ring_step;
        let outer_radius = inner_radius + ring_step - FAN_RING_GAP;
        let total_slots = if ring == 0 { 2 } else { 4 };
        for slot_index in 0..total_slots {
            let start = angle_for_slot_boundary(slot_index, total_slots, end_angle, start_angle);
            let end = angle_for_slot_boundary(slot_index + 1, total_slots, end_angle, start_angle);
            let path = sector_svg_path(
                geometry.origin,
                bounds,
                inner_radius,
                outer_radius,
                start,
                end,
            );
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="{}" stroke="{}" stroke-width="1.0"/>"#,
                path,
                palette.descendant_fill,
                palette.separator_stroke.opacity(0.92),
            );
            let outer_arc = arc_svg_path(geometry.origin, bounds, outer_radius, start, end);
            let _ = writeln!(
                svg,
                r#"  <path d="{}" fill="none" stroke="{}" stroke-width="2.6" stroke-linecap="round"/>"#,
                outer_arc, palette.descendant_stroke,
            );
        }
    }
}

fn push_root_label_svg(
    svg: &mut String,
    geometry: &FanChartGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
) {
    let center = fan_svg_point(geometry.origin, bounds);
    let root_font = (geometry.core_radius * 0.24).clamp(11.0, 16.0);
    let year_font = (root_font * 0.84).clamp(9.0, 13.0);
    let line_height = root_font * 1.08;

    let mut lines = wrap_name_lines(&geometry.root_name)
        .into_iter()
        .take(2)
        .map(|line| (line, false, root_font))
        .collect::<Vec<_>>();
    if let Some(years) = &geometry.root_years {
        lines.push((years.clone(), true, year_font));
    }

    let total_height = (lines.len().saturating_sub(1) as f32) * line_height;
    for (index, (line, muted, font_size)) in lines.into_iter().enumerate() {
        let y = center.y + index as f32 * line_height - total_height * 0.5;
        let _ = writeln!(
            svg,
            r#"  <text x="{:.2}" y="{:.2}" text-anchor="middle" dominant-baseline="central" font-family="{}" font-size="{:.2}" font-weight="600" fill="{}">{}</text>"#,
            center.x,
            y,
            FAN_FONT_FAMILY,
            font_size,
            if muted {
                palette.muted_text
            } else {
                palette.text
            },
            xml_escape(&line),
        );
    }
}

fn push_sector_label_svg(
    svg: &mut String,
    sector: &FanSectorGeometry,
    bounds: FanWorldBounds,
    palette: &FanPalette,
    selected_id: Option<&str>,
    path_ids: &HashSet<String>,
) {
    let Some(metrics) = fan_label_metrics(sector) else {
        return;
    };
    let anchor = fan_svg_point(sector.label_anchor, bounds);
    let label_color = if selected_id == Some(sector.person_id.as_str()) {
        palette.selected_stroke
    } else if path_ids.contains(&sector.person_id) {
        palette.path_text
    } else {
        palette.text
    };
    let lines = fan_sector_text_lines(sector, metrics);
    if lines.is_empty() {
        return;
    }

    let total_height = (lines.len().saturating_sub(1) as f32) * metrics.line_height;
    let _ = writeln!(
        svg,
        r#"  <g transform="translate({:.2} {:.2}) rotate({:.2})">"#,
        anchor.x, anchor.y, metrics.rotation_deg
    );
    for (index, (line, muted, font_size)) in lines.into_iter().enumerate() {
        let y = index as f32 * metrics.line_height - total_height * 0.5;
        let _ = writeln!(
            svg,
            r#"    <text x="0" y="{:.2}" text-anchor="middle" dominant-baseline="central" font-family="{}" font-size="{:.2}" font-weight="600" fill="{}">{}</text>"#,
            y,
            FAN_FONT_FAMILY,
            font_size,
            if muted {
                palette.muted_text
            } else {
                label_color
            },
            xml_escape(&line),
        );
    }
    svg.push_str("  </g>\n");
}

fn fan_sector_text_lines(
    sector: &FanSectorGeometry,
    metrics: FanLabelMetrics,
) -> Vec<(String, bool, f32)> {
    let char_limit = ((metrics.block_width / metrics.font_size) * 2.35)
        .floor()
        .clamp(6.0, 24.0) as usize;
    match metrics.density {
        FanLabelDensity::Hidden => Vec::new(),
        FanLabelDensity::Initials => vec![(
            initials_for_label(&sector.name),
            false,
            (metrics.font_size * 1.06).clamp(10.0, 14.5),
        )],
        FanLabelDensity::Compact => {
            let max_name_lines = if metrics.block_height >= metrics.line_height * 2.35 {
                2
            } else {
                1
            };
            let lines = wrap_name_lines_with_limit(&sector.name, char_limit, max_name_lines);
            if lines.is_empty() {
                vec![(initials_for_label(&sector.name), false, metrics.font_size)]
            } else {
                lines
                    .into_iter()
                    .map(|line| (line, false, metrics.font_size))
                    .collect()
            }
        }
        FanLabelDensity::Full => {
            let max_name_lines = if metrics.block_height >= metrics.line_height * 3.25 {
                3
            } else {
                2
            };
            let name_lines = wrap_name_lines_with_limit(&sector.name, char_limit, max_name_lines);
            let mut lines = name_lines
                .into_iter()
                .map(|line| (line, false, metrics.font_size))
                .collect::<Vec<_>>();
            if metrics.block_height >= metrics.line_height * (max_name_lines as f32 + 1.05)
                && let Some(years) = &sector.years_label
            {
                lines.push((years.clone(), true, metrics.font_size * 0.82));
            }
            lines
        }
    }
}

pub(super) fn fan_palette(root: &GpuiRoot) -> FanPalette {
    let theme = &root.theme;
    let mode = theme.mode;
    let branch_fill_alpha = match mode {
        ThemeMode::Dark => 0.26,
        ThemeMode::Light => 0.18,
        ThemeMode::Win95 => 0.24,
    };
    let branch_bg_alpha = match mode {
        ThemeMode::Dark => 0.10,
        ThemeMode::Light => 0.07,
        ThemeMode::Win95 => 0.12,
    };
    let branch_stroke_alpha = match mode {
        ThemeMode::Dark => 0.82,
        ThemeMode::Light => 0.70,
        ThemeMode::Win95 => 0.88,
    };

    FanPalette {
        background: match mode {
            ThemeMode::Dark => theme.tokens.colors.bg.app,
            ThemeMode::Light => theme.tokens.colors.bg.surface,
            ThemeMode::Win95 => theme.tokens.colors.bg.panel_muted,
        },
        neutral_fill: theme.tokens.colors.bg.panel.opacity(match mode {
            ThemeMode::Dark => 0.64,
            ThemeMode::Light => 0.78,
            ThemeMode::Win95 => 0.86,
        }),
        separator_stroke: theme.tokens.colors.border.default.opacity(match mode {
            ThemeMode::Dark => 0.66,
            ThemeMode::Light => 0.56,
            ThemeMode::Win95 => 0.82,
        }),
        root_fill: theme.tokens.colors.bg.elevated.opacity(match mode {
            ThemeMode::Dark => 0.98,
            ThemeMode::Light => 0.96,
            ThemeMode::Win95 => 0.98,
        }),
        root_stroke: theme.tokens.colors.border.default.opacity(match mode {
            ThemeMode::Dark => 0.82,
            ThemeMode::Light => 0.68,
            ThemeMode::Win95 => 0.92,
        }),
        text: theme.tokens.colors.text.primary,
        muted_text: theme.tokens.colors.text.muted,
        selected_fill: theme.tokens.colors.bg.selected.opacity(match mode {
            ThemeMode::Dark => 0.46,
            ThemeMode::Light => 0.26,
            ThemeMode::Win95 => 0.38,
        }),
        selected_stroke: theme.tokens.colors.accent.default,
        path_fill: theme.tokens.colors.status.warning.opacity(match mode {
            ThemeMode::Dark => 0.24,
            ThemeMode::Light => 0.18,
            ThemeMode::Win95 => 0.22,
        }),
        path_stroke: theme.tokens.colors.status.warning,
        path_text: theme.tokens.colors.status.warning,
        descendant_fill: theme.tokens.colors.bg.panel.opacity(match mode {
            ThemeMode::Dark => 0.72,
            ThemeMode::Light => 0.84,
            ThemeMode::Win95 => 0.90,
        }),
        descendant_stroke: theme.tokens.colors.accent.default.opacity(match mode {
            ThemeMode::Dark => 0.84,
            ThemeMode::Light => 0.72,
            ThemeMode::Win95 => 0.92,
        }),
        branch_backgrounds: [
            theme.tokens.colors.status.info.opacity(branch_bg_alpha),
            theme.tokens.colors.status.success.opacity(branch_bg_alpha),
            theme.tokens.colors.status.error.opacity(branch_bg_alpha),
            theme.tokens.colors.status.warning.opacity(branch_bg_alpha),
        ],
        branch_fills: [
            theme.tokens.colors.status.info.opacity(branch_fill_alpha),
            theme
                .tokens
                .colors
                .status
                .success
                .opacity(branch_fill_alpha),
            theme.tokens.colors.status.error.opacity(branch_fill_alpha),
            theme
                .tokens
                .colors
                .status
                .warning
                .opacity(branch_fill_alpha),
        ],
        branch_strokes: [
            theme.tokens.colors.status.info.opacity(branch_stroke_alpha),
            theme
                .tokens
                .colors
                .status
                .success
                .opacity(branch_stroke_alpha),
            theme
                .tokens
                .colors
                .status
                .error
                .opacity(branch_stroke_alpha),
            theme
                .tokens
                .colors
                .status
                .warning
                .opacity(branch_stroke_alpha),
        ],
    }
}

fn wrap_name_lines_with_limit(name: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let max_chars = max_chars.max(3);
    let max_lines = max_lines.max(1);
    let parts = name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut index = 0usize;

    for _ in 0..max_lines {
        if index >= parts.len() {
            break;
        }

        let mut line = String::new();
        while index < parts.len() {
            let word = parts[index];
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };

            if candidate.chars().count() <= max_chars {
                line = candidate;
                index += 1;
                continue;
            }

            if line.is_empty() {
                line = ellipsize(word, max_chars);
                index += 1;
            }
            break;
        }

        if !line.is_empty() {
            lines.push(line);
        }
    }

    if index < parts.len()
        && let Some(last) = lines.last_mut()
    {
        *last = ellipsize(last, max_chars);
    }

    lines
}

fn ellipsize(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let mut clipped = text
        .chars()
        .take(max_chars.saturating_sub(1))
        .collect::<String>();
    clipped.push('…');
    clipped
}

fn initials_for_label(name: &str) -> String {
    let mut initials = String::new();
    for part in name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
    {
        if let Some(ch) = part.chars().next() {
            initials.push(ch.to_ascii_uppercase());
        }
        if initials.len() >= 2 {
            break;
        }
    }
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Stable 64-bit key for a sector's label content.
pub(super) fn fan_label_cache_key(slot: u32, name: &str, years: Option<&str>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    slot.hash(&mut hasher);
    name.hash(&mut hasher);
    years.hash(&mut hasher);
    Hasher::finish(&hasher)
}

/// Split a full name into (given_names, SURNAME).
/// The last whitespace-separated token is treated as the surname.
pub(super) fn split_name_for_label(name: &str) -> (Option<String>, String) {
    let mut words: Vec<&str> = name.split_whitespace().collect();
    if words.is_empty() {
        return (None, String::new());
    }
    let surname = words.pop().expect("words is non-empty: empty case returned early above").to_uppercase();
    if words.is_empty() {
        (None, surname)
    } else {
        (Some(words.join(" ")), surname)
    }
}

/// Build SVG bytes for a single sector label.
/// The SVG is centred at origin with viewBox = (−bw/2, −bh/2, bw, bh).
/// Lines: [given names (regular)] / [SURNAME (bold)] / [dates (smaller)].
pub(super) fn build_sector_label_svg(sector: &FanSectorGeometry, metrics: &FanLabelMetrics) -> Vec<u8> {
    let bw = metrics.block_width;
    let bh = metrics.block_height;
    let fs = metrics.font_size;
    let lh = metrics.line_height * 1.1; // slight extra spacing

    struct Line {
        text: String,
        size: f32,
        bold: bool,
    }

    let mut lines: Vec<Line> = Vec::new();

    match metrics.density {
        FanLabelDensity::Initials => {
            let init = initials_for_label(&sector.name);
            lines.push(Line {
                text: init,
                size: (fs * 1.05).clamp(10.0, 15.0),
                bold: false,
            });
        }
        FanLabelDensity::Compact => {
            // One-line abbreviated name: just the surname in caps.
            let (_, surname) = split_name_for_label(&sector.name);
            if !surname.is_empty() {
                lines.push(Line {
                    text: surname,
                    size: fs,
                    bold: true,
                });
            } else {
                let char_limit = ((bw / fs) * 2.2).floor().clamp(6.0, 20.0) as usize;
                let name_lines = wrap_name_lines_with_limit(&sector.name, char_limit, 2);
                for l in name_lines {
                    lines.push(Line {
                        text: l,
                        size: fs,
                        bold: false,
                    });
                }
            }
        }
        FanLabelDensity::Full => {
            let (given, surname) = split_name_for_label(&sector.name);
            let char_limit = ((bw / fs) * 2.2).floor().clamp(6.0, 22.0) as usize;
            if let Some(g) = given.filter(|s| !s.is_empty()) {
                let given_size = (fs * 0.88).max(7.5);
                let wrapped = wrap_name_lines_with_limit(&g, char_limit, 1);
                for l in wrapped {
                    lines.push(Line {
                        text: l,
                        size: given_size,
                        bold: false,
                    });
                }
            }
            if !surname.is_empty() {
                lines.push(Line {
                    text: surname,
                    size: fs,
                    bold: true,
                });
            }
            if let Some(years) = &sector.years_label {
                let date_size = (fs * 0.80).max(7.0);
                // Only add dates if there is still vertical room.
                let used_h = (lines.len() as f32) * lh;
                if bh - used_h >= date_size * 1.2 {
                    lines.push(Line {
                        text: years.clone(),
                        size: date_size,
                        bold: false,
                    });
                }
            }
        }
        FanLabelDensity::Hidden => {}
    }

    if lines.is_empty() {
        return b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec();
    }

    let n = lines.len();
    let total_span = (n.saturating_sub(1)) as f32 * lh;
    let first_y = -total_span * 0.5;

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.2} {:.2} {:.2} {:.2}">"#,
        -bw / 2.0,
        -bh / 2.0,
        bw,
        bh
    );
    for (i, line) in lines.iter().enumerate() {
        let y = first_y + i as f32 * lh;
        let weight = if line.bold { "700" } else { "400" };
        svg.push_str(&format!(
            r#"<text x="0" y="{:.2}" font-family="Helvetica Neue,Arial,sans-serif" font-size="{:.2}" font-weight="{}" text-anchor="middle" dominant-baseline="central">{}</text>"#,
            y,
            line.size,
            weight,
            xml_escape(&line.text)
        ));
    }
    svg.push_str("</svg>");
    svg.into_bytes()
}
