//! Local geocoding cache — maps raw place text strings to (lat, lon) from Nominatim.

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};

// ── Row type ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct GeocacheRow {
    pub place_text: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// True when Nominatim was queried and returned no results.
    pub not_found: bool,
}

const PREFIXES_TO_STRIP: &[&str] = &[
    "estado ",
    "state of ",
    "state ",
    "province of ",
    "province ",
    "provincia ",
    "municipio ",
    "municipality ",
    "county of ",
    "county ",
    "department of ",
    "department ",
    "departamento de ",
    "departamento ",
];

const VENUE_OR_ADDRESS_HINTS: &[&str] = &[
    "avenida",
    "av ",
    "basilica",
    "building",
    "calle",
    "casa",
    "cementerio",
    "church",
    "colegio",
    "edificio",
    "escuela",
    "finca",
    "hacienda",
    "hospital",
    "iglesia",
    "km ",
    "plaza",
    "road",
    "school",
    "sector",
    "street",
    "universidad",
    "urbanizacion",
    "urbanization",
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

fn canonicalize_segment_alias(segment: &str) -> String {
    match segment {
        "brasil" => "brazil".to_string(),
        "espana" => "spain".to_string(),
        "eeuu" | "estados unidos" | "estados unidos de america"
        | "united states of america" => "united states".to_string(),
        "la florida" => "florida".to_string(),
        _ => segment.to_string(),
    }
}

fn normalize_segment(segment: &str) -> Option<String> {
    let lower = normalize_ascii(&segment.trim().to_lowercase());
    let mut cleaned = String::with_capacity(lower.len());
    for ch in lower.chars() {
        if ch.is_ascii_alphanumeric() || ch.is_whitespace() {
            cleaned.push(ch);
        } else {
            cleaned.push(' ');
        }
    }
    let mut collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    for prefix in PREFIXES_TO_STRIP {
        if collapsed.starts_with(prefix) && collapsed.len() > prefix.len() {
            collapsed = collapsed[prefix.len()..].trim().to_string();
            break;
        }
    }
    if collapsed.is_empty() {
        return None;
    }
    Some(canonicalize_segment_alias(&collapsed))
}

fn split_place_segments(place: &str) -> Vec<String> {
    let mut normalized = String::with_capacity(place.len());
    for ch in place.chars() {
        match ch {
            ',' | ';' | '|' | '/' => normalized.push(','),
            _ => normalized.push(ch),
        }
    }

    let mut segments: Vec<String> = normalized
        .split(',')
        .filter_map(normalize_segment)
        .collect();
    segments.dedup();
    segments
}

/// Split a raw place string into normalized geopolitical segments.
pub fn normalized_segments(place: &str) -> Vec<String> {
    split_place_segments(place)
}

fn looks_like_venue_or_address(segment: &str) -> bool {
    segment.chars().any(|c| c.is_ascii_digit())
        || VENUE_OR_ADDRESS_HINTS
            .iter()
            .any(|hint| segment.contains(hint))
}

fn primary_key_from_segments(segments: &[String]) -> Option<String> {
    match segments.len() {
        0 => None,
        1..=3 => Some(segments.join(",")),
        len => {
            let locality_index = if looks_like_venue_or_address(&segments[0]) {
                1
            } else {
                0
            };
            Some(
                [
                    segments[locality_index].clone(),
                    segments[len - 2].clone(),
                    segments[len - 1].clone(),
                ]
                .join(","),
            )
        }
    }
}

/// Canonical cache key used to batch and persist geocoding work.
///
/// The key intentionally drops some middle administrative segments for long
/// place strings so variants like
/// "Los Teques, Guaicaipuro, Miranda, Venezuela" and
/// "Los Teques, Miranda, Venezuela"
/// collapse to the same lookup bucket.
pub fn primary_lookup_key(place: &str) -> Option<String> {
    let segments = split_place_segments(place);
    primary_key_from_segments(&segments)
}

/// Returns alternative lookup keys for cache reuse.
///
/// The primary key is always first. Additional keys help older raw cached rows
/// match newer normalized lookups without re-geocoding.
pub fn lookup_keys(place: &str) -> Vec<String> {
    let segments = split_place_segments(place);
    let mut keys = Vec::new();

    if let Some(primary) = primary_key_from_segments(&segments) {
        keys.push(primary);
    }

    if segments.len() >= 5 {
        let alt = [
            segments[1].clone(),
            segments[segments.len() - 2].clone(),
            segments[segments.len() - 1].clone(),
        ]
        .join(",");
        if !keys.contains(&alt) {
            keys.push(alt);
        }
    }

    if !segments.is_empty() {
        let full = segments.join(",");
        if !keys.contains(&full) {
            keys.push(full);
        }
    }

    keys
}

/// Turns an internal cache key back into a readable geocoding query string.
pub fn query_from_lookup_key(key: &str) -> String {
    key.split(',')
        .filter(|segment| !segment.trim().is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

// ── Writes ────────────────────────────────────────────────────────────────────

/// Persist a successful geocoding result (lat/lon found).
pub fn upsert_found(conn: &Connection, place_text: &str, lat: f64, lon: f64) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    conn.execute(
        "INSERT INTO place_geocache(place_text, lat, lon, not_found, fetched_at)
         VALUES(?1, ?2, ?3, 0, ?4)
         ON CONFLICT(place_text) DO UPDATE SET
             lat        = excluded.lat,
             lon        = excluded.lon,
             not_found  = 0,
             fetched_at = excluded.fetched_at",
        params![place_text, lat, lon, now],
    )
    .context("upsert_found geocache")?;
    Ok(())
}

/// Persist a "not found" result so we do not retry indefinitely.
pub fn upsert_not_found(conn: &Connection, place_text: &str) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    conn.execute(
        "INSERT INTO place_geocache(place_text, lat, lon, not_found, fetched_at)
         VALUES(?1, NULL, NULL, 1, ?2)
         ON CONFLICT(place_text) DO UPDATE SET
             not_found  = 1,
             fetched_at = excluded.fetched_at",
        params![place_text, now],
    )
    .context("upsert_not_found geocache")?;
    Ok(())
}

// ── Reads ─────────────────────────────────────────────────────────────────────

/// Load the full cache as a HashMap for fast lookup during map rendering.
/// Only includes rows where `not_found = 0` and lat/lon are present.
/// Each persisted row fans out into one or more normalized lookup keys.
pub fn load_all(conn: &Connection) -> Result<HashMap<String, (f32, f32)>> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT place_text, lat, lon FROM place_geocache
             WHERE not_found = 0 AND lat IS NOT NULL AND lon IS NOT NULL",
        )
        .context("prepare load_all geocache")?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, f64>(2)?,
            ))
        })
        .context("query load_all geocache")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect load_all geocache")?;
    let mut cache = HashMap::new();
    for (text, lat, lon) in rows {
        let coords = (lat as f32, lon as f32);
        for key in lookup_keys(&text) {
            cache.entry(key).or_insert(coords);
        }
    }
    Ok(cache)
}

/// Return the set of place texts already in the cache (both found and not_found).
/// Used to avoid re-fetching places that have already been tried.
pub fn load_cached_keys(conn: &Connection) -> Result<HashSet<String>> {
    let mut stmt = conn
        .prepare_cached("SELECT place_text FROM place_geocache")
        .context("prepare load_cached_keys")?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .context("query load_cached_keys")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect load_cached_keys")?;
    let mut keys = HashSet::new();
    for text in rows {
        for key in lookup_keys(&text) {
            keys.insert(key);
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::{lookup_keys, primary_lookup_key, query_from_lookup_key};

    #[test]
    fn primary_key_collapses_municipality_variants() {
        let a = primary_lookup_key("Los Teques, Miranda, Venezuela");
        let b = primary_lookup_key("Los Teques, Guaicaipuro, Miranda, Venezuela");
        assert_eq!(a, b);
        assert_eq!(a.as_deref(), Some("los teques,miranda,venezuela"));
    }

    #[test]
    fn venue_like_prefix_uses_next_segment_for_lookup() {
        let keys = lookup_keys(
            "Basílica de Santa Teresa, Caracas, Libertador, Distrito Capital, Venezuela",
        );
        assert_eq!(keys.first().map(String::as_str), Some("caracas,distrito capital,venezuela"));
    }

    #[test]
    fn state_scope_keeps_ambiguous_names_separate() {
        let a = primary_lookup_key("San Juan Bautista, Nueva Esparta, Venezuela");
        let b = primary_lookup_key("San Juan Bautista, Caracas, Distrito Federal, Venezuela");
        assert_ne!(a, b);
    }

    #[test]
    fn query_string_is_readable() {
        assert_eq!(
            query_from_lookup_key("miami,florida,united states"),
            "miami, florida, united states"
        );
    }
}
