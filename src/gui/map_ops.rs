use super::messages::AppMessage;
use super::*;
use anyhow::Context as _;
use familybook::sync::geocoding;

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

    fn reload_map_snapshot(
        &mut self,
        conn: &rusqlite::Connection,
    ) -> anyhow::Result<Vec<PendingPlace>> {
        self.map_people = familybook::db::people::list_people_for_map(conn)
            .context("query list_people_for_map")?;
        self.map_people_loaded = true;

        self.map_geocache = familybook::db::place_geocache::load_all(conn)
            .context("load geocache")?;

        let cached_keys = familybook::db::place_geocache::load_cached_keys(conn)
            .context("load cached geocache keys")?;

        let mut pending_by_key = std::collections::HashMap::<String, PendingPlace>::new();
        for place in self
            .map_people
            .iter()
            .flat_map(|p| {
                [p.birth_place.clone(), p.death_place.clone()]
                    .into_iter()
                    .flatten()
            })
        {
            if place.trim().is_empty() {
                continue;
            }

            let lookup_keys = familybook::db::place_geocache::lookup_keys(&place);
            if lookup_keys.is_empty() || lookup_keys.iter().any(|key| cached_keys.contains(key)) {
                continue;
            }

            let Some(cache_key) = familybook::db::place_geocache::primary_lookup_key(&place) else {
                continue;
            };
            let query_text = familybook::db::place_geocache::query_from_lookup_key(&cache_key);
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
        Ok(pending)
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

    /// Load people + existing geocache from DB, then kick off async geocoding
    /// for any normalized place keys not yet cached.
    pub(crate) fn load_map_people(&mut self, cx: &mut Context<Self>) {
        let Ok(conn) = db::open_connection(&self.db_path) else {
            log::warn!("load_map_people: could not open db");
            return;
        };

        let pending = match self.reload_map_snapshot(&conn) {
            Ok(pending) => pending,
            Err(e) => {
                log::warn!("load_map_people: refresh failed: {e:#}");
                return;
            }
        };

        if self.map_geocoding_running {
            self.map_geocoding_refresh_pending |= !pending.is_empty();
            cx.notify();
            return;
        }

        self.map_geocoding_refresh_pending = false;
        self.start_map_geocoding(pending, cx);
    }
}
