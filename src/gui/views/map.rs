use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::messages::{ExplorerMsg, UiMsg};
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, View, i18n};

// ---------------------------------------------------------------------------
// Equirectangular projection constants
// ---------------------------------------------------------------------------

const MAP_LAT_MIN: f32 = -60.0;
const MAP_LAT_MAX: f32 = 82.0;
const MAP_LON_MIN: f32 = -180.0;
const MAP_LON_MAX: f32 = 180.0;

fn project_x(lon: f32, w: f32) -> f32 {
    (lon - MAP_LON_MIN) / (MAP_LON_MAX - MAP_LON_MIN) * w
}

fn project_y(lat: f32, h: f32) -> f32 {
    // Latitude increases upward, y increases downward — flip.
    (1.0 - (lat - MAP_LAT_MIN) / (MAP_LAT_MAX - MAP_LAT_MIN)) * h
}

// ---------------------------------------------------------------------------
// Static geocoding table
// ---------------------------------------------------------------------------

/// Maps lowercase place-name fragments to (lat, lon).
/// We try each comma-separated token of a place string against this table.
static PLACE_COORDS: &[(&str, f32, f32)] = &[
    // Americas
    ("venezuela", 8.0, -66.0),
    ("colombia", 4.0, -72.0),
    ("ecuador", -2.0, -77.5),
    ("peru", -9.0, -75.0),
    ("bolivia", -16.0, -64.0),
    ("chile", -35.0, -71.0),
    ("argentina", -38.0, -63.0),
    ("brasil", -10.0, -55.0),
    ("brazil", -10.0, -55.0),
    ("paraguay", -23.0, -58.0),
    ("uruguay", -33.0, -56.0),
    ("guyana", 5.0, -59.0),
    ("suriname", 4.0, -56.0),
    ("panama", 9.0, -80.0),
    ("costa rica", 9.7, -84.0),
    ("nicaragua", 12.0, -85.0),
    ("honduras", 15.0, -86.5),
    ("el salvador", 13.7, -88.9),
    ("guatemala", 15.0, -90.0),
    ("belize", 17.0, -88.5),
    ("mexico", 23.0, -102.0),
    ("cuba", 21.5, -80.0),
    ("haiti", 19.0, -72.5),
    ("dominican republic", 19.0, -70.7),
    ("puerto rico", 18.2, -66.5),
    ("jamaica", 18.1, -77.3),
    ("trinidad", 10.5, -61.3),
    ("usa", 39.0, -95.0),
    ("united states", 39.0, -95.0),
    ("canada", 56.0, -96.0),
    // Europe
    ("spain", 40.0, -3.7),
    ("españa", 40.0, -3.7),
    ("portugal", 39.5, -8.0),
    ("france", 46.0, 2.0),
    ("italia", 42.0, 12.5),
    ("italy", 42.0, 12.5),
    ("germany", 51.0, 10.0),
    ("alemania", 51.0, 10.0),
    ("uk", 52.0, -1.0),
    ("united kingdom", 52.0, -1.0),
    ("england", 52.5, -1.5),
    ("scotland", 56.5, -4.0),
    ("ireland", 53.0, -8.0),
    ("netherlands", 52.3, 5.3),
    ("belgium", 50.5, 4.5),
    ("switzerland", 47.0, 8.0),
    ("austria", 47.5, 14.5),
    ("poland", 52.0, 20.0),
    ("russia", 60.0, 100.0),
    ("ukraine", 49.0, 32.0),
    ("sweden", 62.0, 15.0),
    ("norway", 64.0, 11.0),
    ("denmark", 56.0, 10.0),
    ("finland", 64.0, 26.0),
    ("czech republic", 49.8, 15.5),
    ("slovakia", 48.7, 19.5),
    ("hungary", 47.0, 19.5),
    ("romania", 46.0, 25.0),
    ("bulgaria", 43.0, 25.0),
    ("greece", 39.0, 22.0),
    ("turkey", 39.0, 35.0),
    ("croatia", 45.0, 16.0),
    ("serbia", 44.0, 21.0),
    ("bosnia", 44.0, 17.5),
    // Middle East & Africa
    ("israel", 31.5, 34.8),
    ("palestina", 31.9, 35.2),
    ("lebanon", 33.9, 35.5),
    ("jordan", 31.0, 36.0),
    ("saudi arabia", 24.0, 45.0),
    ("egypt", 26.0, 30.0),
    ("morocco", 32.0, -5.0),
    ("marruecos", 32.0, -5.0),
    ("nigeria", 9.0, 8.0),
    ("south africa", -29.0, 25.0),
    ("kenya", 1.0, 38.0),
    ("ethiopia", 9.0, 40.0),
    ("ghana", 8.0, -2.0),
    ("cameroon", 6.0, 12.0),
    // Asia & Oceania
    ("china", 35.0, 105.0),
    ("japan", 36.0, 138.0),
    ("india", 20.0, 78.0),
    ("pakistan", 30.0, 70.0),
    ("bangladesh", 24.0, 90.0),
    ("indonesia", -5.0, 120.0),
    ("philippines", 13.0, 122.0),
    ("south korea", 37.0, 127.5),
    ("north korea", 40.0, 127.0),
    ("vietnam", 16.0, 108.0),
    ("thailand", 15.0, 101.0),
    ("malaysia", 2.5, 112.0),
    ("australia", -25.0, 133.0),
    ("new zealand", -42.0, 173.0),
    // Major cities
    ("caracas", 10.5, -66.9),
    ("bogotá", 4.7, -74.1),
    ("bogota", 4.7, -74.1),
    ("lima", -12.0, -77.0),
    ("santiago", -33.5, -70.7),
    ("buenos aires", -34.6, -58.4),
    ("sao paulo", -23.5, -46.6),
    ("rio de janeiro", -22.9, -43.2),
    ("mexico city", 19.4, -99.1),
    ("ciudad de mexico", 19.4, -99.1),
    ("new york", 40.7, -74.0),
    ("los angeles", 34.1, -118.2),
    ("miami", 25.8, -80.2),
    ("toronto", 43.7, -79.4),
    ("madrid", 40.4, -3.7),
    ("barcelona", 41.4, 2.2),
    ("paris", 48.9, 2.3),
    ("london", 51.5, -0.1),
    ("rome", 41.9, 12.5),
    ("roma", 41.9, 12.5),
    ("berlin", 52.5, 13.4),
    ("lisbon", 38.7, -9.1),
    ("amsterdam", 52.4, 4.9),
    ("cairo", 30.1, 31.2),
    ("el cairo", 30.1, 31.2),
    ("sydney", -33.9, 151.2),
    ("tokyo", 35.7, 139.7),
    ("beijing", 39.9, 116.4),
    ("mumbai", 19.1, 72.9),
    ("delhi", 28.6, 77.2),
];

/// Try to geocode a place string. Returns (lat, lon) if found.
pub fn geocode(place: &str) -> Option<(f32, f32)> {
    let lower = place.to_lowercase();
    // Try whole string first
    for &(key, lat, lon) in PLACE_COORDS {
        if lower.contains(key) {
            return Some((lat, lon));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Map pin data
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MapPin {
    person_id: String,
    #[allow(dead_code)]
    name: String,
    lat: f32,
    lon: f32,
    kind: PinKind,
}

#[derive(Clone, Copy, PartialEq)]
enum PinKind {
    Birth,
    Death,
}

// ---------------------------------------------------------------------------
// Map view render
// ---------------------------------------------------------------------------

impl GpuiRoot {
    pub(crate) fn render_map_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let map_filter = self.map_filter;

        // Collect pins from map data cache
        let mut pins: Vec<MapPin> = Vec::new();
        for person in &self.map_people {
            let name = person
                .name
                .clone()
                .unwrap_or_else(|| person.person_id.clone());
            if map_filter != 2 {
                if let Some(place) = &person.birth_place {
                    if let Some((lat, lon)) = geocode(place) {
                        pins.push(MapPin {
                            person_id: person.person_id.clone(),
                            name: name.clone(),
                            lat,
                            lon,
                            kind: PinKind::Birth,
                        });
                    }
                }
            }
            if map_filter != 1 {
                if let Some(place) = &person.death_place {
                    if let Some((lat, lon)) = geocode(place) {
                        pins.push(MapPin {
                            person_id: person.person_id.clone(),
                            name: name.clone(),
                            lat,
                            lon,
                            kind: PinKind::Death,
                        });
                    }
                }
            }
        }

        let birth_count = pins.iter().filter(|p| p.kind == PinKind::Birth).count();
        let death_count = pins.iter().filter(|p| p.kind == PinKind::Death).count();
        let geocoded_count = pins.len();

        // Canvas dimensions (fixed — GPUI doesn't expose container size at render time)
        let canvas_w: f32 = 1100.0;
        let canvas_h: f32 = 550.0;

        // Build pin elements
        let pin_size = 8.0_f32;
        let pin_elements: Vec<_> = pins
            .iter()
            .enumerate()
            .map(|(pin_idx, pin)| {
                let x = project_x(pin.lon, canvas_w);
                let y = project_y(pin.lat, canvas_h);
                let pid = pin.person_id.clone();
                let (bg_color, border_color) = match pin.kind {
                    PinKind::Birth => (
                        theme.tokens.colors.status.info,
                        theme.tokens.colors.status.info,
                    ),
                    PinKind::Death => (
                        theme.tokens.colors.status.error,
                        theme.tokens.colors.status.error,
                    ),
                };
                div()
                    .id(("map_pin", pin_idx))
                    .absolute()
                    .left(px(x - pin_size * 0.5))
                    .top(px(y - pin_size * 0.5))
                    .w(px(pin_size))
                    .h(px(pin_size))
                    .rounded_full()
                    .bg(bg_color.opacity(0.75))
                    .border_1()
                    .border_color(border_color)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(ExplorerMsg::SelectPerson(pid.clone()), cx);
                        this.handle_message(UiMsg::NavigateTo(View::Explorer), cx);
                    }))
                    .into_any_element()
            })
            .collect();

        // Controls bar
        let filter_bar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(format!(
                        "{geocoded_count} pins  ·  {} {}",
                        birth_count, t.map_birth
                    ))
                    .child(format!("  ·  {} {}", death_count, t.map_death)),
            )
            .child(
                button(
                    theme,
                    t.map_filter_both,
                    if map_filter == 0 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    false,
                )
                .id("map_filter_both")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.map_filter = 0;
                    cx.notify();
                })),
            )
            .child(
                button(
                    theme,
                    t.map_filter_birth,
                    if map_filter == 1 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    false,
                )
                .id("map_filter_birth")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.map_filter = 1;
                    cx.notify();
                })),
            )
            .child(
                button(
                    theme,
                    t.map_filter_death,
                    if map_filter == 2 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    false,
                )
                .id("map_filter_death")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.map_filter = 2;
                    cx.notify();
                })),
            );

        // Legend
        let legend = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(8.0)).h(px(8.0)).rounded_full().bg(theme
                            .tokens
                            .colors
                            .status
                            .info),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.map_birth),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(8.0)).h(px(8.0)).rounded_full().bg(theme
                            .tokens
                            .colors
                            .status
                            .error),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.map_death),
                    ),
            );

        // Empty state
        let empty_overlay = if geocoded_count == 0 {
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.map_no_places),
                    ),
            )
        } else {
            None
        };

        // Map canvas — ocean background + pins
        let mut map_canvas = div()
            .id("map_canvas")
            .relative()
            .w(px(canvas_w))
            .h(px(canvas_h))
            .rounded(theme.corner(4.0))
            .overflow_hidden()
            .bg(gpui::rgb(0x1a3a5c)) // ocean blue
            // Latitude grid lines (approximate, rendered as thin horizontal divs)
            .child(
                // Equator line (~latitude 0)
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(project_y(0.0, canvas_h)))
                    .w(px(canvas_w))
                    .h(px(1.0))
                    .bg(gpui::rgb(0x2a4a6a)), // equator line
            )
            .child(
                // Tropic of Cancer (~23.5°N)
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(project_y(23.5, canvas_h)))
                    .w(px(canvas_w))
                    .h(px(1.0))
                    .bg(gpui::rgb(0x223d5a)), // tropic line
            )
            .child(
                // Tropic of Capricorn (~-23.5°)
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(project_y(-23.5, canvas_h)))
                    .w(px(canvas_w))
                    .h(px(1.0))
                    .bg(gpui::rgb(0x223d5a)), // tropic line
            );

        // Add all pins
        for pin_el in pin_elements {
            map_canvas = map_canvas.child(pin_el);
        }

        if let Some(empty) = empty_overlay {
            map_canvas = map_canvas.child(empty);
        }

        // Top-level layout
        div()
            .flex_grow()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(
                // Header bar
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.tokens.colors.border.muted)
                    .bg(theme.tokens.colors.bg.panel_muted)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.map_view_title),
                    )
                    .child(filter_bar),
            )
            .child(
                // Scrollable map area
                div()
                    .id("map_scroll_area")
                    .flex_1()
                    .overflow_scroll()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(map_canvas)
                    .child(legend),
            )
    }
}
