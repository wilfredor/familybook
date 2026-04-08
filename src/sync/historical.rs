#[path = "historical_wikitext.rs"]
mod historical_wikitext;
use historical_wikitext::*;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;

use crate::db;
use crate::db::events::UpsertEventParams;

const WIKIPEDIA_UA: &str = "familybook-local-app/0.1 (historical-events-sync)";

fn wiki_api_base(lang: &str, domain: &str) -> String {
    format!("https://{lang}.{domain}/w/api.php")
}
fn wiki_page_base(lang: &str, domain: &str) -> String {
    format!("https://{lang}.{domain}/wiki/")
}

#[derive(Debug, Clone)]
struct ServiceEvent {
    title: String,
    description: String,
    source_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HistoricalSyncReport {
    pub year_from: i64,
    pub year_to: i64,
    pub country: String,
    pub years_processed: usize,
    pub stored_global: usize,
    pub stored_local: usize,
}

pub async fn sync_historical_events_from_service(
    db_path: &Path,
    year_from: i64,
    year_to: i64,
    local_country: &str,
    wiki_lang: &str,
    wiki_domain: &str,
    progress: Arc<AtomicUsize>,
) -> Result<HistoricalSyncReport> {
    let (safe_from, safe_to) = sanitize_year_range(year_from, year_to);
    let country = if local_country.trim().is_empty() {
        "Venezuela".to_string()
    } else {
        local_country.trim().to_string()
    };
    let country_slug = slugify(&country);
    let country_term = country.to_lowercase();
    let wiki_lang = if wiki_lang.trim().is_empty() {
        "en"
    } else {
        wiki_lang.trim()
    };
    let wiki_domain = if wiki_domain.trim().is_empty() {
        "wikipedia.org"
    } else {
        wiki_domain.trim()
    };

    let client = Client::builder()
        .user_agent(WIKIPEDIA_UA)
        .timeout(Duration::from_secs(12))
        .build()
        .context("build wikipedia client")?;

    let conn =
        db::open_connection(db_path).with_context(|| format!("open db {}", db_path.display()))?;

    let mut report = HistoricalSyncReport {
        year_from: safe_from,
        year_to: safe_to,
        country: country.clone(),
        years_processed: 0,
        stored_global: 0,
        stored_local: 0,
    };

    for year in safe_from..=safe_to {
        report.years_processed = report.years_processed.saturating_add(1);
        progress.fetch_add(1, AtomicOrdering::Relaxed);

        if let Some(global_event) = fetch_year_event(&client, year, None, wiki_lang, wiki_domain).await? {
            let params = UpsertEventParams {
                event_key: format!("svc:global:{wiki_lang}:{year}"),
                scope: "global".to_string(),
                title: global_event.title,
                description: Some(global_event.description),
                start_year: year,
                end_year: year,
                source_url: global_event.source_url,
                match_terms: vec![],
                lang: wiki_lang.to_string(),
            };
            db::events::upsert_historical_event(&conn, &params)
                .with_context(|| format!("upsert global historical event for {year}"))?;
            report.stored_global = report.stored_global.saturating_add(1);
        }

        if let Some(local_event) =
            fetch_year_event(&client, year, Some(&country), wiki_lang, wiki_domain).await?
        {
            let params = UpsertEventParams {
                event_key: format!("svc:local:{wiki_lang}:{country_slug}:{year}"),
                scope: "local".to_string(),
                title: local_event.title,
                description: Some(local_event.description),
                start_year: year,
                end_year: year,
                source_url: local_event.source_url,
                match_terms: vec![country_term.clone()],
                lang: wiki_lang.to_string(),
            };
            db::events::upsert_historical_event(&conn, &params)
                .with_context(|| format!("upsert local historical event for {year}"))?;
            report.stored_local = report.stored_local.saturating_add(1);
        }
    }

    Ok(report)
}

async fn fetch_year_event(
    client: &Client,
    year: i64,
    country: Option<&str>,
    wiki_lang: &str,
    wiki_domain: &str,
) -> Result<Option<ServiceEvent>> {
    // The preposition between year and country name varies by Wikipedia language.
    let prep = match wiki_lang {
        "es" | "fr" | "ca" => "en",
        "pt" => "em",
        _ => "in", // en, de, nl, etc.
    };
    let mut page = country
        .map(|country| format!("{year} {prep} {country}"))
        .unwrap_or_else(|| year.to_string());

    let mut best_line: Option<String> = None;

    if let Some(wikitext) = wiki_get_year_wikitext(client, &page, wiki_lang, wiki_domain).await? {
        let events = extract_events_from_year_wikitext(&wikitext);
        best_line = pick_best_event_line(&events, country, false);
    }

    if country.is_some() && best_line.is_none() {
        let fallback_page = year.to_string();
        if let Some(wikitext) = wiki_get_year_wikitext(client, &fallback_page, wiki_lang, wiki_domain).await? {
            let events = extract_events_from_year_wikitext(&wikitext);
            if let Some(line) = pick_best_event_line(&events, country, true) {
                best_line = Some(line);
                page = fallback_page;
            }
        }
    }

    let Some(line) = best_line else {
        return Ok(None);
    };

    let page_base = wiki_page_base(wiki_lang, wiki_domain);
    let fallback_title = year.to_string();
    let title = event_title_from_line(&line, &fallback_title);
    let description = truncate_chars(&line, 800);
    let source_url = Some(format!("{page_base}{}", page.replace(' ', "_")));

    Ok(Some(ServiceEvent {
        title,
        description,
        source_url,
    }))
}

async fn wiki_get_year_wikitext(
    client: &Client,
    page: &str,
    wiki_lang: &str,
    wiki_domain: &str,
) -> Result<Option<String>> {
    let api_base = wiki_api_base(wiki_lang, wiki_domain);
    let response = match client
        .get(&api_base)
        .query(&[
            ("action", "query"),
            ("format", "json"),
            ("prop", "revisions"),
            ("rvslots", "main"),
            ("rvprop", "content"),
            ("titles", page),
        ])
        .send()
        .await
    {
        Ok(response) => response,
        Err(err) => {
            eprintln!("warn: wikipedia request failed for page '{page}': {err}");
            return Ok(None);
        }
    };

    if !response.status().is_success() {
        return Ok(None);
    }

    let payload: Value = match response.json().await {
        Ok(payload) => payload,
        Err(err) => {
            eprintln!("warn: malformed wikipedia json for page '{page}': {err}");
            return Ok(None);
        }
    };

    Ok(extract_wikitext_from_payload(&payload))
}

fn extract_wikitext_from_payload(payload: &Value) -> Option<String> {
    let pages = payload
        .get("query")
        .and_then(|query| query.get("pages"))
        .and_then(Value::as_object)?;

    for page in pages.values() {
        if page.get("missing").is_some() {
            continue;
        }

        let Some(revisions) = page.get("revisions").and_then(Value::as_array) else {
            continue;
        };
        let Some(first) = revisions.first() else {
            continue;
        };

        if let Some(content) = first
            .get("slots")
            .and_then(|slots| slots.get("main"))
            .and_then(|main| main.get("*"))
            .and_then(Value::as_str)
        {
            return Some(content.to_string());
        }

        if let Some(content) = first.get("*").and_then(Value::as_str) {
            return Some(content.to_string());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::historical_wikitext::{
        clean_wiki_markup, event_title_from_line, extract_events_from_year_wikitext,
        pick_best_event_line, sanitize_year_range, slugify,
    };

    #[test]
    fn sanitize_range_clamps_and_limits_span() {
        let (from, to) = sanitize_year_range(1200, 3000);
        assert_eq!(from, 1500);
        assert_eq!(to, 1580);
    }

    #[test]
    fn clean_markup_strips_links_and_refs() {
        let input = "[[Caracas]] signs treaty <ref>source</ref> with [[Spain|Spanish Crown]]";
        let cleaned = clean_wiki_markup(input);
        assert_eq!(cleaned, "Caracas signs treaty with Spanish Crown");
    }

    #[test]
    fn extracts_events_section_only() {
        let wiki = "== Events ==\n* 1810 – [[Caracas]] declares independence.\n* 1811 – Local treaty\n== Births ==\n* Someone";
        let events = extract_events_from_year_wikitext(wiki);
        assert_eq!(events.len(), 2);
        assert!(events[0].contains("Caracas"));
    }

    #[test]
    fn extracts_events_through_month_subsections() {
        let wiki = "== Events ==\n=== January ===\n* January event one happens here\n=== February ===\n* February event two occurs globally\n== Births ==\n* Some person";
        let events = extract_events_from_year_wikitext(wiki);
        assert_eq!(events.len(), 2);
        assert!(events[0].contains("January"));
        assert!(events[1].contains("February"));
    }

    #[test]
    fn picks_country_specific_event() {
        let events = vec![
            "1900 - Song wins chart ranking".to_string(),
            "1900 - Treaty signed in Venezuela ending war".to_string(),
        ];
        let picked = pick_best_event_line(&events, Some("Venezuela"), true);
        assert_eq!(
            picked.as_deref(),
            Some("1900 - Treaty signed in Venezuela ending war")
        );
    }

    #[test]
    fn title_builder_prefers_description_after_dash() {
        let title = event_title_from_line("1900 - Treaty signed in Caracas. More details", "1900");
        assert_eq!(title, "Treaty signed in Caracas");
    }

    #[test]
    fn slugify_normalizes_country() {
        assert_eq!(slugify("Dominican Republic"), "dominican-republic");
    }
}
