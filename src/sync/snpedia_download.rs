/// SNPedia annotation fetcher.
///
/// Fetches SNP summary text from SNPedia's MediaWiki API for a given RSID
/// and caches the result in `dna_snp_annotations.snpedia_summary`.
///
/// API: GET https://bots.snpedia.com/api.php
///   action=query&titles=Rs{rsid}&prop=revisions&rvprop=content&format=json
///   No API key required. Rate limit: ≤ 1 req/s.
use std::path::PathBuf;

use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::mpsc;

const SNPEDIA_API: &str = "https://bots.snpedia.com/api.php";
/// Delay between requests (ms) to stay under 1 req/s.
const REQUEST_DELAY_MS: u64 = 1100;

// ── MediaWiki API response types ──────────────────────────────────────────────

#[derive(Deserialize, Debug)]
struct MwResponse {
    query: Option<MwQuery>,
}

#[derive(Deserialize, Debug)]
struct MwQuery {
    pages: std::collections::HashMap<String, MwPage>,
}

#[derive(Deserialize, Debug)]
struct MwPage {
    /// Present when the page does not exist.
    #[serde(rename = "missing")]
    missing: Option<serde_json::Value>,
    revisions: Option<Vec<MwRevision>>,
}

#[derive(Deserialize, Debug)]
struct MwRevision {
    #[serde(rename = "*")]
    content: Option<String>,
}

// ── Wikitext parser ───────────────────────────────────────────────────────────

/// Extract a plain-text summary from a SNPedia wikitext page.
///
/// Extraction order:
/// 1. `|summary=` parameter inside the `{{Is a snp|...}}` template.
/// 2. First non-empty paragraph of the `==Summary==` section.
/// 3. First non-empty paragraph of the `==Background==` section.
/// 4. First non-empty, non-template paragraph of the page body.
pub fn parse_snpedia_summary(wikitext: &str) -> Option<String> {
    // 1. Try template |summary= field
    if let Some(s) = extract_template_field(wikitext, "summary") {
        if !s.is_empty() {
            return Some(clean_wiki_markup(&s));
        }
    }

    // 2 & 3. Try ==Summary== then ==Background==
    for section in &["summary", "background"] {
        if let Some(s) = extract_section_first_paragraph(wikitext, section) {
            return Some(s);
        }
    }

    // 4. First prose paragraph
    extract_first_prose_paragraph(wikitext)
}

/// Extract a named parameter value from a MediaWiki template call.
/// e.g. `{{Is a snp|summary=some text\n|gene=BRCA1}}` → `"some text"`
fn extract_template_field(wikitext: &str, field: &str) -> Option<String> {
    let needle = format!("|{}=", field.to_ascii_lowercase());
    let text_lower = wikitext.to_ascii_lowercase();
    let start = text_lower.find(&needle)? + needle.len();
    // Value ends at next `|` or `}}`
    let slice = &wikitext[start..];
    let end = slice.find(|c| c == '|' || c == '}').unwrap_or(slice.len());
    let val = slice[..end].trim().to_string();
    if val.is_empty() { None } else { Some(val) }
}

/// Find the first non-empty paragraph under `==<section>==` (case-insensitive).
fn extract_section_first_paragraph(wikitext: &str, section: &str) -> Option<String> {
    let lower = wikitext.to_ascii_lowercase();
    let heading = format!("=={section}==");
    let pos = lower.find(&heading)?;
    let after = &wikitext[pos + heading.len()..];

    // Collect text until the next heading
    let section_text = after
        .lines()
        .take_while(|line| !line.trim_start().starts_with("=="))
        .collect::<Vec<_>>()
        .join("\n");

    first_prose_from(&section_text)
}

/// First prose paragraph from the whole wikitext (skips templates).
fn extract_first_prose_paragraph(wikitext: &str) -> Option<String> {
    // Skip the leading template block (up to the first `}}`)
    let after_template = wikitext
        .find("}}")
        .map(|p| &wikitext[p + 2..])
        .unwrap_or(wikitext);
    first_prose_from(after_template)
}

fn first_prose_from(text: &str) -> Option<String> {
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with('=')
            || t.starts_with('{')
            || t.starts_with('|')
            || t.starts_with('!')
        {
            continue;
        }
        let cleaned = clean_wiki_markup(t);
        if cleaned.len() >= 20 {
            return Some(cleaned);
        }
    }
    None
}

/// Strip basic MediaWiki markup from a text fragment.
pub fn clean_wiki_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // [[link|text]] or [[link]] → text or link
            '[' if chars.peek() == Some(&'[') => {
                chars.next(); // consume second '['
                let inner: String = chars.by_ref().take_while(|&x| x != ']').collect();
                // consume second ']'
                if chars.peek() == Some(&']') {
                    chars.next();
                }
                let display = inner.split('|').last().unwrap_or(&inner);
                out.push_str(display.trim());
            }
            // {{template}} → skip
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                let mut depth = 2usize;
                while let Some(x) = chars.next() {
                    if x == '{' {
                        depth += 1;
                    } else if x == '}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
            }
            // '''bold''' / ''italic''
            '\'' => {
                while chars.peek() == Some(&'\'') {
                    chars.next();
                }
            }
            // <ref>...</ref> and other tags → skip tag
            '<' => {
                while let Some(x) = chars.next() {
                    if x == '>' {
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    // Collapse whitespace
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ── HTTP fetch ────────────────────────────────────────────────────────────────

/// Fetch the wikitext for an RSID page from SNPedia.
/// Returns `None` if the page does not exist.
pub async fn fetch_snpedia_wikitext(client: &Client, rsid: &str) -> Result<Option<String>> {
    // SNPedia uses title-case for page names: rs1234567 → Rs1234567
    let title = {
        let mut t = rsid.to_string();
        if let Some(first) = t.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        t
    };

    let url = format!(
        "{SNPEDIA_API}?action=query&titles={title}&prop=revisions&rvprop=content&format=json"
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .context("SNPedia HTTP request failed")?;

    if !resp.status().is_success() {
        let status = resp.status();
        anyhow::bail!("SNPedia returned {status}");
    }

    let mw: MwResponse = resp.json().await.context("parse SNPedia JSON")?;

    let pages = match mw.query.and_then(|q| Some(q.pages)) {
        Some(p) => p,
        None => return Ok(None),
    };

    for (_page_id, page) in pages {
        if page.missing.is_some() {
            return Ok(None);
        }
        if let Some(revs) = page.revisions {
            if let Some(rev) = revs.into_iter().next() {
                return Ok(rev.content);
            }
        }
    }

    Ok(None)
}

/// Fetch and parse the SNPedia summary for a single RSID.
pub async fn fetch_snpedia_summary(client: &Client, rsid: &str) -> Result<Option<String>> {
    let wikitext = fetch_snpedia_wikitext(client, rsid).await?;
    Ok(wikitext.as_deref().and_then(parse_snpedia_summary))
}

// ── Bulk downloader ───────────────────────────────────────────────────────────

/// Progress message: (rsids processed so far, total rsids).
pub type ProgressSender = mpsc::Sender<(usize, usize)>;

/// Download and persist SNPedia summaries for the given list of RSIDs.
///
/// Only fetches RSIDs that don't yet have a cached `snpedia_summary`.
/// Sends `(done, total)` progress updates after each request.
/// Returns `(fetched, total)`.
pub async fn download_snpedia_summaries(
    db_path: PathBuf,
    rsids: Vec<String>,
    progress_tx: ProgressSender,
) -> Result<(usize, usize)> {
    // Filter out already-cached entries
    let pending: Vec<String> = {
        let conn = rusqlite::Connection::open(&db_path)
            .context("open DB to check cached SNPedia summaries")?;
        rsids
            .into_iter()
            .filter(|rsid| {
                let cached: bool = conn
                    .query_row(
                        "SELECT snpedia_summary IS NOT NULL
                         FROM dna_snp_annotations WHERE rsid = ?1",
                        [rsid.as_str()],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                !cached
            })
            .collect()
    };

    let total = pending.len();
    if total == 0 {
        return Ok((0, 0));
    }

    let client = Client::builder()
        .user_agent("FamilyBook/1.0 (genetic-genealogy; SNPedia bot; contact@example.com)")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .context("build HTTP client for SNPedia")?;

    let mut done = 0usize;
    let mut fetched = 0usize;

    for rsid in &pending {
        match fetch_snpedia_summary(&client, rsid).await {
            Ok(Some(summary)) => {
                if let Ok(mut conn) = rusqlite::Connection::open(&db_path) {
                    let _ = crate::db::dna_snp_annotations::upsert_snpedia_summary(
                        &mut conn, rsid, &summary,
                    );
                    fetched += 1;
                }
            }
            Ok(None) => {} // page not found — leave null
            Err(e) => {
                eprintln!("[snpedia] error for {rsid}: {e:#}");
            }
        }

        done += 1;
        let _ = progress_tx.try_send((done, total));
        tokio::time::sleep(std::time::Duration::from_millis(REQUEST_DELAY_MS)).await;
    }

    Ok((fetched, total))
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_summary_from_template() {
        let wt = "{{Is a snp\n|rsnum=rs1234\n|summary=A common variant in BRCA1.\n|gene=BRCA1\n}}";
        let s = parse_snpedia_summary(wt).unwrap();
        assert!(s.contains("BRCA1"), "got: {s}");
    }

    #[test]
    fn extract_summary_from_section() {
        let wt = "{{Is a snp|rsnum=rs999}}\n==Summary==\nThis SNP affects eye color.\n==More==\n";
        let s = parse_snpedia_summary(wt).unwrap();
        assert!(s.contains("eye color"), "got: {s}");
    }

    #[test]
    fn clean_wiki_links() {
        let s = clean_wiki_markup("[[BRCA1]] is a [[gene|tumor suppressor gene]].");
        assert_eq!(s, "BRCA1 is a tumor suppressor gene.");
    }

    #[test]
    fn clean_wiki_bold() {
        let s = clean_wiki_markup("'''Bold''' and ''italic'' text.");
        assert_eq!(s, "Bold and italic text.");
    }

    #[test]
    fn returns_none_for_empty_wikitext() {
        let result = parse_snpedia_summary("{{Is a snp}}");
        assert!(result.is_none());
    }
}
