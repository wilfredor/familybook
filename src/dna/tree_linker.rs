//! Tree-link suggestion engine for DNA matches.
//!
//! Given a DNA match name and a kit owner, proposes up to 3 persons from the
//! family tree as likely connections and persists the decisions the user makes
//! (accept / reject / defer).

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};

use crate::db::events::utc_now;

// ── Public types ──────────────────────────────────────────────────────────────

/// A person from the family tree proposed as a link for a DNA match.
#[derive(Debug, Clone)]
pub struct TreeLinkCandidate {
    pub person_id: String,
    pub name: String,
    pub birth_year: Option<i32>,
    pub birth_place: Option<String>,
    /// 0–100 composite score (higher = better match).
    pub score: f32,
    /// Human-readable explanation of the score.
    pub reason: String,
}

// ── Scoring ───────────────────────────────────────────────────────────────────

/// Compute up to 3 tree-link candidates for the given match.
///
/// Scoring components (additive):
/// - +25 per word from `match_name` that appears in a person's name (≥3 chars).
/// - +40 if `dna_segments.ancestor_person_id` already points to this person.
/// - +10 if `dna_segments.branch_label` contains the match's reported side.
/// - +5  birth-year plausibility based on shared cM range.
pub fn suggest_tree_links(
    match_name: &str,
    person_id: &str,
    conn: &Connection,
) -> Result<Vec<TreeLinkCandidate>> {
    // ── 1. Fetch match metadata ────────────────────────────────────────────────
    let (total_cm, side): (Option<f64>, Option<String>) = conn
        .query_row(
            "SELECT total_cm, side FROM dna_matches
             WHERE person_id = ?1 AND match_name = ?2",
            params![person_id, match_name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or((None, None));

    // ── 2. Branch / ancestor info from segments ───────────────────────────────
    let mut seg_stmt = conn.prepare(
        "SELECT DISTINCT branch_label, ancestor_person_id FROM dna_segments
         WHERE person_id = ?1 AND match_name = ?2
           AND (branch_label IS NOT NULL OR ancestor_person_id IS NOT NULL)",
    )?;
    let branch_rows: Vec<(Option<String>, Option<String>)> = seg_stmt
        .query_map(params![person_id, match_name], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    let known_ancestor_ids: Vec<String> = branch_rows
        .iter()
        .filter_map(|(_, aid)| aid.clone())
        .collect();

    // ── 3. Iterate over all tree persons ──────────────────────────────────────
    let mut persons_stmt = conn.prepare(
        "SELECT person_id, name, birth_date, birth_place
         FROM persons WHERE person_id != ?1",
    )?;

    struct PersonRow {
        pid: String,
        name: Option<String>,
        birth_date: Option<String>,
        birth_place: Option<String>,
    }

    let persons: Vec<PersonRow> = persons_stmt
        .query_map(params![person_id], |r| {
            Ok(PersonRow {
                pid: r.get(0)?,
                name: r.get(1)?,
                birth_date: r.get(2)?,
                birth_place: r.get(3)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    // ── 4. Words from match name for surname overlap ───────────────────────────
    let match_words: Vec<String> = match_name
        .split_whitespace()
        .map(|w| w.to_lowercase())
        .filter(|w| w.len() >= 3)
        .collect();

    let mut candidates: Vec<TreeLinkCandidate> = Vec::new();

    for p in &persons {
        let mut score = 0.0f32;
        let mut reasons: Vec<&'static str> = Vec::new();

        let p_name_lower = p.name.as_deref().unwrap_or("").to_lowercase();

        // Surname overlap
        let name_hits = match_words
            .iter()
            .filter(|w| p_name_lower.contains(w.as_str()))
            .count();
        if name_hits > 0 {
            score += name_hits as f32 * 25.0;
            reasons.push("name overlap");
        }

        // Already linked via ancestor_person_id in segments
        if known_ancestor_ids.contains(&p.pid) {
            score += 40.0;
            reasons.push("segment linked");
        }

        // Branch / side hint
        if let Some(s) = &side {
            let s_lower = s.to_lowercase();
            for (bl, _) in &branch_rows {
                if let Some(bl) = bl {
                    let bl_lower = bl.to_lowercase();
                    if bl_lower.contains(&s_lower) || s_lower.contains(&bl_lower) {
                        score += 10.0;
                        reasons.push("branch hint");
                        break;
                    }
                }
            }
        }

        // cM plausibility bonus
        if let Some(cm) = total_cm {
            if let Some(by) = p.birth_date.as_deref().and_then(parse_year) {
                let age = 2024i32 - by;
                let in_range = (cm >= 450.0 && age >= 0 && age <= 80)
                    || (cm >= 90.0 && cm < 450.0 && age >= 20 && age <= 120);
                if in_range {
                    score += 5.0;
                    reasons.push("birth year range");
                }
            }
        }

        if score > 0.0 {
            let reason = if reasons.is_empty() {
                "no direct evidence".to_string()
            } else {
                reasons.join(", ")
            };
            candidates.push(TreeLinkCandidate {
                person_id: p.pid.clone(),
                name: p.name.clone().unwrap_or_default(),
                birth_year: p.birth_date.as_deref().and_then(parse_year),
                birth_place: p.birth_place.clone(),
                score,
                reason,
            });
        }
    }

    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    candidates.truncate(3);

    Ok(candidates)
}

// ── Persistence ───────────────────────────────────────────────────────────────

/// Save candidates to `dna_match_links` as `pending`.  Existing rows are not
/// overwritten (idempotent via `INSERT OR IGNORE`).
pub fn save_candidates(
    match_name: &str,
    person_id: &str,
    candidates: &[TreeLinkCandidate],
    conn: &Connection,
) -> Result<()> {
    let now = utc_now();
    for c in candidates {
        conn.execute(
            "INSERT OR IGNORE INTO dna_match_links
             (person_id, match_name, candidate_person_id, status, score, reason, created_at)
             VALUES (?1, ?2, ?3, 'pending', ?4, ?5, ?6)",
            params![person_id, match_name, c.person_id, c.score, c.reason, now],
        )
        .context("save tree link candidate")?;
    }
    Ok(())
}

/// Load saved candidates for a match (excludes `rejected` rows).
/// Returns `(candidate, status)` ordered by score descending.
pub fn load_saved_candidates(
    match_name: &str,
    person_id: &str,
    conn: &Connection,
) -> Result<Vec<(TreeLinkCandidate, String)>> {
    let mut stmt = conn.prepare(
        "SELECT l.candidate_person_id, p.name, p.birth_date, p.birth_place,
                l.score, l.reason, l.status
         FROM dna_match_links l
         JOIN persons p ON p.person_id = l.candidate_person_id
         WHERE l.person_id = ?1 AND l.match_name = ?2
           AND l.status != 'rejected'
         ORDER BY l.score DESC
         LIMIT 3",
    )?;

    struct Row {
        pid: String,
        name: Option<String>,
        birth_date: Option<String>,
        birth_place: Option<String>,
        score: f32,
        reason: String,
        status: String,
    }

    let rows: Vec<Row> = stmt
        .query_map(params![person_id, match_name], |r| {
            Ok(Row {
                pid: r.get(0)?,
                name: r.get(1)?,
                birth_date: r.get(2)?,
                birth_place: r.get(3)?,
                score: r.get(4)?,
                reason: r.get(5)?,
                status: r.get(6)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(rows
        .into_iter()
        .map(|row| {
            let birth_year = row.birth_date.as_deref().and_then(parse_year);
            let c = TreeLinkCandidate {
                person_id: row.pid,
                name: row.name.unwrap_or_default(),
                birth_year,
                birth_place: row.birth_place,
                score: row.score,
                reason: row.reason,
            };
            (c, row.status)
        })
        .collect())
}

/// Accept a link candidate (status → `accepted`).
pub fn accept_link(
    match_name: &str,
    person_id: &str,
    candidate_person_id: &str,
    conn: &Connection,
) -> Result<()> {
    let now = utc_now();
    // Upsert: insert if not present, otherwise update status
    conn.execute(
        "INSERT INTO dna_match_links
         (person_id, match_name, candidate_person_id, status, score, reason, created_at)
         VALUES (?1, ?2, ?3, 'accepted', 0.0, '', ?4)
         ON CONFLICT(person_id, match_name, candidate_person_id)
         DO UPDATE SET status = 'accepted'",
        params![person_id, match_name, candidate_person_id, now],
    )
    .context("accept tree link")?;
    Ok(())
}

/// Reject a link candidate (status → `rejected`).
pub fn reject_link(
    match_name: &str,
    person_id: &str,
    candidate_person_id: &str,
    conn: &Connection,
) -> Result<()> {
    conn.execute(
        "UPDATE dna_match_links SET status = 'rejected'
         WHERE person_id = ?1 AND match_name = ?2 AND candidate_person_id = ?3",
        params![person_id, match_name, candidate_person_id],
    )
    .context("reject tree link")?;
    Ok(())
}

/// Defer all pending candidates for a match (status → `deferred`).
pub fn defer_links(match_name: &str, person_id: &str, conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE dna_match_links SET status = 'deferred'
         WHERE person_id = ?1 AND match_name = ?2 AND status = 'pending'",
        params![person_id, match_name],
    )
    .context("defer tree links")?;
    Ok(())
}

/// Returns a map of `match_name` → top status (`accepted` > `pending` > `deferred`).
/// Matches with no rows are absent from the map.
pub fn load_all_statuses(person_id: &str, conn: &Connection) -> Result<HashMap<String, String>> {
    let mut stmt = conn.prepare(
        "SELECT match_name, status FROM dna_match_links
         WHERE person_id = ?1 AND status != 'rejected'",
    )?;

    let mut map: HashMap<String, String> = HashMap::new();
    let rows = stmt.query_map(params![person_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;

    for row in rows.filter_map(|r| r.ok()) {
        let (name, status) = row;
        // Priority: accepted > pending > deferred
        let entry = map.entry(name).or_insert_with(|| status.clone());
        if status == "accepted" || (*entry != "accepted" && status == "pending") {
            *entry = status;
        }
    }

    Ok(map)
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn parse_year(date_str: &str) -> Option<i32> {
    for part in date_str.split(|c: char| !c.is_ascii_digit()) {
        if part.len() == 4 {
            if let Ok(y) = part.parse::<i32>() {
                if (1000..=2100).contains(&y) {
                    return Some(y);
                }
            }
        }
    }
    None
}
