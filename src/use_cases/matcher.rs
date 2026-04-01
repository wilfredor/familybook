use crate::domain::dto::{DuplicateConfidence, FindDuplicatesRequest};
use crate::domain::repositories::CandidateRow;

// ---------------------------------------------------------------------------
// Thresholds
// ---------------------------------------------------------------------------

const POSSIBLE_THRESHOLD: f32 = 0.40;

// Weights for each dimension (must sum to 1.0)
const WEIGHT_GIVEN_NAME: f32 = 0.22;
const WEIGHT_SURNAME: f32 = 0.18;
const WEIGHT_GENDER: f32 = 0.15;
const WEIGHT_BIRTH_YEAR: f32 = 0.30;
const WEIGHT_BIRTH_PLACE: f32 = 0.15;

// ---------------------------------------------------------------------------
// Public scorer
// ---------------------------------------------------------------------------

pub struct DuplicateMatcher;

impl DuplicateMatcher {
    /// Scores a candidate against the search request.
    /// Returns a value in [0.0, 1.0].
    pub fn score(row: &CandidateRow, req: &FindDuplicatesRequest) -> f32 {
        let mut score = 0.0_f32;
        let mut weight = 0.0_f32;

        // --- Given name ---
        let req_given = req.given_name.as_deref().unwrap_or("").trim();
        let row_given = row
            .given_name
            .as_deref()
            .or(row.full_name.as_deref())
            .unwrap_or("")
            .trim();

        if !req_given.is_empty() {
            weight += WEIGHT_GIVEN_NAME;
            score += WEIGHT_GIVEN_NAME * name_similarity(req_given, row_given);
        }

        // --- Surname ---
        let req_surname = req.surname.as_deref().unwrap_or("").trim();
        let row_surname = row.surname.as_deref().unwrap_or("").trim();

        if !req_surname.is_empty() {
            weight += WEIGHT_SURNAME;
            score += WEIGHT_SURNAME * name_similarity(req_surname, row_surname);
        }

        // --- Gender ---
        if let (Some(rg), Some(cg)) = (&req.gender, &row.gender) {
            weight += WEIGHT_GENDER;
            if rg.as_db_str() == cg.as_str() {
                score += WEIGHT_GENDER;
            }
        }

        // --- Birth year ---
        if let (Some(req_year), Some(row_year)) = (req.birth_year, row.birth_year) {
            weight += WEIGHT_BIRTH_YEAR;
            let diff = (req_year - row_year).unsigned_abs();
            score += WEIGHT_BIRTH_YEAR
                * match diff {
                    0 => 1.00,
                    1..=2 => 0.70,
                    3..=5 => 0.35,
                    _ => 0.00,
                };
        }

        // --- Birth place ---
        let req_place = req.birth_place.as_deref().unwrap_or("").trim();
        let row_place = row.birth_place.as_deref().unwrap_or("").trim();

        if !req_place.is_empty() && !row_place.is_empty() {
            weight += WEIGHT_BIRTH_PLACE;
            score += WEIGHT_BIRTH_PLACE * place_similarity(req_place, row_place);
        }

        if weight < f32::EPSILON {
            return 0.0;
        }
        (score / weight).clamp(0.0, 1.0)
    }

    /// Classifies score into one of three confidence levels.
    pub fn confidence(score: f32) -> DuplicateConfidence {
        DuplicateConfidence::from_score(score)
    }

    /// Filters candidate list, discarding low-confidence entries.
    /// Sorts from highest to lowest score.
    pub fn filter_and_rank(mut candidates: Vec<ScoredCandidate>) -> Vec<ScoredCandidate> {
        candidates.retain(|c| c.score >= POSSIBLE_THRESHOLD);
        candidates.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        candidates
    }
}

// ---------------------------------------------------------------------------
// Intermediate type
// ---------------------------------------------------------------------------

pub struct ScoredCandidate {
    pub row: CandidateRow,
    pub score: f32,
    pub confidence: DuplicateConfidence,
}

impl ScoredCandidate {
    pub fn new(row: CandidateRow, req: &FindDuplicatesRequest) -> Self {
        let score = DuplicateMatcher::score(&row, req);
        let confidence = DuplicateMatcher::confidence(score);
        Self {
            row,
            score,
            confidence,
        }
    }
}

// ---------------------------------------------------------------------------
// Name similarity
// ---------------------------------------------------------------------------

/// Similarity between two name strings, ignoring case and diacritics.
/// Combines prefix matching (like Jaro-Winkler) with the Sorensen-Dice coefficient.
fn name_similarity(a: &str, b: &str) -> f32 {
    let a = normalize_text(a);
    let b = normalize_text(b);

    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }

    // Shared-prefix bonus (up to 4 chars), 30% weight
    let prefix_len = a
        .chars()
        .zip(b.chars())
        .take(4)
        .take_while(|(x, y)| x == y)
        .count();
    let prefix_score = prefix_len as f32 / 4.0;

    // Sorensen-Dice coefficient on bigrams, 70% weight
    let dice = dice_bigrams(&a, &b);

    prefix_score * 0.30 + dice * 0.70
}

/// Similarity between two place strings using token Jaccard.
fn place_similarity(a: &str, b: &str) -> f32 {
    let a = normalize_text(a);
    let b = normalize_text(b);

    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }

    let tokens_a: std::collections::HashSet<&str> = a
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() >= 2)
        .collect();
    let tokens_b: std::collections::HashSet<&str> = b
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() >= 2)
        .collect();

    let intersection = tokens_a.intersection(&tokens_b).count();
    let union = tokens_a.union(&tokens_b).count();

    if union == 0 {
        0.0
    } else {
        intersection as f32 / union as f32
    }
}

/// Sorensen-Dice coefficient over the set of bigrams from two strings.
fn dice_bigrams(a: &str, b: &str) -> f32 {
    let bigrams_a: std::collections::HashSet<(char, char)> = bigrams(a).collect();
    let bigrams_b: std::collections::HashSet<(char, char)> = bigrams(b).collect();

    let intersection = bigrams_a.intersection(&bigrams_b).count();
    let total = bigrams_a.len() + bigrams_b.len();

    if total == 0 {
        0.0
    } else {
        2.0 * intersection as f32 / total as f32
    }
}

fn bigrams(s: &str) -> impl Iterator<Item = (char, char)> + '_ {
    let chars: Vec<char> = s.chars().collect();
    (0..chars.len().saturating_sub(1)).map(move |i| (chars[i], chars[i + 1]))
}

/// Delegates to the canonical text normalisation in `domain::text`.
fn normalize_text(s: &str) -> String {
    crate::domain::text::normalize_for_identity(s)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::person::Gender;

    fn req(
        given: &str,
        surname: &str,
        gender: Gender,
        year: Option<i32>,
        place: Option<&str>,
    ) -> FindDuplicatesRequest {
        FindDuplicatesRequest {
            given_name: if given.is_empty() {
                None
            } else {
                Some(given.into())
            },
            surname: if surname.is_empty() {
                None
            } else {
                Some(surname.into())
            },
            gender: Some(gender),
            birth_year: year,
            birth_place: place.map(str::to_owned),
            context_person_id: None,
        }
    }

    fn row(
        given: &str,
        surname: &str,
        gender: &str,
        year: Option<i32>,
        place: Option<&str>,
    ) -> CandidateRow {
        CandidateRow {
            person_id: "GED-0000001".into(),
            full_name: Some(format!("{given} {surname}")),
            given_name: Some(given.into()),
            surname: Some(surname.into()),
            gender: Some(gender.into()),
            birth_year: year,
            birth_place: place.map(str::to_owned),
        }
    }

    #[test]
    fn identical_name_and_year_scores_probable() {
        let r = req("Juan", "Perez", Gender::Male, Some(1935), None);
        let c = row("Juan", "Perez", "M", Some(1935), None);
        let score = DuplicateMatcher::score(&c, &r);
        assert!(score >= 0.70, "score={score:.2}");
        assert_eq!(
            DuplicateMatcher::confidence(score),
            DuplicateConfidence::ProbableDuplicate
        );
    }

    #[test]
    fn identical_with_diacritics_scores_high() {
        let r = req("Maria", "Lopez", Gender::Female, Some(1950), None);
        let c = row("Maria", "Lopez", "F", Some(1950), None);
        let score = DuplicateMatcher::score(&c, &r);
        // Diacritics are normalized: similarity should remain high
        assert!(score >= POSSIBLE_THRESHOLD, "score={score:.2}");
    }

    #[test]
    fn different_name_and_year_scores_below_probable() {
        // Different surname + different year + different gender -> should not be probable
        let r = req("Juan", "Garcia", Gender::Male, Some(1935), None);
        let c = row("Rosa", "Martinez", "F", Some(1890), None);
        let score = DuplicateMatcher::score(&c, &r);
        assert!(score < 0.70, "score={score:.2}");
    }

    #[test]
    fn gender_mismatch_reduces_score() {
        let r = req("Juan", "Perez", Gender::Male, Some(1935), None);
        let c_same = row("Juan", "Perez", "M", Some(1935), None);
        let c_diff = row("Juan", "Perez", "F", Some(1935), None);
        let score_same = DuplicateMatcher::score(&c_same, &r);
        let score_diff = DuplicateMatcher::score(&c_diff, &r);
        assert!(score_same > score_diff, "same gender should score higher");
    }

    #[test]
    fn birth_year_off_by_one_still_scores_high() {
        let r = req("Ana", "Lopez", Gender::Female, Some(1940), None);
        let c = row("Ana", "Lopez", "F", Some(1941), None);
        let score = DuplicateMatcher::score(&c, &r);
        assert!(score >= POSSIBLE_THRESHOLD, "score={score:.2}");
    }

    #[test]
    fn birth_year_far_off_lowers_score() {
        let r = req("Pedro", "Ruiz", Gender::Male, Some(1900), None);
        let c_close = row("Pedro", "Ruiz", "M", Some(1902), None);
        let c_far = row("Pedro", "Ruiz", "M", Some(1950), None);
        let score_close = DuplicateMatcher::score(&c_close, &r);
        let score_far = DuplicateMatcher::score(&c_far, &r);
        assert!(score_close > score_far, "close year should score higher");
    }

    #[test]
    fn matching_place_increases_score() {
        let r_with = req(
            "Luis",
            "Vega",
            Gender::Male,
            Some(1920),
            Some("Guadalajara, Jalisco"),
        );
        let r_without = req("Luis", "Vega", Gender::Male, Some(1920), None);
        let c = row(
            "Luis",
            "Vega",
            "M",
            Some(1920),
            Some("Guadalajara, Jalisco"),
        );
        let score_with = DuplicateMatcher::score(&c, &r_with);
        let score_without = DuplicateMatcher::score(&c, &r_without);
        assert!(
            score_with >= score_without,
            "matching place should add score"
        );
    }

    #[test]
    fn low_confidence_candidate_filtered_out() {
        let r = req("Juan", "Perez", Gender::Male, Some(1935), None);
        let c = ScoredCandidate::new(row("Carlos", "Garcia", "F", Some(1800), None), &r);
        let ranked = DuplicateMatcher::filter_and_rank(vec![c]);
        assert!(
            ranked.is_empty(),
            "low confidence candidate should be discarded"
        );
    }

    #[test]
    fn filter_and_rank_orders_by_score_desc() {
        let r = req("Juan", "Perez", Gender::Male, Some(1935), None);
        let high = ScoredCandidate::new(row("Juan", "Perez", "M", Some(1935), None), &r);
        let mid = ScoredCandidate::new(row("Juan", "Perez", "F", Some(1940), None), &r);
        let ranked = DuplicateMatcher::filter_and_rank(vec![mid, high]);
        assert!(ranked[0].score >= ranked[1].score);
    }
}
