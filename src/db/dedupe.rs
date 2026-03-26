use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

// Re-export canonical implementations from the shared text module.
pub use crate::domain::text::{extract_year, normalize_for_identity as normalize_text_for_identity};

/// Convenience alias: extract year as i32 from text.
pub fn extract_year_from_text(value: &str) -> Option<i32> {
    extract_year(value)
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct DupePersonSummary {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub lifespan: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DupeCandidate {
    pub score: i64,
    pub reasons: Vec<String>,
    pub left: DupePersonSummary,
    pub right: DupePersonSummary,
}

#[derive(Debug, Serialize)]
pub struct DupeCandidateList {
    pub items: Vec<DupeCandidate>,
    pub limit: usize,
    pub offset: usize,
    pub total: usize,
    pub min_score: i64,
}

// ---------------------------------------------------------------------------
// Internal person record for scoring
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct PersonRec {
    person_id: String,
    name: String,
    gender: Option<String>,
    birth_date: Option<String>,
    death_date: Option<String>,
    lifespan: Option<String>,
    norm_key: String,
    birth_year: Option<i32>,
    death_year: Option<i32>,
}

// ---------------------------------------------------------------------------
// Main query (decomposed)
// ---------------------------------------------------------------------------

pub fn list_duplicate_candidates(
    conn: &Connection,
    limit: usize,
    min_score: i64,
    offset: usize,
) -> Result<DupeCandidateList> {
    let persons = load_persons_for_dedupe(conn)?;
    let ignored = load_ignored_pairs(conn)?;

    let groups = group_by_norm_key(&persons);
    let mut candidates = score_all_groups(&groups, &ignored, min_score);
    sort_candidates(&mut candidates);

    let total = candidates.len();
    let items = candidates.into_iter().skip(offset).take(limit).collect();

    Ok(DupeCandidateList {
        items,
        limit,
        offset,
        total,
        min_score,
    })
}

// ---------------------------------------------------------------------------
// Step 1: Load persons from DB
// ---------------------------------------------------------------------------

fn load_persons_for_dedupe(conn: &Connection) -> Result<Vec<PersonRec>> {
    let mut stmt = conn
        .prepare(
            "SELECT person_id, name, gender, birth_date, death_date, lifespan
             FROM persons
             WHERE name IS NOT NULL
             ORDER BY name, person_id",
        )
        .context("prepare list_duplicate_candidates persons")?;

    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })
        .context("query persons for dedupe")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect persons for dedupe")?;

    Ok(rows
        .into_iter()
        .map(
            |(person_id, name, gender, birth_date, death_date, lifespan)| {
                let norm_key = normalize_text_for_identity(&name);
                let birth_year = birth_date.as_deref().and_then(extract_year_from_text);
                let death_year = death_date.as_deref().and_then(extract_year_from_text);
                PersonRec {
                    person_id,
                    name,
                    gender,
                    birth_date,
                    death_date,
                    lifespan,
                    norm_key,
                    birth_year,
                    death_year,
                }
            },
        )
        .collect())
}

// ---------------------------------------------------------------------------
// Step 2: Load ignored pairs
// ---------------------------------------------------------------------------

fn load_ignored_pairs(conn: &Connection) -> Result<HashSet<(String, String)>> {
    let mut stmt = conn
        .prepare("SELECT person_id_a, person_id_b FROM duplicate_pair_ignored")
        .context("prepare load ignored pairs")?;

    let pairs = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query ignored pairs")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect ignored pairs")?
        .into_iter()
        .collect();

    Ok(pairs)
}

// ---------------------------------------------------------------------------
// Step 3: Group persons by normalized name
// ---------------------------------------------------------------------------

fn group_by_norm_key(persons: &[PersonRec]) -> HashMap<String, Vec<&PersonRec>> {
    let mut groups: HashMap<String, Vec<&PersonRec>> = HashMap::new();
    for p in persons {
        groups.entry(p.norm_key.clone()).or_default().push(p);
    }
    groups
}

// ---------------------------------------------------------------------------
// Step 4: Score all pairs within each group
// ---------------------------------------------------------------------------

fn score_all_groups(
    groups: &HashMap<String, Vec<&PersonRec>>,
    ignored: &HashSet<(String, String)>,
    min_score: i64,
) -> Vec<DupeCandidate> {
    let mut candidates = Vec::new();

    for group in groups.values() {
        if group.len() < 2 {
            continue;
        }
        for i in 0..group.len() {
            for j in i + 1..group.len() {
                if let Some(candidate) =
                    score_pair(group[i], group[j], ignored, min_score)
                {
                    candidates.push(candidate);
                }
            }
        }
    }

    candidates
}

/// Score a pair of persons and return a `DupeCandidate` if the score meets
/// the minimum threshold. Returns `None` if the pair is ignored or below
/// the threshold.
fn score_pair(
    left: &PersonRec,
    right: &PersonRec,
    ignored: &HashSet<(String, String)>,
    min_score: i64,
) -> Option<DupeCandidate> {
    // Canonical ordering for the ignore check
    let (a_id, b_id) = if left.person_id <= right.person_id {
        (&left.person_id, &right.person_id)
    } else {
        (&right.person_id, &left.person_id)
    };

    if ignored.contains(&(a_id.clone(), b_id.clone())) {
        return None;
    }

    let mut score: i64 = 45;
    let mut reasons: Vec<String> = vec!["same_name".to_string()];

    // Birth year scoring
    score_year(
        left.birth_year,
        right.birth_year,
        28,
        16,
        35,
        "birth_year",
        &mut score,
        &mut reasons,
    );

    // Death year scoring
    score_year(
        left.death_year,
        right.death_year,
        20,
        10,
        20,
        "death_year",
        &mut score,
        &mut reasons,
    );

    // Gender scoring
    if let (Some(gl), Some(gr)) = (&left.gender, &right.gender) {
        if gl == gr {
            score += 5;
            reasons.push("gender_match".to_string());
        } else {
            score -= 22;
            reasons.push("gender_mismatch".to_string());
        }
    }

    if score < min_score {
        return None;
    }
    score = score.clamp(0, 100);

    let (left_p, right_p) = if left.person_id <= right.person_id {
        (left, right)
    } else {
        (right, left)
    };

    Some(DupeCandidate {
        score,
        reasons,
        left: person_rec_to_summary(left_p),
        right: person_rec_to_summary(right_p),
    })
}

/// Shared year-scoring logic for birth and death years.
fn score_year(
    left_year: Option<i32>,
    right_year: Option<i32>,
    exact_bonus: i64,
    close_bonus: i64,
    far_penalty: i64,
    prefix: &str,
    score: &mut i64,
    reasons: &mut Vec<String>,
) {
    match (left_year, right_year) {
        (Some(ly), Some(ry)) => {
            let diff = ly.abs_diff(ry);
            if diff == 0 {
                *score += exact_bonus;
                reasons.push(format!("{prefix}_exact"));
            } else if diff <= 1 {
                *score += close_bonus;
                reasons.push(format!("{prefix}_close"));
            } else if diff >= 10 {
                *score -= far_penalty;
                reasons.push(format!("{prefix}_far"));
            }
        }
        (Some(_), None) | (None, Some(_)) => {
            *score += if prefix == "birth_year" { 4 } else { 2 };
            reasons.push(format!("{prefix}_one_only"));
        }
        (None, None) => {}
    }
}

fn person_rec_to_summary(p: &PersonRec) -> DupePersonSummary {
    DupePersonSummary {
        person_id: p.person_id.clone(),
        name: Some(p.name.clone()),
        gender: p.gender.clone(),
        birth_date: p.birth_date.clone(),
        death_date: p.death_date.clone(),
        lifespan: p.lifespan.clone(),
    }
}

// ---------------------------------------------------------------------------
// Step 5: Sort candidates
// ---------------------------------------------------------------------------

fn sort_candidates(candidates: &mut Vec<DupeCandidate>) {
    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| {
                let a_norm = normalize_text_for_identity(a.left.name.as_deref().unwrap_or(""));
                let b_norm = normalize_text_for_identity(b.left.name.as_deref().unwrap_or(""));
                a_norm.cmp(&b_norm)
            })
            .then_with(|| a.left.person_id.cmp(&b.left.person_id))
            .then_with(|| a.right.person_id.cmp(&b.right.person_id))
    });
}

// ---------------------------------------------------------------------------
// Ignore pair
// ---------------------------------------------------------------------------

pub fn ignore_duplicate_pair(
    conn: &Connection,
    person_id_a: &str,
    person_id_b: &str,
    reason: Option<&str>,
) -> Result<()> {
    // Lexicographic order
    let (a, b) = if person_id_a <= person_id_b {
        (person_id_a, person_id_b)
    } else {
        (person_id_b, person_id_a)
    };

    let now = super::events::utc_now();

    conn.execute(
        "INSERT INTO duplicate_pair_ignored(person_id_a, person_id_b, reason, created_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(person_id_a, person_id_b) DO UPDATE SET
             reason = excluded.reason,
             created_at = excluded.created_at",
        params![a, b, reason, now],
    )
    .context("upsert duplicate_pair_ignored")?;

    Ok(())
}
