use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct HistoricalEvent {
    pub event_key: String,
    pub scope: String,
    pub title: String,
    pub description: Option<String>,
    pub start_year: i64,
    pub end_year: i64,
    pub source_url: Option<String>,
    pub match_terms: Vec<String>,
    pub lang: String,
}

#[derive(Debug, Serialize)]
pub struct EventList {
    pub items: Vec<HistoricalEvent>,
    pub limit: usize,
    pub offset: usize,
    pub total: usize,
    pub scope: Option<String>,
    pub place: Option<String>,
}

// ---------------------------------------------------------------------------
// list_historical_events
// ---------------------------------------------------------------------------

type SqlArg = Box<dyn rusqlite::ToSql>;

fn is_valid_scope(scope: Option<&str>) -> bool {
    scope.is_none_or(|value| value == "global" || value == "local")
}

fn build_historical_events_filter(
    start_year: Option<i64>,
    end_year: Option<i64>,
    scope: Option<&str>,
    place_query: Option<&str>,
    lang: Option<&str>,
) -> (String, Vec<SqlArg>) {
    let mut conditions: Vec<String> = Vec::new();
    let mut args: Vec<SqlArg> = Vec::new();
    let mut arg_idx = 1usize;

    if let Some(year_from) = start_year {
        conditions.push(format!("end_year >= ?{arg_idx}"));
        args.push(Box::new(year_from));
        arg_idx += 1;
    }
    if let Some(year_to) = end_year {
        conditions.push(format!("start_year <= ?{arg_idx}"));
        args.push(Box::new(year_to));
        arg_idx += 1;
    }
    if let Some(scope_value) = scope {
        conditions.push(format!("scope = ?{arg_idx}"));
        args.push(Box::new(scope_value.to_string()));
        arg_idx += 1;
    }
    if let Some(lang_code) = lang {
        conditions.push(format!("lang = ?{arg_idx}"));
        args.push(Box::new(lang_code.to_string()));
        arg_idx += 1;
    }
    if let Some(place) = place_query
        && !place.trim().is_empty()
    {
        let pattern = format!("%{}%", place.trim().to_lowercase());
        let i1 = arg_idx;
        let i2 = arg_idx + 1;
        let i3 = arg_idx + 2;
        conditions.push(format!(
            "(lower(title) LIKE ?{i1} OR lower(coalesce(description,'')) LIKE ?{i2} OR lower(coalesce(match_terms_json,'')) LIKE ?{i3})"
        ));
        args.push(Box::new(pattern.clone()));
        args.push(Box::new(pattern.clone()));
        args.push(Box::new(pattern));
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };
    (where_clause, args)
}

pub fn list_historical_events(
    conn: &Connection,
    start_year: Option<i64>,
    end_year: Option<i64>,
    scope: Option<&str>,
    place_query: Option<&str>,
    lang: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<Vec<HistoricalEvent>> {
    if !is_valid_scope(scope) {
        return Ok(vec![]);
    }

    let (where_clause, mut args) =
        build_historical_events_filter(start_year, end_year, scope, place_query, lang);

    let limit_index = args.len() + 1;
    let offset_index = args.len() + 2;
    let select_sql = format!(
        "SELECT event_key, scope, title, description, start_year, end_year, source_url, match_terms_json, lang
         FROM historical_events
         {where_clause}
         ORDER BY start_year, end_year, title
         LIMIT ?{limit_index} OFFSET ?{offset_index}"
    );

    #[allow(clippy::cast_possible_wrap)]
    args.push(Box::new(limit as i64));
    #[allow(clippy::cast_possible_wrap)]
    args.push(Box::new(offset as i64));
    let select_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(AsRef::as_ref).collect();

    let mut stmt = conn
        .prepare(&select_sql)
        .context("prepare list_historical_events")?;
    let rows = stmt
        .query_map(select_refs.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, String>(8)?,
            ))
        })
        .context("query historical_events")?;

    let mut items = Vec::new();
    for row in rows {
        let (
            event_key,
            scope,
            title,
            description,
            start_year,
            end_year,
            source_url,
            match_terms_json,
            lang,
        ) = row.context("decode historical_event row")?;

        let match_terms = parse_match_terms(match_terms_json.as_deref());

        items.push(HistoricalEvent {
            event_key,
            scope,
            title,
            description,
            start_year,
            end_year,
            source_url,
            match_terms,
            lang,
        });
    }

    Ok(items)
}

pub fn count_historical_events(
    conn: &Connection,
    start_year: Option<i64>,
    end_year: Option<i64>,
    scope: Option<&str>,
    place_query: Option<&str>,
    lang: Option<&str>,
) -> Result<usize> {
    if !is_valid_scope(scope) {
        return Ok(0);
    }

    let (where_clause, args) =
        build_historical_events_filter(start_year, end_year, scope, place_query, lang);
    let count_sql = format!("SELECT COUNT(*) FROM historical_events {where_clause}");
    let params_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(AsRef::as_ref).collect();

    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let total: usize = conn
        .query_row(&count_sql, params_refs.as_slice(), |r| r.get::<_, i64>(0))
        .context("count historical_events")? as usize;
    Ok(total)
}

fn parse_match_terms(json: Option<&str>) -> Vec<String> {
    let s = json.unwrap_or("[]");
    serde_json::from_str::<Vec<serde_json::Value>>(s)
        .ok()
        .map(|arr| {
            arr.into_iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// upsert_historical_event
// ---------------------------------------------------------------------------

pub struct UpsertEventParams {
    pub event_key: String,
    pub scope: String,
    pub title: String,
    pub description: Option<String>,
    pub start_year: i64,
    pub end_year: i64,
    pub source_url: Option<String>,
    pub match_terms: Vec<String>,
    pub lang: String,
}

pub fn upsert_historical_event(
    conn: &Connection,
    p: &UpsertEventParams,
) -> Result<HistoricalEvent> {
    let match_terms_json =
        serde_json::to_string(&p.match_terms).context("serialize match_terms")?;

    let now = utc_now();

    conn.execute(
        "INSERT INTO historical_events
             (event_key, scope, title, description, start_year, end_year, source_url, match_terms_json, lang, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(event_key) DO UPDATE SET
             scope = excluded.scope,
             title = excluded.title,
             description = excluded.description,
             start_year = excluded.start_year,
             end_year = excluded.end_year,
             source_url = excluded.source_url,
             match_terms_json = excluded.match_terms_json,
             lang = excluded.lang,
             updated_at = excluded.updated_at",
        params![
            p.event_key,
            p.scope,
            p.title,
            p.description,
            p.start_year,
            p.end_year,
            p.source_url,
            match_terms_json,
            p.lang,
            now,
        ],
    )
    .context("upsert historical_event")?;

    Ok(HistoricalEvent {
        event_key: p.event_key.clone(),
        scope: p.scope.clone(),
        title: p.title.clone(),
        description: p.description.clone(),
        start_year: p.start_year,
        end_year: p.end_year,
        source_url: p.source_url.clone(),
        match_terms: p.match_terms.clone(),
        lang: p.lang.clone(),
    })
}

#[must_use]
pub fn utc_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    epoch_to_iso(secs)
}

#[allow(clippy::many_single_char_names)]
fn epoch_to_iso(secs: u64) -> String {
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    let days = secs / 86400;
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

// ============================================================================
// Repository wrapper functions
// ============================================================================

/// Insert a new historical event. Wrapper for repository trait.
pub fn insert_event(
    conn: &Connection,
    event_key: &str,
    scope: &str,
    title: &str,
    description: Option<&str>,
    start_year: i64,
    end_year: i64,
    source_url: Option<&str>,
) -> Result<()> {
    let params = UpsertEventParams {
        event_key: event_key.to_string(),
        scope: scope.to_string(),
        title: title.to_string(),
        description: description.map(|s| s.to_string()),
        start_year,
        end_year,
        source_url: source_url.map(|s| s.to_string()),
        match_terms: Vec::new(),
        lang: "en".to_string(),
    };
    upsert_historical_event(conn, &params)?;
    Ok(())
}

/// Delete a historical event by key. Wrapper for repository trait.
pub fn delete_event(conn: &Connection, event_key: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM historical_events WHERE event_key = ?1",
        params![event_key],
    )
    .context("delete historical_event")?;
    Ok(())
}

/// Delete all service-downloaded events (those whose key starts with "svc:").
/// Used when the UI language changes so events can be re-fetched in the new language.
pub fn delete_service_events(conn: &Connection) -> Result<usize> {
    let n = conn
        .execute(
            "DELETE FROM historical_events WHERE event_key LIKE 'svc:%'",
            [],
        )
        .context("delete service historical events")?;
    Ok(n)
}

/// Delete service-downloaded events for a specific language only.
/// Use this when re-syncing in a new language to avoid removing events in other languages.
pub fn delete_service_events_by_lang(conn: &Connection, lang: &str) -> Result<usize> {
    let n = conn
        .execute(
            "DELETE FROM historical_events WHERE event_key LIKE 'svc:%' AND lang = ?1",
            params![lang],
        )
        .context("delete service historical events by lang")?;
    Ok(n)
}

/// Return all distinct language codes present in historical_events.
pub fn list_distinct_event_langs(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare_cached("SELECT DISTINCT lang FROM historical_events ORDER BY lang")
        .context("prepare list_distinct_event_langs")?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .context("query list_distinct_event_langs")?;
    let mut langs = Vec::new();
    for r in rows {
        langs.push(r.context("decode lang row")?);
    }
    Ok(langs)
}
