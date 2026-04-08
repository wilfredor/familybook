/// Property-based tests for DNA relationship inference.
///
/// Uses proptest to verify that `calc_probabilities` behaves correctly across
/// the entire valid cM range, and that the RELATIONSHIPS table is internally
/// consistent.
use familybook::dna::relationship_calc::{RELATIONSHIPS, calc_probabilities};
use proptest::prelude::*;

// ── Structural sanity on the reference table ─────────────────────────────────

#[test]
fn all_relationships_have_positive_mean() {
    for r in RELATIONSHIPS {
        assert!(
            r.mean > 0.0,
            "relationship '{}' has non-positive mean cM: {}",
            r.name,
            r.mean
        );
    }
}

#[test]
fn all_relationships_have_ordered_bounds() {
    for r in RELATIONSHIPS {
        assert!(
            r.min <= r.mean,
            "relationship '{}': min ({}) > mean ({})",
            r.name,
            r.min,
            r.mean
        );
        assert!(
            r.mean <= r.max,
            "relationship '{}': mean ({}) > max ({})",
            r.name,
            r.mean,
            r.max
        );
    }
}

#[test]
fn relationship_names_are_unique() {
    let mut names: Vec<&str> = RELATIONSHIPS.iter().map(|r| r.name).collect();
    names.sort_unstable();
    let len_before = names.len();
    names.dedup();
    assert_eq!(
        len_before,
        names.len(),
        "duplicate relationship names found in RELATIONSHIPS table"
    );
}

// ── Property tests for calc_probabilities ────────────────────────────────────

proptest! {
    /// Any cM value in the observed range [0, 4000] must return a non-empty list.
    #[test]
    fn calc_returns_results_for_valid_cm(cm in 0.0f64..4000.0) {
        let results = calc_probabilities(cm, 0.0);
        prop_assert!(!results.is_empty(), "calc_probabilities({cm}) returned empty list");
    }

    /// All returned probabilities must be in [0, 1].
    #[test]
    fn calc_probabilities_in_unit_interval(cm in 0.0f64..4000.0) {
        for r in calc_probabilities(cm, 0.0) {
            prop_assert!(
                r.probability >= 0.0 && r.probability <= 1.0,
                "probability {} out of [0,1] for '{}' at {cm} cM",
                r.probability, r.name
            );
        }
    }

    /// The top result's probability must be the highest in the list.
    #[test]
    fn top_result_has_highest_probability(cm in 1.0f64..4000.0) {
        let results = calc_probabilities(cm, 0.0);
        prop_assume!(!results.is_empty());
        let top = results[0].probability;
        for r in &results[1..] {
            prop_assert!(
                top >= r.probability,
                "top probability {top} < {} for '{}' at {cm} cM",
                r.probability, r.name
            );
        }
    }

    /// A cM value squarely inside a relationship's [min, max] range must
    /// place that relationship in the top-3 results.
    #[test]
    fn known_relationship_appears_in_top3(idx in 0usize..20) {
        // Use the first 20 relationships (all have well-defined ranges)
        let rel = &RELATIONSHIPS[idx % RELATIONSHIPS.len()];
        // Use the mean — must be strongly ranked
        let results = calc_probabilities(rel.mean, 0.0);
        let top3_names: Vec<&str> = results.iter().take(3).map(|r| r.name).collect();
        prop_assert!(
            top3_names.contains(&rel.name),
            "relationship '{}' not in top-3 at its own mean ({} cM); top3: {:?}",
            rel.name, rel.mean, top3_names
        );
    }
}
