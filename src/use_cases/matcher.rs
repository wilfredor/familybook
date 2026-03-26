use unicode_normalization::UnicodeNormalization;

use crate::domain::dto::{DuplicateConfidence, FindDuplicatesRequest};
use crate::domain::repository::CandidateRow;

// ---------------------------------------------------------------------------
// Umbrales
// ---------------------------------------------------------------------------

const POSSIBLE_THRESHOLD: f32 = 0.40;

// Pesos de cada dimensión (deben sumar 1.0)
const WEIGHT_GIVEN_NAME: f32 = 0.22;
const WEIGHT_SURNAME: f32 = 0.18;
const WEIGHT_GENDER: f32 = 0.15;
const WEIGHT_BIRTH_YEAR: f32 = 0.30;
const WEIGHT_BIRTH_PLACE: f32 = 0.15;

// ---------------------------------------------------------------------------
// Scorer público
// ---------------------------------------------------------------------------

pub struct DuplicateMatcher;

impl DuplicateMatcher {
    /// Puntúa un candidato contra el request de búsqueda.
    /// Devuelve un valor en [0.0, 1.0].
    pub fn score(row: &CandidateRow, req: &FindDuplicatesRequest) -> f32 {
        let mut score = 0.0_f32;
        let mut weight = 0.0_f32;

        // --- Nombre propio ---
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

        // --- Apellido ---
        let req_surname = req.surname.as_deref().unwrap_or("").trim();
        let row_surname = row.surname.as_deref().unwrap_or("").trim();

        if !req_surname.is_empty() {
            weight += WEIGHT_SURNAME;
            score += WEIGHT_SURNAME * name_similarity(req_surname, row_surname);
        }

        // --- Género ---
        if let (Some(rg), Some(cg)) = (&req.gender, &row.gender) {
            weight += WEIGHT_GENDER;
            if rg.as_db_str() == cg.as_str() {
                score += WEIGHT_GENDER;
            }
        }

        // --- Año de nacimiento ---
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

        // --- Lugar de nacimiento ---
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

    /// Clasifica el score en uno de los tres niveles de confianza.
    pub fn confidence(score: f32) -> DuplicateConfidence {
        DuplicateConfidence::from_score(score)
    }

    /// Filtra una lista de candidatos descartando los de baja confianza.
    /// Ordena de mayor a menor score.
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
// Tipo intermedio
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
// Similitud de nombres
// ---------------------------------------------------------------------------

/// Similitud entre dos cadenas de nombre, ignorando mayúsculas y diacríticos.
/// Combina coincidencia de prefijo (como Jaro-Winkler) con coeficiente de Sørensen-Dice.
fn name_similarity(a: &str, b: &str) -> f32 {
    let a = normalize_text(a);
    let b = normalize_text(b);

    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }

    // Bonus de prefijo compartido (hasta 4 caracteres), peso 30 %
    let prefix_len = a
        .chars()
        .zip(b.chars())
        .take(4)
        .take_while(|(x, y)| x == y)
        .count();
    let prefix_score = prefix_len as f32 / 4.0;

    // Coeficiente de Sørensen-Dice sobre bigramas, peso 70 %
    let dice = dice_bigrams(&a, &b);

    prefix_score * 0.30 + dice * 0.70
}

/// Similitud entre dos cadenas de lugar usando Jaccard sobre tokens.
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

/// Coeficiente de Sørensen-Dice sobre el conjunto de bigramas de dos strings.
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

/// Normaliza a minúsculas sin diacríticos para comparación robusta.
fn normalize_text(s: &str) -> String {
    s.nfd()
        .filter(|c| c.is_alphabetic() || c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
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
        let r = req("Juan", "Pérez", Gender::Male, Some(1935), None);
        let c = row("Juan", "Pérez", "M", Some(1935), None);
        let score = DuplicateMatcher::score(&c, &r);
        assert!(score >= 0.70, "score={score:.2}");
        assert_eq!(
            DuplicateMatcher::confidence(score),
            DuplicateConfidence::ProbableDuplicate
        );
    }

    #[test]
    fn identical_with_diacritics_scores_high() {
        let r = req("María", "López", Gender::Female, Some(1950), None);
        let c = row("Maria", "Lopez", "F", Some(1950), None);
        let score = DuplicateMatcher::score(&c, &r);
        // Los diacríticos se normalizan: debe seguir siendo alta similitud
        assert!(score >= POSSIBLE_THRESHOLD, "score={score:.2}");
    }

    #[test]
    fn different_name_and_year_scores_below_probable() {
        // Apellido diferente + año diferente + género diferente → no debería ser probable
        let r = req("Juan", "García", Gender::Male, Some(1935), None);
        let c = row("Rosa", "Martínez", "F", Some(1890), None);
        let score = DuplicateMatcher::score(&c, &r);
        assert!(score < 0.70, "score={score:.2}");
    }

    #[test]
    fn gender_mismatch_reduces_score() {
        let r = req("Juan", "Pérez", Gender::Male, Some(1935), None);
        let c_same = row("Juan", "Pérez", "M", Some(1935), None);
        let c_diff = row("Juan", "Pérez", "F", Some(1935), None);
        let score_same = DuplicateMatcher::score(&c_same, &r);
        let score_diff = DuplicateMatcher::score(&c_diff, &r);
        assert!(score_same > score_diff, "mismo género debería puntuar más");
    }

    #[test]
    fn birth_year_off_by_one_still_scores_high() {
        let r = req("Ana", "López", Gender::Female, Some(1940), None);
        let c = row("Ana", "López", "F", Some(1941), None);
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
        assert!(score_close > score_far, "año cercano debería puntuar más");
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
            "lugar coincidente debería sumar"
        );
    }

    #[test]
    fn low_confidence_candidate_filtered_out() {
        let r = req("Juan", "Pérez", Gender::Male, Some(1935), None);
        let c = ScoredCandidate::new(row("Carlos", "García", "F", Some(1800), None), &r);
        let ranked = DuplicateMatcher::filter_and_rank(vec![c]);
        assert!(
            ranked.is_empty(),
            "candidato de baja confianza debe descartarse"
        );
    }

    #[test]
    fn filter_and_rank_orders_by_score_desc() {
        let r = req("Juan", "Pérez", Gender::Male, Some(1935), None);
        let high = ScoredCandidate::new(row("Juan", "Pérez", "M", Some(1935), None), &r);
        let mid = ScoredCandidate::new(row("Juan", "Pérez", "F", Some(1940), None), &r);
        let ranked = DuplicateMatcher::filter_and_rank(vec![mid, high]);
        assert!(ranked[0].score >= ranked[1].score);
    }
}
