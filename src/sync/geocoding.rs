//! Nominatim (OpenStreetMap) geocoding client.
//!
//! Converts human-readable place strings to (lat, lon) coordinates.
//! Results are cached in the local `place_geocache` SQLite table so each
//! unique place is only ever fetched once.
//!
//! Uses blocking reqwest so it can run inside GPUI's background_executor
//! without requiring a Tokio reactor.
//!
//! Rate limit: Nominatim requires ≤1 req/s.  We enforce 1.2 s between calls.

use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use std::time::Duration;

const NOMINATIM_URL: &str = "https://nominatim.openstreetmap.org/search";
const USER_AGENT: &str = "FamilyBook-genealogy/1.0 (genealogy desktop app)";
const RATE_LIMIT_MS: u64 = 1200;

#[derive(Debug, Deserialize)]
struct NominatimResult {
    lat: String,
    lon: String,
}

/// Query Nominatim for a single place string (blocking).
/// Sleeps `RATE_LIMIT_MS` ms *before* the request to respect Nominatim ToS.
/// Returns `Some((lat, lon))` on success, `None` if not found.
pub fn query_nominatim(client: &Client, place: &str) -> Result<Option<(f64, f64)>> {
    std::thread::sleep(Duration::from_millis(RATE_LIMIT_MS));

    let response = client
        .get(NOMINATIM_URL)
        .header("User-Agent", USER_AGENT)
        .query(&[
            ("q", place),
            ("format", "json"),
            ("limit", "1"),
            ("accept-language", "es,en"),
        ])
        .timeout(Duration::from_secs(15))
        .send()
        .with_context(|| format!("nominatim request for '{place}'"))?;

    if !response.status().is_success() {
        return Ok(None);
    }

    let results: Vec<NominatimResult> = response
        .json()
        .with_context(|| format!("nominatim json parse for '{place}'"))?;

    if let Some(first) = results.into_iter().next() {
        let lat: f64 = first
            .lat
            .parse()
            .with_context(|| format!("parse lat for '{place}'"))?;
        let lon: f64 = first
            .lon
            .parse()
            .with_context(|| format!("parse lon for '{place}'"))?;
        return Ok(Some((lat, lon)));
    }

    Ok(None)
}

/// Build a blocking `reqwest::Client` suitable for Nominatim calls.
pub fn build_client() -> Result<Client> {
    Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
        .context("build geocoding http client")
}
