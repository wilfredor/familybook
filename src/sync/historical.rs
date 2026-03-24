use std::cmp::Ordering;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;

use crate::db;
use crate::db::events::UpsertEventParams;

const WIKI_API_BASE: &str = "https://en.wikipedia.org/w/api.php";
const WIKI_PAGE_BASE: &str = "https://en.wikipedia.org/wiki/";
const WIKIPEDIA_UA: &str = "familybook-local-app/0.1 (historical-events-sync)";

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

        if let Some(global_event) = fetch_year_event(&client, year, None).await? {
            let params = UpsertEventParams {
                event_key: format!("svc:global:{year}"),
                scope: "global".to_string(),
                title: global_event.title,
                description: Some(global_event.description),
                start_year: year,
                end_year: year,
                source_url: global_event.source_url,
                match_terms: vec![],
            };
            db::events::upsert_historical_event(&conn, &params)
                .with_context(|| format!("upsert global historical event for {year}"))?;
            report.stored_global = report.stored_global.saturating_add(1);
        }

        if let Some(local_event) = fetch_year_event(&client, year, Some(&country)).await? {
            let params = UpsertEventParams {
                event_key: format!("svc:local:{country_slug}:{year}"),
                scope: "local".to_string(),
                title: local_event.title,
                description: Some(local_event.description),
                start_year: year,
                end_year: year,
                source_url: local_event.source_url,
                match_terms: vec![country_term.clone()],
            };
            db::events::upsert_historical_event(&conn, &params)
                .with_context(|| format!("upsert local historical event for {year}"))?;
            report.stored_local = report.stored_local.saturating_add(1);
        }
    }

    Ok(report)
}

fn sanitize_year_range(year_from: i64, year_to: i64) -> (i64, i64) {
    let mut safe_from = year_from.min(year_to).clamp(1500, 2100);
    let mut safe_to = year_from.max(year_to).clamp(1500, 2100);
    if safe_to < safe_from {
        std::mem::swap(&mut safe_from, &mut safe_to);
    }
    if safe_to - safe_from > 80 {
        safe_to = safe_from + 80;
    }
    (safe_from, safe_to)
}

async fn fetch_year_event(
    client: &Client,
    year: i64,
    country: Option<&str>,
) -> Result<Option<ServiceEvent>> {
    let mut page = country
        .map(|country| format!("{year} in {country}"))
        .unwrap_or_else(|| year.to_string());

    let mut best_line: Option<String> = None;

    if let Some(wikitext) = wiki_get_year_wikitext(client, &page).await? {
        let events = extract_events_from_year_wikitext(&wikitext);
        best_line = pick_best_event_line(&events, country, false);
    }

    if country.is_some() && best_line.is_none() {
        let fallback_page = year.to_string();
        if let Some(wikitext) = wiki_get_year_wikitext(client, &fallback_page).await? {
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

    let fallback_title = year.to_string();
    let title = event_title_from_line(&line, &fallback_title);
    let description = truncate_chars(&line, 800);
    let source_url = Some(format!("{WIKI_PAGE_BASE}{}", page.replace(' ', "_")));

    Ok(Some(ServiceEvent {
        title,
        description,
        source_url,
    }))
}

async fn wiki_get_year_wikitext(client: &Client, page: &str) -> Result<Option<String>> {
    let response = match client
        .get(WIKI_API_BASE)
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

fn extract_events_from_year_wikitext(wikitext: &str) -> Vec<String> {
    let mut in_events = false;
    let mut out: Vec<String> = Vec::new();

    for raw in wikitext.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }

        let lower = line.to_ascii_lowercase();
        if lower.starts_with("==") {
            // Count leading '=' to determine heading level.
            let level = lower.chars().take_while(|ch| *ch == '=').count();

            if lower.contains("events") {
                in_events = true;
                continue;
            }
            // Sub-sections (=== Month ===, level 3+) inside Events are fine;
            // only a level-2 (== OtherSection ==) closes the events block.
            if in_events && level >= 3 {
                continue; // still inside events
            }
            if in_events {
                break; // new top-level section → done
            }
            continue;
        }

        if !in_events || !line.starts_with('*') {
            continue;
        }

        // Skip sub-bullet points (**) — they are usually extra detail, not the main event.
        let trimmed = line.trim_start_matches('*').trim();
        if trimmed.is_empty() {
            continue;
        }

        let cleaned = clean_wiki_markup(trimmed);
        if cleaned.len() >= 18 {
            out.push(cleaned);
        }
    }

    out
}

fn clean_wiki_markup(value: &str) -> String {
    let mut cleaned = value.replace("&nbsp;", " ");
    cleaned = strip_tag_blocks(cleaned, "<ref", "</ref>");
    cleaned = strip_ref_self_closing(cleaned);
    cleaned = strip_templates(cleaned);
    cleaned = replace_wiki_links(&cleaned);
    cleaned = strip_html_tags(&cleaned);
    cleaned = cleaned.replace("'''", "").replace("''", "");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_tag_blocks(mut text: String, start_tag: &str, end_tag: &str) -> String {
    while let Some(start) = text.find(start_tag) {
        let Some(rel_end) = text[start..].find(end_tag) else {
            text.truncate(start);
            break;
        };
        let end = start + rel_end + end_tag.len();
        text.replace_range(start..end, " ");
    }
    text
}

fn strip_ref_self_closing(mut text: String) -> String {
    while let Some(start) = text.find("<ref") {
        let Some(rel_end) = text[start..].find("/>") else {
            break;
        };
        let end = start + rel_end + 2;
        text.replace_range(start..end, " ");
    }
    text
}

fn strip_templates(mut text: String) -> String {
    while let Some(start) = text.find("{{") {
        let Some(rel_end) = text[start + 2..].find("}}") else {
            break;
        };
        let end = start + 2 + rel_end + 2;
        text.replace_range(start..end, " ");
    }
    text
}

fn replace_wiki_links(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;

    loop {
        let Some(start) = rest.find("[[") else {
            out.push_str(rest);
            break;
        };

        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            out.push_str(&rest[start..]);
            break;
        };

        let link = &after[..end];
        let label = if let Some((_, right)) = link.split_once('|') {
            right
        } else {
            link.split('#').next().unwrap_or(link)
        };
        out.push_str(label);

        rest = &after[end + 2..];
    }

    out
}

fn strip_html_tags(value: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;

    for ch in value.chars() {
        if ch == '<' {
            in_tag = true;
            continue;
        }
        if ch == '>' {
            in_tag = false;
            continue;
        }
        if !in_tag {
            out.push(ch);
        }
    }

    out
}

fn event_title_from_line(line: &str, fallback: &str) -> String {
    let mut candidate = line.trim().to_string();

    if let Some((_, right)) = candidate.split_once(" – ") {
        candidate = right.trim().to_string();
    } else if let Some((_, right)) = candidate.split_once(" - ") {
        candidate = right.trim().to_string();
    }

    if let Some((head, _)) = candidate.split_once(". ") {
        candidate = head.trim().to_string();
    }

    candidate = candidate
        .trim_matches(|ch: char| ch == ' ' || ch == '.')
        .to_string();
    let title = truncate_chars(&candidate, 140);
    if title.is_empty() {
        fallback.to_string()
    } else {
        title
    }
}

fn pick_best_event_line(
    events: &[String],
    country: Option<&str>,
    require_country: bool,
) -> Option<String> {
    if events.is_empty() {
        return None;
    }

    let country_token = country
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();

    let filtered: Vec<&String> = if require_country && !country_token.is_empty() {
        events
            .iter()
            .filter(|line| line.to_ascii_lowercase().contains(&country_token))
            .collect()
    } else {
        events.iter().collect()
    };

    if filtered.is_empty() {
        return None;
    }

    filtered
        .into_iter()
        .max_by(|left, right| {
            let left_score = event_relevance_score(left, country);
            let right_score = event_relevance_score(right, country);
            left_score
                .partial_cmp(&right_score)
                .unwrap_or(Ordering::Equal)
        })
        .cloned()
}

fn event_relevance_score(line: &str, country: Option<&str>) -> f64 {
    let lowered = line.to_ascii_lowercase();
    let mut score = 0.0_f64;

    let major_tokens = [
        "war",
        "revolution",
        "independence",
        "constitution",
        "treaty",
        "founded",
        "foundation",
        "independencia",
        "constitución",
        "tratado",
        "pandemic",
        "epidemic",
        "earthquake",
        "hurricane",
        "election",
        "coup",
        "peace",
        "united nations",
        "un ",
    ];

    for token in major_tokens {
        if lowered.contains(token) {
            score += 2.4;
        }
    }

    if let Some(country) = country {
        let country_lower = country.trim().to_ascii_lowercase();
        if !country_lower.is_empty() && lowered.contains(&country_lower) {
            score += 4.0;
        }
    }

    let soft_tokens = [
        "wins", "win ", "chart", "album", "film", "movie", "series", "sports", "football",
        "baseball",
    ];

    for token in soft_tokens {
        if lowered.contains(token) {
            score -= 1.1;
        }
    }

    let length = line.chars().count();
    if length < 40 {
        score -= 1.5;
    } else if length > 85 {
        score += 0.6;
    }

    if line.chars().any(|ch| ch.is_ascii_digit()) {
        score += 0.25;
    }

    if line.contains(" - ") || line.contains(" – ") {
        score += 0.2;
    }

    score
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn slugify(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;

    for ch in value.to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }

    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::{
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
        assert_eq!(slugify("República Dominicana"), "rep-blica-dominicana");
    }
}
