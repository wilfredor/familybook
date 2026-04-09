use std::collections::HashMap;

use gpui::{Context, PathBuilder, Window, canvas, div, point, prelude::*, px};

use super::tree_helpers::{display_name, family_level_nodes, person_year_span};
use crate::gui::{GpuiRoot, i18n};

// ── Layout constants ──────────────────────────────────────────────────────────
const COUPLE_CARD_W: f32 = 210.0;
const PERSON_ROW_H: f32 = 62.0;
const MARRIAGE_ROW_H: f32 = 22.0;
const COUPLE_CARD_H: f32 = PERSON_ROW_H * 2.0 + MARRIAGE_ROW_H;
const COL_SPACING: f32 = 280.0; // horizontal center-to-center of adjacent generations
const COUPLE_ROW_SPACING: f32 = 220.0; // vertical center-to-center of adjacent couple cards

// ── Data types ────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub(crate) struct LandscapePerson {
    pub id: String,
    pub name: String,
    pub years: Option<String>,
    pub gender: Option<String>,
    pub has_parents: bool,
}

#[derive(Clone)]
pub(crate) struct LandscapeCouple {
    /// Pedigree generation (0 = root couple, 1 = parents, 2 = grandparents …)
    pub g: u32,
    /// 0-indexed couple position within this generation (top-to-bottom)
    pub couple_idx: u32,
    /// World-space top-left of the card
    pub wx: f32,
    pub wy: f32,
    /// Paternal half (even pedigree slot, or root person at g 0)
    pub person_a: Option<LandscapePerson>,
    /// Maternal half (odd pedigree slot, or root spouse at g 0)
    pub person_b: Option<LandscapePerson>,
    /// Marriage year label if available
    pub marriage_label: Option<String>,
}

// ── Layout builder ────────────────────────────────────────────────────────────

pub(crate) fn build_landscape_layout(
    pedigree: Option<&familybook::db::tree::PedigreeTree>,
    family_tree: Option<&familybook::db::tree::FamilyTree>,
) -> Vec<LandscapeCouple> {
    let mut couples: Vec<LandscapeCouple> = Vec::new();

    let Some(ped) = pedigree else {
        return couples;
    };

    // Index pedigree nodes by slot number.
    let mut by_slot: HashMap<u32, &familybook::db::tree::PersonSummary> = HashMap::new();
    for level in &ped.levels {
        for node in &level.nodes {
            by_slot.insert(node.slot, &node.person);
        }
    }

    let max_gen = ped.generations;

    // Generation 0: root + their spouse (from family_tree).
    let root = &ped.root;
    let spouse = family_tree.and_then(|ft| family_level_nodes(ft, "spouse").first().cloned());

    let root_couple = LandscapeCouple {
        g: 0,
        couple_idx: 0,
        wx: couple_wx(0),
        wy: couple_wy(0, 0, 1),
        person_a: Some(landscape_person(root)),
        person_b: spouse.as_ref().map(|p| landscape_person(p)),
        marriage_label: None,
    };
    couples.push(root_couple);

    // Generations 1..max_gen: group adjacent pedigree slots into couples.
    for g in 1..max_gen {
        let num_couples = 1u32 << (g - 1); // 1, 2, 4, 8, …
        let base_slot = 1u32 << g; // first slot at this generation

        for k in 0..num_couples {
            let slot_a = base_slot + 2 * k;
            let slot_b = base_slot + 2 * k + 1;
            let person_a = by_slot.get(&slot_a).map(|p| landscape_person(p));
            let person_b = by_slot.get(&slot_b).map(|p| landscape_person(p));

            if person_a.is_none() && person_b.is_none() {
                continue;
            }

            couples.push(LandscapeCouple {
                g,
                couple_idx: k,
                wx: couple_wx(g),
                wy: couple_wy(k, g, num_couples),
                person_a,
                person_b,
                marriage_label: None,
            });
        }
    }

    couples
}

fn landscape_person(p: &familybook::db::tree::PersonSummary) -> LandscapePerson {
    LandscapePerson {
        id: p.person_id.clone(),
        name: display_name(p),
        years: person_year_span(p),
        gender: p.gender.clone(),
        has_parents: p.has_parents,
    }
}

// World-space X of a generation column's card left edge.
fn couple_wx(g: u32) -> f32 {
    g as f32 * COL_SPACING
}

// World-space Y of the top edge of couple k in generation g.
// num_couples = total couples in this generation.
fn couple_wy(couple_idx: u32, _g: u32, num_couples: u32) -> f32 {
    let center_y = (couple_idx as f32 - (num_couples as f32 - 1.0) * 0.5) * COUPLE_ROW_SPACING;
    center_y - COUPLE_CARD_H * 0.5
}

// ── Renderer ──────────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_tree_landscape_scene(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tree_w = self.tree.tree_w;
        let tree_h = self.tree.tree_h;
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let _t = i18n::t(self.lang);

        let couples = build_landscape_layout(
            self.tree.pedigree.as_deref(),
            self.tree.family_tree.as_deref(),
        );

        if couples.is_empty() {
            return div()
                .relative()
                .w(px(tree_w))
                .h(px(tree_h))
                .overflow_hidden()
                .bg(theme.tokens.colors.bg.panel)
                .child(self.render_tree_empty_placeholder(tree_w, tree_h))
                .into_any_element();
        }

        let zoom = self.tree.zoom.max(0.01);
        let pan_x = self.tree.pan_x;
        let pan_y = self.tree.pan_y;
        let half_w = self.half_w();
        let half_h = self.half_h();
        let selected_id = self.explorer.selected_person_id.clone();

        // ── Colors ────────────────────────────────────────────────────────────
        let bg_panel = theme.tokens.colors.bg.app;
        let card_bg = theme.tokens.colors.bg.elevated;
        let card_border = theme.tokens.colors.border.default;
        let card_radius = px(theme.tokens.density.radius.md);
        let text_primary = theme.tokens.colors.text.primary;
        let text_muted = theme.tokens.colors.text.muted;
        let accent = theme.tokens.colors.accent.default;
        let male_color: gpui::Rgba = theme.tokens.colors.status.info.into();
        let female_color: gpui::Rgba = theme.tokens.colors.status.error.into();
        let connector_color: gpui::Rgba = theme.tokens.colors.border.strong.into();
        let selected_accent = theme.tokens.colors.accent.default;

        // ── Canvas connector layer ────────────────────────────────────────────
        let couples_for_canvas = couples.clone();
        let canvas_layer = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                paint_landscape_connectors(
                    &couples_for_canvas,
                    zoom,
                    pan_x,
                    pan_y,
                    half_w,
                    half_h,
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    connector_color,
                    window,
                );
            },
        );

        // world_to_scene: converts world coords to scene (px on screen)
        let wx_to_sx = |wx: f32| half_w + pan_x + wx * zoom;
        let wy_to_sy = |wy: f32| half_h + pan_y + wy * zoom;
        let scaled_card_w = COUPLE_CARD_W * zoom;
        let scaled_card_h = COUPLE_CARD_H * zoom;
        let scaled_person_h = PERSON_ROW_H * zoom;
        let scaled_marriage_h = MARRIAGE_ROW_H * zoom;

        let mut scene = div()
            .id("tree-landscape-scene")
            .relative()
            .w(px(tree_w))
            .h(px(tree_h))
            .overflow_hidden()
            .bg(bg_panel)
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .child(canvas_layer),
            )
            .on_scroll_wheel(cx.listener(Self::on_tree_scroll))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(Self::on_tree_mouse_down),
            )
            .on_mouse_down(
                gpui::MouseButton::Middle,
                cx.listener(Self::on_tree_mouse_down),
            )
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(Self::on_tree_mouse_down),
            )
            .on_mouse_move(cx.listener(Self::on_tree_mouse_move))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(Self::on_tree_mouse_up))
            .on_mouse_up(
                gpui::MouseButton::Middle,
                cx.listener(Self::on_tree_mouse_up),
            )
            .on_mouse_up(
                gpui::MouseButton::Right,
                cx.listener(Self::on_tree_mouse_up),
            );

        let name_size = (12.0 * zoom).clamp(8.0, 18.0);
        let years_size = (10.0 * zoom).clamp(7.0, 15.0);
        let marriage_size = (9.0 * zoom).clamp(6.0, 13.0);
        let show_text = zoom >= 0.45;
        let show_years = zoom >= 0.58;
        let border_bar_w = (3.5 * zoom).clamp(2.0, 6.0);

        for (card_idx, couple) in couples.iter().enumerate() {
            let sx = wx_to_sx(couple.wx);
            let sy = wy_to_sy(couple.wy);

            let is_a_selected = selected_id
                .as_deref()
                .zip(couple.person_a.as_ref())
                .map(|(sel, p)| sel == p.id)
                .unwrap_or(false);
            let is_b_selected = selected_id
                .as_deref()
                .zip(couple.person_b.as_ref())
                .map(|(sel, p)| sel == p.id)
                .unwrap_or(false);

            // ── Outer card ────────────────────────────────────────────────────
            let card = div()
                .id(("ls_couple", card_idx))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(scaled_card_w))
                .h(px(scaled_card_h))
                .bg(card_bg)
                .border_1()
                .border_color(if is_a_selected || is_b_selected {
                    accent
                } else {
                    card_border
                })
                .rounded(card_radius)
                .overflow_hidden()
                .when(!reduce_fx, |d| d.shadow_sm())
                .flex()
                .flex_col();

            // ── Person row A (father / root) ──────────────────────────────────
            let row_a = build_person_row(
                &couple.person_a,
                scaled_person_h,
                scaled_card_w,
                border_bar_w,
                name_size,
                years_size,
                show_text,
                show_years,
                male_color,
                female_color,
                text_primary,
                text_muted,
                if is_a_selected {
                    selected_accent.opacity(0.12)
                } else {
                    card_bg
                },
                card_idx,
                0,
                cx,
                &couple.person_a,
            );

            // ── Marriage row ──────────────────────────────────────────────────
            let marriage_row = div()
                .h(px(scaled_marriage_h))
                .w_full()
                .flex()
                .items_center()
                .px(px(border_bar_w + 4.0))
                .border_t_1()
                .border_b_1()
                .border_color(card_border)
                .bg(theme.tokens.colors.bg.panel_muted.opacity(0.5))
                .when(show_text, |d| {
                    d.child(
                        div()
                            .text_size(px(marriage_size))
                            .text_color(text_muted)
                            .overflow_hidden()
                            .child(if let Some(label) = &couple.marriage_label {
                                label.clone()
                            } else {
                                String::new()
                            }),
                    )
                });

            // ── Person row B (mother / spouse) ─────────────────────────────────
            let row_b = build_person_row(
                &couple.person_b,
                scaled_person_h,
                scaled_card_w,
                border_bar_w,
                name_size,
                years_size,
                show_text,
                show_years,
                male_color,
                female_color,
                text_primary,
                text_muted,
                if is_b_selected {
                    selected_accent.opacity(0.12)
                } else {
                    card_bg
                },
                card_idx,
                1,
                cx,
                &couple.person_b,
            );

            let card = card.child(row_a).child(marriage_row).child(row_b);
            scene = scene.child(card);
        }

        // ── Expand-right buttons ──────────────────────────────────────────────
        // Show an → button on the right edge of any couple card whose ancestors
        // are not yet in the layout (has_parents but no parent couple rendered).
        let couple_keys: std::collections::HashSet<(u32, u32)> =
            couples.iter().map(|c| (c.g, c.couple_idx)).collect();

        let btn_size = (22.0 * zoom).clamp(14.0, 34.0);
        let btn_half = btn_size * 0.5;
        let btn_text_size = (11.0 * zoom).clamp(8.0, 18.0);
        let expand_bg = theme.tokens.colors.status.warning;
        let expand_fg = theme.tokens.colors.bg.app;

        for (expand_idx, couple) in couples.iter().enumerate() {
            // Only show when at least one person in this couple has parents.
            let couple_has_parents = couple
                .person_a
                .as_ref()
                .map(|p| p.has_parents)
                .unwrap_or(false)
                || couple
                    .person_b
                    .as_ref()
                    .map(|p| p.has_parents)
                    .unwrap_or(false);
            if !couple_has_parents {
                continue;
            }
            // Only show when the parent couple(s) are not already in the layout.
            let parent_in_layout = couple_keys.contains(&(couple.g + 1, couple.couple_idx * 2))
                || couple_keys.contains(&(couple.g + 1, couple.couple_idx * 2 + 1));
            if parent_in_layout {
                continue;
            }

            let bx = wx_to_sx(couple.wx + COUPLE_CARD_W) - btn_half;
            let by = wy_to_sy(couple.wy + COUPLE_CARD_H * 0.5) - btn_half;

            let expand_btn = div()
                .id(("ls_expand_right", expand_idx))
                .absolute()
                .left(px(bx))
                .top(px(by))
                .w(px(btn_size))
                .h(px(btn_size))
                .rounded(theme.corner(999.0))
                .bg(expand_bg)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(btn_text_size))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(expand_fg)
                .cursor_pointer()
                .hover(|h| h.opacity(0.75))
                .child("→")
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.tree.pedigree_depth < 10 {
                        this.tree.pedigree_depth += 1;
                        let root = this.explorer.root_person_id.clone();
                        if !root.is_empty() {
                            this.load_tree_for_root_async(root, false, cx);
                        }
                    }
                    cx.notify();
                }));
            scene = scene.child(expand_btn);
        }

        scene.into_any_element()
    }
}

// ── Person row builder ────────────────────────────────────────────────────────
#[allow(clippy::too_many_arguments)]
fn build_person_row(
    person: &Option<LandscapePerson>,
    row_h: f32,
    card_w: f32,
    bar_w: f32,
    name_size: f32,
    years_size: f32,
    show_text: bool,
    show_years: bool,
    male_color: gpui::Rgba,
    female_color: gpui::Rgba,
    text_primary: gpui::Hsla,
    text_muted: gpui::Hsla,
    row_bg: gpui::Hsla,
    card_idx: usize,
    row_idx: usize,
    cx: &mut gpui::Context<GpuiRoot>,
    person_data: &Option<LandscapePerson>,
) -> gpui::AnyElement {
    let bar_color = person
        .as_ref()
        .map(|p| gender_bar_color(p.gender.as_deref(), male_color, female_color))
        .unwrap_or(gpui::rgba(0x88888820));

    let pid = person_data.as_ref().map(|p| p.id.clone());

    div()
        .id(("ls_person_row", card_idx * 2 + row_idx))
        .h(px(row_h))
        .w(px(card_w))
        .flex()
        .flex_row()
        .items_center()
        .bg(row_bg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(pid) = pid.clone() {
                if !this.tree.drag_moved {
                    this.select_root_from_node(pid, cx);
                }
            }
        }))
        .child(
            // colored left bar
            div()
                .w(px(bar_w))
                .h(px(row_h))
                .bg(gpui::Hsla::from(bar_color)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .px(px(6.0))
                .overflow_hidden()
                .w_full()
                .when(show_text, |d| {
                    d.child(
                        div()
                            .text_size(px(name_size))
                            .text_color(text_primary)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .overflow_hidden()
                            .child(person.as_ref().map(|p| p.name.clone()).unwrap_or_default()),
                    )
                    .when(show_years, |d| {
                        d.child(
                            div()
                                .text_size(px(years_size))
                                .text_color(text_muted)
                                .overflow_hidden()
                                .child(
                                    person
                                        .as_ref()
                                        .and_then(|p| p.years.clone())
                                        .unwrap_or_default(),
                                ),
                        )
                    })
                }),
        )
        .into_any_element()
}

fn gender_bar_color(
    gender: Option<&str>,
    male_color: gpui::Rgba,
    female_color: gpui::Rgba,
) -> gpui::Rgba {
    match gender.map(|g| g.to_ascii_lowercase()).as_deref() {
        Some("m") | Some("male") | Some("masculino") | Some("hombre") => male_color,
        Some("f") | Some("female") | Some("femenino") | Some("mujer") => female_color,
        _ => gpui::rgba(0x88888850),
    }
}

// ── Canvas connectors ─────────────────────────────────────────────────────────

fn paint_landscape_connectors(
    couples: &[LandscapeCouple],
    zoom: f32,
    pan_x: f32,
    pan_y: f32,
    half_w: f32,
    half_h: f32,
    origin_x: f32,
    origin_y: f32,
    color: gpui::Rgba,
    window: &mut Window,
) {
    let sx = |wx: f32| origin_x + half_w + pan_x + wx * zoom;
    let sy = |wy: f32| origin_y + half_h + pan_y + wy * zoom;
    let line_w = (1.2 * zoom.sqrt()).clamp(0.8, 2.8);

    // Index couples by (g, couple_idx) for fast lookup.
    let mut by_key: HashMap<(u32, u32), &LandscapeCouple> = HashMap::new();
    for c in couples {
        by_key.insert((c.g, c.couple_idx), c);
    }

    // For each child couple, draw connector to its two parent couples.
    // Child couple at (g, k) connects to parents at (g+1, 2k) and (g+1, 2k+1).
    for child in couples {
        let parent_a = by_key.get(&(child.g + 1, child.couple_idx * 2));
        let parent_b = by_key.get(&(child.g + 1, child.couple_idx * 2 + 1));

        if parent_a.is_none() && parent_b.is_none() {
            continue;
        }

        // Right-center of the child card.
        let child_cx = sx(child.wx + COUPLE_CARD_W);
        let child_cy = sy(child.wy + COUPLE_CARD_H * 0.5);

        // Mid-X between child column right and parent column left.
        let mid_x = sx(child.wx + COUPLE_CARD_W + (COL_SPACING - COUPLE_CARD_W) * 0.5);

        // Horizontal stub from child right edge to mid-X.
        paint_h_line(window, child_cx, mid_x, child_cy, color, line_w);

        // For each parent, draw vertical from mid_x to parent Y, then horizontal to parent.
        for parent in [parent_a, parent_b].iter().flatten() {
            let parent_cy = sy(parent.wy + COUPLE_CARD_H * 0.5);
            let parent_lx = sx(parent.wx);

            // Vertical segment at mid_x.
            paint_v_line(window, mid_x, child_cy, parent_cy, color, line_w);
            // Horizontal segment to parent card.
            paint_h_line(window, mid_x, parent_lx, parent_cy, color, line_w);
        }
    }
}

fn paint_h_line(window: &mut Window, x0: f32, x1: f32, y: f32, color: gpui::Rgba, width: f32) {
    let mut b = PathBuilder::stroke(px(width));
    b.move_to(point(px(x0), px(y)));
    b.line_to(point(px(x1), px(y)));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_v_line(window: &mut Window, x: f32, y0: f32, y1: f32, color: gpui::Rgba, width: f32) {
    let mut b = PathBuilder::stroke(px(width));
    b.move_to(point(px(x), px(y0)));
    b.line_to(point(px(x), px(y1)));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
