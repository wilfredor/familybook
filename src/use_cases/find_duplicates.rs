use anyhow::{Context, Result};

use super::matcher::{DuplicateMatcher, ScoredCandidate};
use crate::domain::dto::{DuplicateCandidate, FindDuplicatesRequest};
use crate::domain::repositories::PersonRepository;

/// Maximum candidate count to evaluate from the DB.
const CANDIDATE_FETCH_LIMIT: u32 = 60;

/// Finds existing people that could be the same as the one being created.
///
/// - Consulta hasta `CANDIDATE_FETCH_LIMIT` registros por nombre.
/// - Scores each one with `DuplicateMatcher::score`.
/// - Discards low-confidence ones (score < 0.40).
/// - Returns sorted from highest to lowest score.
///
/// # Dependency Inversion
///
/// Accepts any `PersonRepository` implementation instead of a concrete
/// database connection, making this function testable with mock repositories.
pub fn find_potential_duplicates(
    repo: &impl PersonRepository,
    req: &FindDuplicatesRequest,
) -> Result<Vec<DuplicateCandidate>> {
    let raw = repo
        .find_name_candidates(
            req.given_name.as_deref(),
            req.surname.as_deref(),
            CANDIDATE_FETCH_LIMIT,
        )
        .context("query name candidates for duplicate search")?;

    let scored: Vec<ScoredCandidate> = raw
        .into_iter()
        .map(|row| ScoredCandidate::new(row, req))
        .collect();

    let ranked = DuplicateMatcher::filter_and_rank(scored);

    let candidates = ranked
        .into_iter()
        .map(|sc| DuplicateCandidate {
            person_id: sc.row.person_id,
            full_name: sc.row.full_name.unwrap_or_default(),
            gender: sc.row.gender.unwrap_or_default(),
            birth_display: sc.row.birth_year.map(|y| y.to_string()),
            death_display: None,
            context_note: None,
            score: sc.score,
            confidence: sc.confidence,
        })
        .collect();

    Ok(candidates)
}
