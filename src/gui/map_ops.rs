use super::messages::AppMessage;
use super::views::map as map_view;
use super::*;
use anyhow::Context as _;
use familybook::sync::geocoding;

/// Rasterize worldmap-fill.svg + worldmap-borders.svg at the given scale factor
/// (e.g., scale=8 → 2880×1440px, scale=16 → 5760×2880px) and composite with theme colors.
/// Called once per (theme, scale) on a background thread — zoom uses GPU scaling until ready.
fn rasterize_world_map(
    fill: (u8, u8, u8),
    border: (u8, u8, u8),
    scale: u32,
) -> anyhow::Result<std::sync::Arc<gpui::RenderImage>> {
    const FILL_SVG: &[u8] = include_bytes!("../../assets/worldmap-fill.svg");
    const BORDER_SVG: &[u8] = include_bytes!("../../assets/worldmap-borders.svg");
    let scale_f = scale as f32;

    let opts = resvg::usvg::Options::default();

    let fill_tree = resvg::usvg::Tree::from_data(FILL_SVG, &opts)
        .map_err(|e| anyhow::anyhow!("fill SVG parse: {e}"))?;
    let bw = (fill_tree.size().width() * scale_f) as u32;
    let bh = (fill_tree.size().height() * scale_f) as u32;
    let xf = resvg::tiny_skia::Transform::from_scale(scale_f, scale_f);
    let mut fill_pm = resvg::tiny_skia::Pixmap::new(bw, bh)
        .ok_or_else(|| anyhow::anyhow!("fill pixmap alloc"))?;
    resvg::render(&fill_tree, xf, &mut fill_pm.as_mut());

    let border_tree = resvg::usvg::Tree::from_data(BORDER_SVG, &opts)
        .map_err(|e| anyhow::anyhow!("border SVG parse: {e}"))?;
    let mut border_pm = resvg::tiny_skia::Pixmap::new(bw, bh)
        .ok_or_else(|| anyhow::anyhow!("border pixmap alloc"))?;
    resvg::render(&border_tree, xf, &mut border_pm.as_mut());

    let fill_data = fill_pm.data();
    let border_data = border_pm.data();
    let (fr, fg, fb) = fill;
    let (br, bg, bb) = border;

    // Composite: border on top of fill, ocean = transparent.
    let n = (bw * bh) as usize;
    let mut rgba = vec![0u8; n * 4];
    for i in 0..n {
        let fa = fill_data[i * 4 + 3];
        let ba = border_data[i * 4 + 3];
        let (r, g, b, a) = if ba > 0 {
            (br, bg, bb, ba)
        } else if fa > 0 {
            (fr, fg, fb, fa)
        } else {
            (0, 0, 0, 0)
        };
        rgba[i * 4]     = r;
        rgba[i * 4 + 1] = g;
        rgba[i * 4 + 2] = b;
        rgba[i * 4 + 3] = a;
    }

    let buf = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(bw, bh, rgba)
        .ok_or_else(|| anyhow::anyhow!("image buffer mismatch"))?;
    let frame = image::Frame::new(buf);
    Ok(std::sync::Arc::new(gpui::RenderImage::new(
        smallvec::smallvec![frame],
    )))
}

#[derive(Debug, Clone)]
struct PendingPlace {
    cache_key: String,
    query_text: String,
    count: usize,
}

impl GpuiRoot {
    pub(crate) fn load_map_people_if_needed(&mut self, cx: &mut Context<Self>) {
        if !self.map_people_loaded {
            self.load_map_people(cx);
        }
    }

    /// Called once during startup to pre-rasterize the world map in background.
    /// By the time user navigates to the map, the image is already ready.
    pub(crate) fn warmup_map_image(&mut self, cx: &mut Context<Self>) {
        let mode = self.theme.mode;
        let (fill, border) = match mode {
            crate::gui::theme::ThemeMode::Dark  => ((0x2eu8, 0x3au8, 0x2eu8), (0x4au8, 0x60u8, 0x48u8)),
            crate::gui::theme::ThemeMode::Win95 => ((0xc8u8, 0xc8u8, 0xb4u8), (0x70u8, 0x6eu8, 0x5eu8)),
            crate::gui::theme::ThemeMode::Light => ((0xcbu8, 0xc8u8, 0xb0u8), (0x8au8, 0x7eu8, 0x68u8)),
        };
        self.ensure_map_image(fill, border, mode, 8, cx);
    }

    /// Ensure a pre-rasterized world map image exists at sufficient resolution for the
    /// current zoom level. Re-rasterizes in the background whenever the target scale
    /// exceeds the current image scale (i.e., the user has zoomed in further).
    pub(crate) fn ensure_map_image(
        &mut self,
        fill: (u8, u8, u8),
        border: (u8, u8, u8),
        theme_mode: crate::gui::theme::ThemeMode,
        target_scale: u32,
        cx: &mut Context<Self>,
    ) {
        if self.map_world_image_loading {
            return;
        }
        let theme_changed = self.map_world_image_theme.as_ref() != Some(&theme_mode);
        let needs_higher_res = target_scale > self.map_world_image_scale;
        if !theme_changed && !needs_higher_res {
            return;
        }
        self.map_world_image_loading = true;
        let scale = target_scale;

        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            rasterize_world_map(fill, border, scale)
                        })
                        .await;

                    let _ = this.update(&mut cx, |this, cx| match result {
                        Ok(img) => {
                            this.map_world_image = Some(img);
                            this.map_world_image_theme = Some(theme_mode);
                            this.map_world_image_scale = scale;
                            this.map_world_image_loading = false;
                            cx.notify();
                        }
                        Err(e) => {
                            log::warn!("map image generation failed: {e:#}");
                            this.map_world_image_loading = false;
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();
    }

    /// Rebuild the cached pin list from `map_people` + `map_geocache`.
    /// Call whenever either changes so rendering never recomputes coordinates.
    pub(crate) fn rebuild_map_pins(&mut self) {
        self.map_pins_all.clear();
        for person in &self.map_people {
            if let Some(place) = &person.birth_place {
                if let Some((lat, lon)) = map_view::resolve_coords_pub(place, &self.map_geocache) {
                    self.map_pins_all
                        .push((person.person_id.clone(), lat, lon, true));
                }
            }
            if let Some(place) = &person.death_place {
                if let Some((lat, lon)) = map_view::resolve_coords_pub(place, &self.map_geocache) {
                    self.map_pins_all
                        .push((person.person_id.clone(), lat, lon, false));
                }
            }
        }
    }

    fn start_map_geocoding(&mut self, pending: Vec<PendingPlace>, cx: &mut Context<Self>) {
        if pending.is_empty() {
            self.map_geocoding_total = 0;
            self.map_geocoding_done = 0;
            self.map_geocoding_running = false;
            cx.notify();
            return;
        }

        self.map_geocoding_total = pending.len();
        self.map_geocoding_done = 0;
        self.map_geocoding_running = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let client = match geocoding::build_client() {
                        Ok(c) => c,
                        Err(e) => {
                            log::warn!("map geocoding: build client failed: {e:#}");
                            let _ = this.update(&mut cx, |this, cx| {
                                this.map_geocoding_running = false;
                                cx.notify();
                            });
                            return;
                        }
                    };

                    for place in pending {
                        if this.upgrade().is_none() {
                            break;
                        }

                        let cache_key = place.cache_key.clone();
                        let query_text = place.query_text.clone();
                        let db_path_clone = db_path.clone();
                        let client_clone = client.clone();

                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                geocoding::query_nominatim(&client_clone, &query_text)
                                    .map(|r| (r, cache_key, query_text, db_path_clone))
                            })
                            .await;

                        match result {
                            Ok((Some((lat, lon)), cache_key, query_text, db)) => {
                                if let Ok(conn) = db::open_connection(&db) {
                                    let _ = familybook::db::place_geocache::upsert_found(
                                        &conn, &query_text, lat, lon,
                                    );
                                }
                                let _ = this.update(&mut cx, |this, cx| {
                                    this.handle_message(
                                        AppMessage::MapPlaceGeocoded(
                                            cache_key,
                                            lat as f32,
                                            lon as f32,
                                        ),
                                        cx,
                                    );
                                });
                            }
                            Ok((None, _, query_text, db)) => {
                                if let Ok(conn) = db::open_connection(&db) {
                                    let _ = familybook::db::place_geocache::upsert_not_found(
                                        &conn, &query_text,
                                    );
                                }
                                let _ = this.update(&mut cx, |this, cx| {
                                    this.map_geocoding_done += 1;
                                    cx.notify();
                                });
                            }
                            Err(e) => {
                                log::warn!("map geocoding: error for '{}': {e:#}", place.query_text);
                                let _ = this.update(&mut cx, |this, cx| {
                                    this.map_geocoding_done += 1;
                                    cx.notify();
                                });
                            }
                        }
                    }

                    let _ = this.update(&mut cx, |this, cx| {
                        this.handle_message(AppMessage::MapGeocodingFinished, cx);
                    });
                }
            },
        )
        .detach();
    }

    /// Load people + existing geocache from DB on a background thread, then
    /// rebuild the pin cache and kick off async geocoding. Non-blocking.
    pub(crate) fn load_map_people(&mut self, cx: &mut Context<Self>) {
        if self.map_geocoding_running {
            self.map_geocoding_refresh_pending = true;
            return;
        }

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .context("open db for map")?;
                        let people =
                            familybook::db::people::list_people_for_map(&conn)
                                .context("list_people_for_map")?;
                        let geocache =
                            familybook::db::place_geocache::load_all(&conn)
                                .context("load geocache")?;
                        let cached_keys =
                            familybook::db::place_geocache::load_cached_keys(&conn)
                                .context("load cached keys")?;
                        Ok::<_, anyhow::Error>((people, geocache, cached_keys))
                    })
                    .await;

                let _ = this.update(&mut cx, |this, cx| {
                    match result {
                        Ok((people, geocache, cached_keys)) => {
                            this.map_people = people;
                            this.map_geocache = geocache;
                            this.map_people_loaded = true;
                            this.rebuild_map_pins();

                            // Compute pending geocoding places
                            let pending = this.compute_pending_places(&cached_keys);
                            this.map_geocoding_refresh_pending = false;
                            this.start_map_geocoding(pending, cx);
                        }
                        Err(e) => {
                            log::warn!("load_map_people: {e:#}");
                            cx.notify();
                        }
                    }
                });
            }},
        )
        .detach();
    }

    fn compute_pending_places(
        &self,
        cached_keys: &std::collections::HashSet<String>,
    ) -> Vec<PendingPlace> {
        let mut pending_by_key = std::collections::HashMap::<String, PendingPlace>::new();
        for place in self.map_people.iter().flat_map(|p| {
            [p.birth_place.clone(), p.death_place.clone()]
                .into_iter()
                .flatten()
        }) {
            if place.trim().is_empty() {
                continue;
            }
            let lookup_keys = familybook::db::place_geocache::lookup_keys(&place);
            if lookup_keys.is_empty()
                || lookup_keys.iter().any(|key| cached_keys.contains(key))
            {
                continue;
            }
            let Some(cache_key) =
                familybook::db::place_geocache::primary_lookup_key(&place)
            else {
                continue;
            };
            let query_text =
                familybook::db::place_geocache::query_from_lookup_key(&cache_key);
            let entry = pending_by_key
                .entry(cache_key.clone())
                .or_insert_with(|| PendingPlace {
                    cache_key: cache_key.clone(),
                    query_text,
                    count: 0,
                });
            entry.count += 1;
        }
        let mut pending: Vec<PendingPlace> = pending_by_key.into_values().collect();
        pending.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.query_text.len().cmp(&b.query_text.len()))
                .then_with(|| a.query_text.cmp(&b.query_text))
        });
        pending
    }
}
