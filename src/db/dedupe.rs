use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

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
// Normalization helpers
// ---------------------------------------------------------------------------

/// NFD normalize, strip combining marks, lowercase, collapse whitespace.
#[must_use]
pub fn normalize_text_for_identity(name: &str) -> String {
    // NFD decompose, drop combining marks (Unicode category M)
    let decomposed: String = name
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    // lowercase + compact whitespace
    let lower = decomposed.to_lowercase();

    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extract first 4-digit number in range 1000..=2100 from a text value.
#[must_use]
pub fn extract_year_from_text(value: &str) -> Option<i32> {
    let bytes = value.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        // Find a run of 4 digits
        if bytes[i..i + 4].iter().all(u8::is_ascii_digit) {
            let num: i32 = value[i..i + 4].parse().ok()?;
            if (1000..=2100).contains(&num) {
                // Make sure digit 5 (if present) is not a digit (so it's exactly 4)
                let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
                let after_ok = i + 4 >= bytes.len() || !bytes[i + 4].is_ascii_digit();
                if before_ok && after_ok {
                    return Some(num);
                }
            }
        }
        i += 1;
    }
    None
}

// ---------------------------------------------------------------------------
// Main query
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
pub fn list_duplicate_candidates(
    conn: &Connection,
    limit: usize,
    min_score: i64,
    offset: usize,
) -> Result<DupeCandidateList> {
    // Load all persons with non-null name
    let mut stmt = conn
        .prepare(
            "SELECT person_id, name, gender, birth_date, death_date, lifespan
             FROM persons
             WHERE name IS NOT NULL
             ORDER BY name, person_id",
        )
        .context("prepare list_duplicate_candidates persons")?;

    #[allow(clippy::items_after_statements)]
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

    let persons: Vec<PersonRec> = stmt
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
        .context("collect persons for dedupe")?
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
        .collect();

    // Load ignored pairs
    let mut ignored_stmt = conn
        .prepare("SELECT person_id_a, person_id_b FROM duplicate_pair_ignored")
        .context("prepare load ignored pairs")?;
    let ignored: std::collections::HashSet<(String, String)> = ignored_stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query ignored pairs")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect ignored pairs")?
        .into_iter()
        .collect();

    // Group by norm_key
    let mut groups: std::collections::HashMap<String, Vec<&PersonRec>> =
        std::collections::HashMap::new();
    for p in &persons {
        groups.entry(p.norm_key.clone()).or_default().push(p);
    }

    let mut candidates: Vec<DupeCandidate> = Vec::new();

    for group in groups.values() {
        if group.len() < 2 {
            continue;
        }
        for i in 0..group.len() {
            for j in i + 1..group.len() {
                let left = group[i];
                let right = group[j];

                // Lexicographic order for dedup key
                let (a_id, b_id) = if left.person_id <= right.person_id {
                    (left.person_id.clone(), right.person_id.clone())
                } else {
                    (right.person_id.clone(), left.person_id.clone())
                };

                if ignored.contains(&(a_id.clone(), b_id.clone())) {
                    continue;
                }

                let mut score: i64 = 45;
                let mut reasons: Vec<String> = vec!["same_name".to_string()];

                // Birth year scoring
                match (left.birth_year, right.birth_year) {
                    (Some(by_l), Some(by_r)) => {
                        let diff = by_l.abs_diff(by_r);
                        if diff == 0 {
                            score += 28;
                            reasons.push("birth_year_exact".to_string());
                        } else if diff <= 1 {
                            score += 16;
                            reasons.push("birth_year_close".to_string());
                        } else if diff >= 10 {
                            score -= 35;
                            reasons.push("birth_year_far".to_string());
                        }
                    }
                    (Some(_), None) | (None, Some(_)) => {
                        score += 4;
                        reasons.push("birth_year_one_only".to_string());
                    }
                    (None, None) => {}
                }

                // Death year scoring
                match (left.death_year, right.death_year) {
                    (Some(dy_l), Some(dy_r)) => {
                        let diff = (dy_l - dy_r).abs();
                        if diff == 0 {
                            score += 20;
                            reasons.push("death_year_exact".to_string());
                        } else if diff <= 1 {
                            score += 10;
                            reasons.push("death_year_close".to_string());
                        } else if diff >= 10 {
                            score -= 20;
                            reasons.push("death_year_far".to_string());
                        }
                    }
                    (Some(_), None) | (None, Some(_)) => {
                        score += 2;
                        reasons.push("death_year_one_only".to_string());
                    }
                    (None, None) => {}
                }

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
                    continue;
                }
                score = score.clamp(0, 100);

                let (left_p, right_p) = if left.person_id <= right.person_id {
                    (left, right)
                } else {
                    (right, left)
                };

                candidates.push(DupeCandidate {
                    score,
                    reasons,
                    left: DupePersonSummary {
                        person_id: left_p.person_id.clone(),
                        name: Some(left_p.name.clone()),
                        gender: left_p.gender.clone(),
                        birth_date: left_p.birth_date.clone(),
                        death_date: left_p.death_date.clone(),
                        lifespan: left_p.lifespan.clone(),
                    },
                    right: DupePersonSummary {
                        person_id: right_p.person_id.clone(),
                        name: Some(right_p.name.clone()),
                        gender: right_p.gender.clone(),
                        birth_date: right_p.birth_date.clone(),
                        death_date: right_p.death_date.clone(),
                        lifespan: right_p.lifespan.clone(),
                    },
                });
            }
        }
    }

    // Sort by (-score, norm_name, left_id, right_id)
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

    let now = chrono_now();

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

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Format as ISO-8601 UTC (approximate, seconds only)
    let (y, mo, d, h, mi, s) = epoch_to_parts(secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

#[allow(clippy::many_single_char_names)]
const fn epoch_to_parts(secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    let days = secs / 86400;
    // Gregorian calendar computation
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
    (y, mo, d, h, m, s)
}
