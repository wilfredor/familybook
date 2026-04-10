use gpui::{
    Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ScrollDelta, ScrollWheelEvent, SharedString, Window, div,
    prelude::*, px, svg,
};

use crate::gui::messages::{ExplorerMsg, UiMsg};
use crate::gui::theme::ThemeMode;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, View, i18n};

// ---------------------------------------------------------------------------
// World map layout
// ---------------------------------------------------------------------------
const MAP_ASPECT_RATIO: f32 = 2.0;
const MAP_HEADER_ESTIMATE_H: f32 = 76.0; // map header (~49px) + bottom bar (~24px)
const MAP_MIN_VIEW_W: f32 = 280.0;
const MAP_MIN_VIEW_H: f32 = 180.0;
// GPUI sprite atlas cap: 16384 device pixels per dimension.
// SVG raster = element_pixels * scale_factor * SMOOTH_SVG_SCALE_FACTOR(2).
// To stay below the limit: element_pixels ≤ 16000 / (scale_factor * 2).
// We compute per-frame from window.scale_factor().
const ATLAS_MAX_DP: f32 = 15000.0; // conservative margin below 16384

// Equirectangular projection bounds
const MAP_LAT_MIN: f32 = -90.0;
const MAP_LAT_MAX: f32 = 90.0;
const MAP_LON_MIN: f32 = -180.0;
const MAP_LON_MAX: f32 = 180.0;

fn project_x(lon: f32, w: f32) -> f32 {
    (lon - MAP_LON_MIN) / (MAP_LON_MAX - MAP_LON_MIN) * w
}

fn project_y(lat: f32, h: f32) -> f32 {
    (1.0 - (lat - MAP_LAT_MIN) / (MAP_LAT_MAX - MAP_LAT_MIN)) * h
}

fn map_viewport_size(window: &Window) -> (f32, f32) {
    let vp = window.viewport_size();
    let viewport_w = f32::from(vp.width).max(MAP_MIN_VIEW_W);
    let viewport_h = (f32::from(vp.height) - MAP_HEADER_ESTIMATE_H).max(MAP_MIN_VIEW_H);
    (viewport_w, viewport_h)
}

/// Maximum SVG element width (in logical pixels) that fits within the GPUI sprite
/// atlas for the current display's scale factor.  Above this the atlas allocation
/// silently fails and the SVG is not drawn at all.
fn max_svg_logical_w(window: &Window) -> f32 {
    let sf = window.scale_factor().max(1.0);
    // DevicePixels = logical_px * sf * SMOOTH(2)
    (ATLAS_MAX_DP / (sf * 2.0)).floor()
}

fn map_base_size(window: &Window) -> (f32, f32) {
    let (viewport_w, viewport_h) = map_viewport_size(window);
    let base_w = viewport_w.min(viewport_h * MAP_ASPECT_RATIO);
    (base_w, base_w / MAP_ASPECT_RATIO)
}

fn clamp_pan_axis(pan: f32, content: f32, viewport: f32) -> f32 {
    if content <= viewport {
        ((viewport - content) * 0.5).round()
    } else {
        pan.clamp(viewport - content, 0.0)
    }
}

// ---------------------------------------------------------------------------
// Static geocoding table
// ---------------------------------------------------------------------------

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
    ("estados unidos", 39.0, -95.0),
    ("canada", 56.0, -96.0),
    // Europe
    ("spain", 40.0, -3.7),
    ("espana", 40.0, -3.7),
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
    ("hungary", 47.0, 19.5),
    ("romania", 46.0, 25.0),
    ("greece", 39.0, 22.0),
    ("turkey", 39.0, 35.0),
    ("croatia", 45.0, 16.0),
    ("serbia", 44.0, 21.0),
    // Middle East & Africa
    ("israel", 31.5, 34.8),
    ("saudi arabia", 24.0, 45.0),
    ("egypt", 26.0, 30.0),
    ("morocco", 32.0, -5.0),
    ("marruecos", 32.0, -5.0),
    ("nigeria", 9.0, 8.0),
    ("south africa", -29.0, 25.0),
    ("kenya", 1.0, 38.0),
    ("ethiopia", 9.0, 40.0),
    // Asia & Oceania
    ("china", 35.0, 105.0),
    ("japan", 36.0, 138.0),
    ("india", 20.0, 78.0),
    ("indonesia", -5.0, 120.0),
    ("australia", -25.0, 133.0),
    ("new zealand", -42.0, 173.0),
    // Venezuelan states
    ("distrito capital", 10.5, -66.9),
    ("distrito federal", 10.5, -66.9),
    ("nueva esparta", 11.0, -63.9),
    ("falcon", 11.5, -69.8),
    ("falcón", 11.5, -69.8),
    ("miranda", 10.2, -66.4),
    ("carabobo", 10.1, -68.0),
    ("aragua", 10.1, -67.6),
    ("lara", 10.1, -69.3),
    ("zulia", 10.5, -71.7),
    ("bolivar", 7.5, -63.0),
    ("bolívar", 7.5, -63.0),
    ("sucre", 10.5, -63.0),
    ("anzoategui", 8.5, -64.5),
    ("anzoátegui", 8.5, -64.5),
    ("monagas", 9.3, -63.0),
    ("guarico", 8.8, -66.2),
    ("guárico", 8.8, -66.2),
    ("merida", 8.5, -71.1),
    ("mérida", 8.5, -71.1),
    ("tachira", 7.9, -72.2),
    ("táchira", 7.9, -72.2),
    ("barinas", 8.5, -70.2),
    ("apure", 7.0, -68.5),
    ("portuguesa", 9.0, -69.2),
    ("trujillo", 9.4, -70.4),
    ("yaracuy", 10.3, -68.8),
    ("cojedes", 9.4, -68.4),
    ("delta amacuro", 8.9, -61.2),
    ("amazonas", 3.5, -66.0),
    ("vargas", 10.6, -67.0),
    // Venezuelan cities
    ("caracas", 10.5, -66.9),
    ("maracaibo", 10.6, -71.6),
    ("valencia", 10.2, -68.0),
    ("barquisimeto", 10.1, -69.3),
    ("maracay", 10.2, -67.6),
    ("barcelona", 10.1, -64.7),
    ("maturin", 9.7, -63.2),
    ("maturín", 9.7, -63.2),
    ("ciudad bolivar", 8.1, -63.5),
    ("ciudad bolívar", 8.1, -63.5),
    ("cuidad bolivar", 8.1, -63.5),
    ("cumana", 10.5, -64.2),
    ("cumaná", 10.5, -64.2),
    ("los teques", 10.3, -67.0),
    ("guacara", 10.2, -67.9),
    ("guarenas", 10.5, -66.5),
    ("guatire", 10.5, -66.5),
    ("la victoria", 10.2, -67.3),
    ("porlamar", 10.9, -63.8),
    ("juangriego", 11.1, -63.9),
    ("san juan bautista", 11.0, -63.8),
    ("punto fijo", 11.7, -70.2),
    ("coro", 11.4, -69.7),
    ("upata", 8.0, -62.4),
    ("la guaira", 10.6, -66.9),
    ("carupano", 10.7, -63.3),
    ("carúpano", 10.7, -63.3),
    ("churuguara", 10.9, -69.5),
    ("cabimas", 10.4, -71.5),
    ("puerto cumarebo", 11.5, -69.4),
    ("punta cardon", 11.6, -70.2),
    ("punta cardón", 11.6, -70.2),
    ("la chapa", 11.3, -69.5),
    ("turmero", 10.2, -67.5),
    ("valle de la pascua", 9.2, -66.0),
    ("paraguana", 11.7, -70.1),
    ("paraguaná", 11.7, -70.1),
    ("san juan", 10.5, -66.9),
    ("libertador", 10.5, -66.9),
    // World cities
    ("bogotá", 4.7, -74.1),
    ("bogota", 4.7, -74.1),
    ("lima", -12.0, -77.0),
    ("santiago", -33.5, -70.7),
    ("buenos aires", -34.6, -58.4),
    ("sao paulo", -23.5, -46.6),
    ("são paulo", -23.5, -46.6),
    ("rio de janeiro", -22.9, -43.2),
    ("mexico city", 19.4, -99.1),
    ("ciudad de mexico", 19.4, -99.1),
    ("ciudad de méxico", 19.4, -99.1),
    ("new york", 40.7, -74.0),
    ("nueva york", 40.7, -74.0),
    ("los angeles", 34.1, -118.2),
    ("miami", 25.8, -80.2),
    ("toronto", 43.7, -79.4),
    ("madrid", 40.4, -3.7),
    ("paris", 48.9, 2.3),
    ("london", 51.5, -0.1),
    ("rome", 41.9, 12.5),
    ("roma", 41.9, 12.5),
    ("berlin", 52.5, 13.4),
    ("lisbon", 38.7, -9.1),
    ("amsterdam", 52.4, 4.9),
    ("cairo", 30.1, 31.2),
    ("sydney", -33.9, 151.2),
    ("tokyo", 35.7, 139.7),
    ("zaragoza", 41.6, -0.9),
];

fn normalize_ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

const AMBIGUOUS_FALLBACK_SEGMENTS: &[&str] = &[
    "libertador",
    "margarita",
    "san juan",
];

fn static_coords_for_segment(segment: &str) -> Option<(f32, f32)> {
    for &(key, lat, lon) in PLACE_COORDS {
        if normalize_ascii(key) == segment {
            return Some((lat, lon));
        }
    }
    None
}

pub fn geocode(place: &str) -> Option<(f32, f32)> {
    let segments = familybook::db::place_geocache::normalized_segments(place);
    if segments.is_empty() {
        return None;
    }

    let last_idx = segments.len().saturating_sub(1);
    for (idx, segment) in segments.iter().enumerate() {
        if segment.len() < 3 {
            continue;
        }
        if segments.len() > 1 && idx == last_idx {
            continue;
        }
        if AMBIGUOUS_FALLBACK_SEGMENTS.contains(&segment.as_str()) {
            continue;
        }
        if let Some(coords) = static_coords_for_segment(segment) {
            return Some(coords);
        }
    }

    if segments.len() == 1 {
        let lower = place.to_lowercase();
        let normalized = normalize_ascii(&lower);
        for check in [lower.as_str(), normalized.as_str()] {
            for &(key, lat, lon) in PLACE_COORDS {
                if check.contains(key) {
                    return Some((lat, lon));
                }
            }
        }
    }

    None
}

fn resolve_coords(
    place: &str,
    geocache: &std::collections::HashMap<String, (f32, f32)>,
) -> Option<(f32, f32)> {
    for key in familybook::db::place_geocache::lookup_keys(place) {
        if let Some(&coords) = geocache.get(&key) {
            return Some(coords);
        }
    }
    geocode(place)
}

/// Public wrapper used by map_ops to build the pin cache.
pub(crate) fn resolve_coords_pub(
    place: &str,
    geocache: &std::collections::HashMap<String, (f32, f32)>,
) -> Option<(f32, f32)> {
    resolve_coords(place, geocache)
}

#[cfg(test)]
mod tests {
    use super::geocode;

    #[test]
    fn fallback_prefers_specific_segment_over_country_center() {
        assert_eq!(
            geocode("Sao Joao de Meriti, Rio de Janeiro, Brazil"),
            Some((-22.9, -43.2))
        );
    }

    #[test]
    fn fallback_does_not_use_country_for_multi_segment_unknown_places() {
        assert_eq!(geocode("Lugar Inventado, Brazil"), None);
    }

    #[test]
    fn fallback_keeps_country_when_country_is_the_only_place() {
        assert_eq!(geocode("Brazil"), Some((-10.0, -55.0)));
    }
}

// ---------------------------------------------------------------------------
// Pin data
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MapPin {
    person_id: String,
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
// Zoom/pan helpers
// ---------------------------------------------------------------------------

const ZOOM_MIN: f32 = 1.0;
const ZOOM_MAX: f32 = 8.0;

// ---------------------------------------------------------------------------
// Map view render
// ---------------------------------------------------------------------------

impl GpuiRoot {
    pub(crate) fn render_map_view(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = i18n::t(self.lang);
        let map_filter = self.map_filter;
        let zoom = self.map_zoom;

        // Extract everything we need from theme before any mutable borrows.
        let current_mode = self.theme.mode;
        let (fill_rgb, border_rgb, ocean_color) = match current_mode {
            ThemeMode::Dark => (
                (0x2eu8, 0x3au8, 0x2eu8),
                (0x4au8, 0x60u8, 0x48u8),
                gpui::rgb(0x1a2330),
            ),
            ThemeMode::Win95 => (
                (0xc8u8, 0xc8u8, 0xb4u8),
                (0x70u8, 0x6eu8, 0x5eu8),
                gpui::rgb(0xc8dce8),
            ),
            ThemeMode::Light => (
                (0xcbu8, 0xc8u8, 0xb0u8),
                (0x8au8, 0x7eu8, 0x68u8),
                gpui::rgb(0xa8cad8),
            ),
        };

        // Use the pre-computed pin cache (rebuilt only when data changes, not per-frame).
        let pins: Vec<MapPin> = self.map_pins_all.iter()
            .filter(|(_, _, _, is_birth)| match map_filter {
                1 => *is_birth,
                2 => !is_birth,
                _ => true,
            })
            .map(|(pid, lat, lon, is_birth)| MapPin {
                person_id: pid.clone(),
                lat: *lat,
                lon: *lon,
                kind: if *is_birth { PinKind::Birth } else { PinKind::Death },
            })
            .collect();

        let birth_count = pins.iter().filter(|p| p.kind == PinKind::Birth).count();
        let death_count = pins.iter().filter(|p| p.kind == PinKind::Death).count();
        let geocoded_count = pins.len();
        let geocoding_running = self.map_geocoding_running;
        let geocoding_total = self.map_geocoding_total;
        let geocoding_done = self.map_geocoding_done;

        // Scaled map dimensions
        let (base_w, base_h) = map_base_size(window);
        let (viewport_w, viewport_h) = map_viewport_size(window);
        let map_w = base_w * zoom;
        let map_h = base_h * zoom;
        let pan_x = clamp_pan_axis(self.map_pan_x, map_w, viewport_w);
        let pan_y = clamp_pan_axis(self.map_pan_y, map_h, viewport_h);

        // Adaptive scale: device pixels per SVG unit needed at current zoom level.
        // SVG viewBox is 360 units wide. Cap at 24 (8640 px) to avoid OOM.
        let sf = window.scale_factor();
        let target_scale = ((map_w * sf / 360.0).ceil() as u32).max(8).min(24);

        // Ensure pre-rasterized image exists (no-op if theme + scale already adequate).
        self.ensure_map_image(fill_rgb, border_rgb, current_mode, target_scale, cx);
        let world_image = self.map_world_image.clone()
            .filter(|_| self.map_world_image_theme == Some(current_mode));

        let theme = &self.theme;

        // Pin elements — project onto map_w × map_h (actual display size, always correct).
        let pin_size = (8.0_f32 + zoom * 1.5).min(16.0);
        let pin_elements: Vec<_> = pins
            .iter()
            .enumerate()
            .map(|(pin_idx, pin)| {
                let x = project_x(pin.lon, map_w);
                let y = project_y(pin.lat, map_h);
                let pid_click = pin.person_id.clone();
                let pid_enter = pin.person_id.clone();
                let pid_leave = pin.person_id.clone();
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
                    .bg(bg_color.opacity(0.85))
                    .border_1()
                    .border_color(border_color)
                    .shadow_sm()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(ExplorerMsg::SelectPerson(pid_click.clone()), cx);
                        this.handle_message(UiMsg::NavigateTo(View::Explorer), cx);
                    }))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.map_hovered_person_id = Some(pid_enter.clone());
                        } else if this.map_hovered_person_id.as_deref() == Some(pid_leave.as_str()) {
                            this.map_hovered_person_id = None;
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        // Map world div: pre-rasterized img (GPU scaling, zero CPU on zoom) or SVG fallback
        let mut world_div = div()
            .id("map_world")
            .relative()
            .w(px(map_w))
            .h(px(map_h))
            .flex_shrink_0();

        if let Some(world_img) = world_image {
            world_div = world_div.child(
                gpui::img(gpui::ImageSource::Render(world_img))
                    .absolute()
                    .left(px(0.0))
                    .top(px(0.0))
                    .w(px(map_w))
                    .h(px(map_h)),
            );
        } else {
            // Fallback while image is generating: use SVG elements.
            let svg_max_w = max_svg_logical_w(window);
            let svg_w = map_w.min(svg_max_w);
            let svg_h = svg_w / MAP_ASPECT_RATIO;
            let fill_color = gpui::Rgba { r: fill_rgb.0 as f32 / 255.0, g: fill_rgb.1 as f32 / 255.0, b: fill_rgb.2 as f32 / 255.0, a: 1.0 };
            let border_color = gpui::Rgba { r: border_rgb.0 as f32 / 255.0, g: border_rgb.1 as f32 / 255.0, b: border_rgb.2 as f32 / 255.0, a: 1.0 };
            world_div = world_div
                .child(
                    svg()
                        .path(SharedString::from("app/worldmap-fill.svg"))
                        .text_color(fill_color)
                        .absolute().left(px(0.0)).top(px(0.0))
                        .w(px(svg_w)).h(px(svg_h)).flex_shrink_0(),
                )
                .child(
                    svg()
                        .path(SharedString::from("app/worldmap-borders.svg"))
                        .text_color(border_color)
                        .absolute().left(px(0.0)).top(px(0.0))
                        .w(px(svg_w)).h(px(svg_h)).flex_shrink_0(),
                );
        }
        for pin_el in pin_elements {
            world_div = world_div.child(pin_el);
        }

        // Hover info card
        let hovered_person_id = &self.map_hovered_person_id;
        let hover_card = hovered_person_id.as_ref().and_then(|pid| {
            self.map_people.iter().find(|p| p.person_id == *pid)
        }).map(|person| {
            let name = person.name.clone().unwrap_or_else(|| person.person_id.clone());
            let mut card = div()
                .id("map_hover_card")
                .absolute()
                .top(px(12.0))
                .left(px(12.0))
                .w(px(320.0))
                .max_w(px(360.0))
                .rounded_md()
                .bg(theme.tokens.colors.bg.panel.opacity(0.95))
                .border_1()
                .border_color(theme.tokens.colors.border.muted)
                .shadow_lg()
                .p_3()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .text_color(theme.tokens.colors.text.primary)
                        .child(name),
                );
            if let Some(bp) = &person.birth_place {
                card = card.child(
                    div()
                        .flex().items_start().gap_1()
                        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(theme.tokens.colors.status.info).flex_shrink_0())
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_xs()
                                .line_height(px(14.0))
                                .whitespace_normal()
                                .line_clamp(3)
                                .text_color(theme.tokens.colors.text.muted)
                                .child(bp.clone()),
                        ),
                );
            }
            if let Some(dp) = &person.death_place {
                card = card.child(
                    div()
                        .flex().items_start().gap_1()
                        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(theme.tokens.colors.status.error).flex_shrink_0())
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_xs()
                                .line_height(px(14.0))
                                .whitespace_normal()
                                .line_clamp(3)
                                .text_color(theme.tokens.colors.text.muted)
                                .child(dp.clone()),
                        ),
                );
            }
            card.into_any_element()
        });

        // Map viewport (scrollable, captures scroll+drag)
        let map_scroll_handle = self.map_scroll_handle.clone();
        let mut map_viewport = div()
            .id("map_viewport")
            .size_full()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .overflow_hidden()
            .cursor_pointer()
            .bg(ocean_color)
            .relative()
            .track_scroll(&map_scroll_handle)
            .child(
                div()
                    .id("map_pan_layer")
                    .absolute()
                    .left(px(pan_x))
                    .top(px(pan_y))
                    .w(px(map_w))
                    .h(px(map_h))
                    .child(world_div),
            )
            .on_scroll_wheel(cx.listener(Self::on_map_scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_map_mouse_down))
            .on_mouse_move(cx.listener(Self::on_map_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_map_mouse_up));
        if let Some(card) = hover_card {
            map_viewport = map_viewport.child(card);
        }

        // ── Filter bar ───────────────────────────────────────────────────────
        let filter_bar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(format!("{geocoded_count} pins · {birth_count} nac · {death_count} def")),
            )
            .child(
                button(theme, t.map_filter_both,
                    if map_filter == 0 { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                    ControlSize::Xs, false)
                    .id("map_filter_both")
                    .on_click(cx.listener(|this, _, _, cx| { this.map_filter = 0; cx.notify(); })),
            )
            .child(
                button(theme, t.map_filter_birth,
                    if map_filter == 1 { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                    ControlSize::Xs, false)
                    .id("map_filter_birth")
                    .on_click(cx.listener(|this, _, _, cx| { this.map_filter = 1; cx.notify(); })),
            )
            .child(
                button(theme, t.map_filter_death,
                    if map_filter == 2 { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                    ControlSize::Xs, false)
                    .id("map_filter_death")
                    .on_click(cx.listener(|this, _, _, cx| { this.map_filter = 2; cx.notify(); })),
            );

        // ── Zoom controls ────────────────────────────────────────────────────
        let zoom_controls = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                button(theme, "−", ButtonVariant::Ghost, ControlSize::Xs, false)
                    .id("map_zoom_out")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let b = this.map_scroll_handle.bounds();
                        let cx_f = f32::from(b.size.width) * 0.5;
                        let cy_f = f32::from(b.size.height) * 0.5;
                        let old_zoom = this.map_zoom;
                        this.map_zoom = (old_zoom / 1.3).max(ZOOM_MIN);
                        let scale = this.map_zoom / old_zoom;
                        this.map_pan_x = cx_f - (cx_f - this.map_pan_x) * scale;
                        this.map_pan_y = cy_f - (cy_f - this.map_pan_y) * scale;
                        this.clamp_pan(window);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .w(px(40.0))
                    .flex()
                    .justify_center()
                    .child(format!("{:.0}%", zoom * 100.0)),
            )
            .child(
                button(theme, "+", ButtonVariant::Ghost, ControlSize::Xs, false)
                    .id("map_zoom_in")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let b = this.map_scroll_handle.bounds();
                        let cx_f = f32::from(b.size.width) * 0.5;
                        let cy_f = f32::from(b.size.height) * 0.5;
                        let old_zoom = this.map_zoom;
                        this.map_zoom = (old_zoom * 1.3).min(ZOOM_MAX);
                        let scale = this.map_zoom / old_zoom;
                        this.map_pan_x = cx_f - (cx_f - this.map_pan_x) * scale;
                        this.map_pan_y = cy_f - (cy_f - this.map_pan_y) * scale;
                        this.clamp_pan(window);
                        cx.notify();
                    })),
            )
            .child(
                button(theme, "↺", ButtonVariant::Ghost, ControlSize::Xs, false)
                    .id("map_zoom_reset")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.map_zoom = 1.0;
                        this.map_pan_x = 0.0;
                        this.map_pan_y = 0.0;
                        this.clamp_pan(window);
                        cx.notify();
                    })),
            );

        // ── Progress bar ─────────────────────────────────────────────────────
        let progress_bar = if geocoding_running || (geocoding_total > 0 && geocoding_done < geocoding_total) {
            let frac = if geocoding_total > 0 {
                (geocoding_done as f32 / geocoding_total as f32).clamp(0.0, 1.0)
            } else { 0.0 };
            let bar_w = 180.0_f32;
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!("Geocodificando {geocoding_done}/{geocoding_total}…")),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(bar_w))
                            .h(px(4.0))
                            .rounded_full()
                            .bg(theme.tokens.colors.border.muted)
                            .child(
                                div()
                                    .absolute()
                                    .left(px(0.0))
                                    .top(px(0.0))
                                    .h(px(4.0))
                                    .w(px(bar_w * frac))
                                    .rounded_full()
                                    .bg(theme.tokens.colors.status.info),
                            ),
                    ),
            )
        } else {
            None
        };

        // ── Legend ───────────────────────────────────────────────────────────
        let legend = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_1()
            .child(
                div()
                    .flex().items_center().gap_1()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(theme.tokens.colors.status.info))
                    .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child(t.map_birth)),
            )
            .child(
                div()
                    .flex().items_center().gap_1()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(theme.tokens.colors.status.error))
                    .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child(t.map_death)),
            );

        // ── Header ───────────────────────────────────────────────────────────
        let mut header = div()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.tokens.colors.border.muted)
            .bg(theme.tokens.colors.bg.panel_muted)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex().items_center().gap_4()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child(t.map_view_title),
                            )
                            .child(legend),
                    )
                    .child(
                        div().flex().items_center().gap_3()
                            .child(filter_bar)
                            .child(zoom_controls),
                    ),
            );
        if let Some(bar) = progress_bar {
            header = header.child(bar);
        }

        // ── Status overlay (shown as overlay on top of map, only when truly no data) ─
        let status_overlay = if !self.map_people_loaded {
            Some("Cargando…")
        } else if geocoded_count == 0 && geocoding_running {
            Some("Geocodificando…")
        } else if geocoded_count == 0 && !geocoding_running {
            Some(t.map_no_places)
        } else {
            None
        };

        // Add status overlay inside the map viewport if needed
        if let Some(msg) = status_overlay {
            map_viewport = map_viewport.child(
                div()
                    .id("map_status_overlay")
                    .absolute()
                    .bottom(px(12.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(gpui::rgba(0x0d2137dd))
                            .text_sm()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(msg),
                    ),
            );
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    .relative()
                    .child(map_viewport),
            )
    }

    pub(crate) fn on_map_scroll(
        &mut self,
        ev: &ScrollWheelEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let delta = ev.delta.pixel_delta(px(20.0));
        let dy = f32::from(delta.y);
        let dx = f32::from(delta.x);

        if dx.abs() <= f32::EPSILON && dy.abs() <= f32::EPSILON {
            return;
        }

        let force_zoom = ev.modifiers.control || ev.modifiers.platform;
        // Trackpad sends ScrollDelta::Pixels; mouse wheel sends ScrollDelta::Lines.
        let is_precise = matches!(ev.delta, ScrollDelta::Pixels(_));

        // Resolve cursor position in viewport-local space using the tracked bounds.
        let viewport_bounds = self.map_scroll_handle.bounds();
        let local_cursor = ev.position - viewport_bounds.origin;
        let cursor_x = f32::from(local_cursor.x);
        let cursor_y = f32::from(local_cursor.y);

        // Zoom threshold: require clearly vertical scroll to avoid zooming during diagonal panning.
        let zoom_threshold = if is_precise { 1.5 } else { 1.2 };
        let mostly_vertical = dy.abs() > dx.abs() * zoom_threshold;

        if force_zoom || mostly_vertical {
            let old_zoom = self.map_zoom;
            // Use higher per-event sensitivity for precise (trackpad) input since
            // trackpad events arrive with small pixel deltas.
            let sensitivity = if is_precise { 0.06 } else { 0.04 };
            let factor = (1.0 - dy * sensitivity).clamp(0.70, 1.45);
            self.map_zoom = (old_zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
            let scale = self.map_zoom / old_zoom;
            // Zoom towards cursor so map content stays under the pointer.
            self.map_pan_x = cursor_x - (cursor_x - self.map_pan_x) * scale;
            self.map_pan_y = cursor_y - (cursor_y - self.map_pan_y) * scale;
        } else {
            self.map_pan_x -= dx;
            self.map_pan_y -= dy;
        }

        self.clamp_pan(window);
        window.prevent_default();
        cx.notify();
    }

    pub(crate) fn on_map_mouse_down(
        &mut self,
        ev: &MouseDownEvent,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.map_drag_last = Some(ev.position);
        cx.notify();
    }

    pub(crate) fn on_map_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(last) = self.map_drag_last {
            let dx = f32::from(ev.position.x - last.x);
            let dy = f32::from(ev.position.y - last.y);
            self.map_pan_x += dx;
            self.map_pan_y += dy;
            self.clamp_pan(window);
            self.map_drag_last = Some(ev.position);
            cx.notify();
        }
    }

    pub(crate) fn on_map_mouse_up(
        &mut self,
        _ev: &MouseUpEvent,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.map_drag_last = None;
        cx.notify();
    }

    pub(crate) fn clamp_pan(&mut self, window: &Window) {
        let (base_w, base_h) = map_base_size(window);
        let (viewport_w, viewport_h) = map_viewport_size(window);
        let map_w = base_w * self.map_zoom;
        let map_h = base_h * self.map_zoom;
        self.map_pan_x = clamp_pan_axis(self.map_pan_x, map_w, viewport_w);
        self.map_pan_y = clamp_pan_axis(self.map_pan_y, map_h, viewport_h);
    }
}
