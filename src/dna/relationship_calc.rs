/// DNA relationship calculator based on the Shared cM Project v4.0 data.
///
/// Given a shared cM value, returns a ranked list of probable relationships
/// with approximate probability scores computed using a Gaussian model
/// (σ ≈ (max − min) / 4).
///
/// Reference: Blaine Bettinger, "The Shared cM Project 4.0 tool v4"
/// https://dnapainter.com/tools/sharedcmv4

// ── Data types ────────────────────────────────────────────────────────────────

/// One row from the Shared cM Project reference table.
#[derive(Debug, Clone)]
pub struct RelRange {
    /// Relationship label (display name).
    pub name: &'static str,
    /// Minimum observed cM (0 for distant relationships).
    pub min: f64,
    /// Mean / average observed cM.
    pub mean: f64,
    /// Maximum observed cM.
    pub max: f64,
    /// Approximate genealogical distance (generations from MRCA, 0 = self/twin).
    pub generations: u8,
}

/// Result of `calc_probabilities`: one candidate relationship with its score.
#[derive(Debug, Clone)]
pub struct RelCandidate {
    pub name: &'static str,
    pub min: f64,
    pub mean: f64,
    pub max: f64,
    /// Normalised probability in [0, 1].
    pub probability: f64,
    pub generations: u8,
}

// ── Reference table ───────────────────────────────────────────────────────────

/// Shared cM Project v4.0 reference data (min/mean/max in cM).
/// Sources: Blaine Bettinger 2020, DNAPainter tool v4.
pub const RELATIONSHIPS: &[RelRange] = &[
    RelRange {
        name: "Gemelos idénticos",
        min: 2600.0,
        mean: 3500.0,
        max: 4000.0,
        generations: 0,
    },
    RelRange {
        name: "Padre / Hijo/a",
        min: 2300.0,
        mean: 3550.0,
        max: 3900.0,
        generations: 1,
    },
    RelRange {
        name: "Hermanos/as completos",
        min: 1160.0,
        mean: 2550.0,
        max: 3900.0,
        generations: 2,
    },
    RelRange {
        name: "Abuelo/a – Nieto/a",
        min: 1000.0,
        mean: 1766.0,
        max: 2290.0,
        generations: 2,
    },
    RelRange {
        name: "Tío/a – Sobrino/a",
        min: 1160.0,
        mean: 1751.0,
        max: 2650.0,
        generations: 2,
    },
    RelRange {
        name: "Medio hermano/a",
        min: 500.0,
        mean: 1750.0,
        max: 2650.0,
        generations: 2,
    },
    RelRange {
        name: "Bisabuelo/a – Bisnieto/a",
        min: 200.0,
        mean: 880.0,
        max: 1580.0,
        generations: 3,
    },
    RelRange {
        name: "Medio tío/a – Medio sobrino/a",
        min: 250.0,
        mean: 877.0,
        max: 1446.0,
        generations: 3,
    },
    RelRange {
        name: "1er primo/a",
        min: 548.0,
        mean: 866.0,
        max: 1211.0,
        generations: 4,
    },
    RelRange {
        name: "Tatarabuelo/a – Tataranieto/a",
        min: 0.0,
        mean: 440.0,
        max: 790.0,
        generations: 4,
    },
    RelRange {
        name: "Medio 1er primo/a",
        min: 125.0,
        mean: 449.0,
        max: 922.0,
        generations: 4,
    },
    RelRange {
        name: "1er primo/a 1v removido",
        min: 141.0,
        mean: 449.0,
        max: 851.0,
        generations: 5,
    },
    RelRange {
        name: "2do primo/a",
        min: 46.0,
        mean: 238.0,
        max: 516.0,
        generations: 6,
    },
    RelRange {
        name: "Medio 1er primo/a 1v removido",
        min: 0.0,
        mean: 173.0,
        max: 396.0,
        generations: 5,
    },
    RelRange {
        name: "2do primo/a 1v removido",
        min: 0.0,
        mean: 122.0,
        max: 316.0,
        generations: 7,
    },
    RelRange {
        name: "Medio 2do primo/a",
        min: 0.0,
        mean: 119.0,
        max: 358.0,
        generations: 6,
    },
    RelRange {
        name: "3er primo/a",
        min: 0.0,
        mean: 74.0,
        max: 173.0,
        generations: 8,
    },
    RelRange {
        name: "1er primo/a 2v removido",
        min: 0.0,
        mean: 55.0,
        max: 173.0,
        generations: 7,
    },
    RelRange {
        name: "3er primo/a 1v removido",
        min: 0.0,
        mean: 42.0,
        max: 173.0,
        generations: 9,
    },
    RelRange {
        name: "4to primo/a",
        min: 0.0,
        mean: 35.0,
        max: 173.0,
        generations: 10,
    },
    RelRange {
        name: "2do primo/a 2v removido",
        min: 0.0,
        mean: 29.0,
        max: 173.0,
        generations: 8,
    },
];

// ── Probability calculation ────────────────────────────────────────────────────

/// Score a single relationship for an observed `cm` value using a Gaussian model.
///
/// σ is approximated as (max − min) / 4 so that ≈ 95% of observations fall
/// within [min, max].  For distant relationships where min = 0 we use max / 2.5
/// as σ (slightly wider to reflect the long right tail).
fn gaussian_score(rel: &RelRange, cm: f64) -> f64 {
    let range = rel.max - rel.min;
    let sigma = if range < 1.0 {
        // Degenerate range – fallback
        50.0_f64
    } else if rel.min < 1.0 {
        rel.max / 2.5
    } else {
        range / 4.0
    };
    let diff = cm - rel.mean;
    (-0.5 * (diff / sigma).powi(2)).exp()
}

/// Compute probable relationships for a given shared cM value.
///
/// Returns all relationships ordered by descending probability.
/// Relationships with a normalised probability below `min_prob` are excluded.
pub fn calc_probabilities(cm: f64, min_prob: f64) -> Vec<RelCandidate> {
    // Score every relationship.
    let mut scored: Vec<(f64, &RelRange)> = RELATIONSHIPS
        .iter()
        .map(|rel| (gaussian_score(rel, cm), rel))
        .collect();

    // Sort descending by score.
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    // Normalise: sum of all scores → 1.0
    let total: f64 = scored.iter().map(|(s, _)| s).sum();
    if total == 0.0 {
        return Vec::new();
    }

    scored
        .into_iter()
        .map(|(score, rel)| RelCandidate {
            name: rel.name,
            min: rel.min,
            mean: rel.mean,
            max: rel.max,
            probability: score / total,
            generations: rel.generations,
        })
        .filter(|c| c.probability >= min_prob)
        .collect()
}

/// Return expected cM range for a relationship name (exact match).
pub fn range_for_name(name: &str) -> Option<&'static RelRange> {
    RELATIONSHIPS.iter().find(|r| r.name == name)
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_cousin_range() {
        // 866 cM is the mean for 1st cousin → should be the top hit
        let results = calc_probabilities(866.0, 0.0);
        assert!(!results.is_empty());
        assert_eq!(results[0].name, "1er primo/a");
    }

    #[test]
    fn parent_child_range() {
        let results = calc_probabilities(3500.0, 0.0);
        let top = &results[0];
        // Twins (mean 3500) and parent/child (mean 3550) are both plausible
        assert!(top.name == "Gemelos idénticos" || top.name == "Padre / Hijo/a");
    }

    #[test]
    fn distant_match_low_cm() {
        let results = calc_probabilities(50.0, 0.001);
        // Should include 3rd/4th cousin range
        assert!(
            results.iter().any(|c| c.name.contains("3er")
                || c.name.contains("4to")
                || c.name.contains("2do"))
        );
    }

    #[test]
    fn probabilities_sum_close_to_one() {
        let results = calc_probabilities(400.0, 0.0);
        let sum: f64 = results.iter().map(|c| c.probability).sum();
        assert!((sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn range_lookup() {
        let r = range_for_name("1er primo/a").unwrap();
        assert_eq!(r.mean, 866.0);
    }
}
