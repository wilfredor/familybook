/// Kinship analysis tools for autosomal DNA genealogy.
///
/// # Relationship prediction
/// Uses the Shared cM Project v4.0 (Blaine Bettinger, 2020) median + range
/// data, mapped to the most probable single relationship per cM range.
///
/// # Triangulation groups
/// Two DNA matches are "triangulated" on a segment if they and the test-taker
/// all share an overlapping stretch of a chromosome.  Segments from multiple
/// matches are swept chromosome-by-chromosome; any interval covered by ≥ 2
/// matches is collected and merged with adjacent same-match-set intervals.
use std::collections::HashMap;

use crate::dna::analysis::{DnaMatchItem};

// ── cM → relationship table ───────────────────────────────────────────────────

/// Compact representation of one relationship category.
pub struct RelationshipTier {
    pub label:     &'static str,
    /// Lower bound of the typical shared-cM range (Shared cM Project v4).
    pub min_cm:    f64,
    /// Upper bound (open on the right for the last tier).
    pub max_cm:    f64,
    /// ARGB hex for badge colour.
    pub color_hex: u32,
}

/// Relationship tiers ordered from closest to most distant.
pub const RELATIONSHIP_TIERS: &[RelationshipTier] = &[
    RelationshipTier { label: "Hermano/a completo",                  min_cm: 2300.0, max_cm: f64::MAX, color_hex: 0xEF4444 },
    RelationshipTier { label: "Medio hermano / Abuelo / Tío",        min_cm: 1160.0, max_cm: 2299.9,   color_hex: 0xF97316 },
    RelationshipTier { label: "Primo/a 1° / Bisabuelo",              min_cm:  553.0, max_cm: 1159.9,   color_hex: 0xF59E0B },
    RelationshipTier { label: "Primo/a 1°1R / Tatarabuelo",          min_cm:  137.0, max_cm:  552.9,   color_hex: 0xEAB308 },
    RelationshipTier { label: "Primo/a 2° / 2°1R",                   min_cm:   46.0, max_cm:  136.9,   color_hex: 0x84CC16 },
    RelationshipTier { label: "Primo/a 3° o más distante",           min_cm:    7.0, max_cm:   45.9,   color_hex: 0x22C55E },
    RelationshipTier { label: "Coincidencia muy lejana / endogamia", min_cm:    0.0, max_cm:    6.9,   color_hex: 0x6B7280 },
];

/// Return the most probable relationship label for a total shared-cM value.
pub fn predict_relationship(total_cm: f64) -> &'static str {
    for tier in RELATIONSHIP_TIERS {
        if total_cm >= tier.min_cm && total_cm <= tier.max_cm {
            return tier.label;
        }
    }
    RELATIONSHIP_TIERS.last().unwrap().label
}

/// Return the colour hex for a total shared-cM value.
pub fn relationship_color(total_cm: f64) -> u32 {
    for tier in RELATIONSHIP_TIERS {
        if total_cm >= tier.min_cm && total_cm <= tier.max_cm {
            return tier.color_hex;
        }
    }
    0x6B7280
}

// ── Triangulation groups ──────────────────────────────────────────────────────

/// A chromosome region covered by two or more distinct DNA matches,
/// indicating possible IBD from a common ancestor.
#[derive(Debug, Clone)]
pub struct TriangulationGroup {
    pub chromosome:  String,
    pub start_bp:    i64,
    pub end_bp:      i64,
    /// Names of the matches that cover this region.
    pub match_names: Vec<String>,
    /// Sum of cM values from all covering segments (proxy for segment length).
    pub total_cm:    f64,
}

impl TriangulationGroup {
    /// Length of the region in Mbp.
    pub fn length_mbp(&self) -> f64 {
        (self.end_bp - self.start_bp).max(0) as f64 / 1_000_000.0
    }
}

/// Identify triangulation / shared-segment groups from a list of DNA matches.
///
/// For every chromosome the function performs a coordinate-compression sweep:
/// 1. Collect all (start, end, match_name, cm) tuples.
/// 2. Build a sorted list of all boundary positions.
/// 3. For each sub-interval between consecutive boundaries, find every match
///    whose segment spans that interval.
/// 4. Sub-intervals covered by ≥ 2 matches are emitted.
/// 5. Adjacent sub-intervals with the same match set are merged.
pub fn find_triangulation_groups(items: &[DnaMatchItem]) -> Vec<TriangulationGroup> {
    // Collect segments by chromosome.
    let mut by_chr: HashMap<String, Vec<(i64, i64, String, f64)>> = HashMap::new();
    for item in items {
        let cm = item.total_cm.unwrap_or(0.0);
        for seg in &item.segments {
            if seg.start_pos >= seg.end_pos { continue; }
            by_chr
                .entry(seg.chromosome.clone())
                .or_default()
                .push((seg.start_pos, seg.end_pos, item.match_name.clone(), seg.centimorgans.unwrap_or(cm)));
        }
    }

    let mut groups: Vec<TriangulationGroup> = Vec::new();

    // Sort chromosomes for deterministic output.
    let mut chrs: Vec<String> = by_chr.keys().cloned().collect();
    chrs.sort_by(|a, b| {
        let ia = a.parse::<i32>().unwrap_or(99);
        let ib = b.parse::<i32>().unwrap_or(99);
        ia.cmp(&ib).then_with(|| a.cmp(b))
    });

    for chr in &chrs {
        let segs = &by_chr[chr];

        // Coordinate compression.
        let mut coords: Vec<i64> = segs.iter().flat_map(|(s, e, _, _)| [*s, *e]).collect();
        coords.sort_unstable();
        coords.dedup();

        for w in coords.windows(2) {
            let (iv_s, iv_e) = (w[0], w[1]);
            if iv_s >= iv_e { continue; }

            // Matches that fully span [iv_s, iv_e].
            let covering: Vec<(&str, f64)> = segs.iter()
                .filter(|(s, e, _, _)| *s <= iv_s && *e >= iv_e)
                .map(|(_, _, name, cm)| (name.as_str(), *cm))
                .collect();

            if covering.len() < 2 { continue; }

            let mut names: Vec<String> = covering.iter().map(|(n, _)| n.to_string()).collect();
            names.sort_unstable();
            names.dedup();
            let total_cm: f64 = covering.iter().map(|(_, cm)| cm).sum();

            // Try to extend the last group if same chromosome and adjacent.
            if let Some(last) = groups.last_mut() {
                if last.chromosome == *chr
                    && last.end_bp == iv_s
                    && last.match_names == names
                {
                    last.end_bp = iv_e;
                    last.total_cm = last.total_cm.max(total_cm);
                    continue;
                }
            }

            groups.push(TriangulationGroup {
                chromosome:  chr.clone(),
                start_bp:    iv_s,
                end_bp:      iv_e,
                match_names: names,
                total_cm,
            });
        }
    }

    // Sort: most matches first, then longest region.
    groups.sort_by(|a, b| {
        b.match_names.len().cmp(&a.match_names.len())
            .then_with(|| (b.end_bp - b.start_bp).cmp(&(a.end_bp - a.start_bp)))
    });

    groups
}

// ── Summary statistics ────────────────────────────────────────────────────────

/// High-level genome-wide kinship statistics derived from match data.
#[derive(Debug, Clone)]
pub struct KinshipStats {
    pub total_matches:       usize,
    pub total_segments:      usize,
    pub total_unique_cm:     f64,   // sum of all matches' total_cm
    pub close_matches:       usize, // ≥ 553 cM (1st cousin or closer)
    pub medium_matches:      usize, // 46–552 cM
    pub distant_matches:     usize, // 7–45 cM
    pub very_distant_matches:usize, // < 7 cM
    pub tri_groups_total:    usize,
    pub tri_groups_3plus:    usize, // groups with ≥ 3 matches
}

pub fn compute_kinship_stats(items: &[DnaMatchItem], groups: &[TriangulationGroup]) -> KinshipStats {
    let total_matches  = items.len();
    let total_segments = items.iter().map(|m| m.segments.len()).sum();
    let total_unique_cm: f64 = items.iter().filter_map(|m| m.total_cm).sum();

    let close    = items.iter().filter(|m| m.total_cm.unwrap_or(0.0) >= 553.0).count();
    let medium   = items.iter().filter(|m| { let c = m.total_cm.unwrap_or(0.0); c >= 46.0 && c < 553.0 }).count();
    let distant  = items.iter().filter(|m| { let c = m.total_cm.unwrap_or(0.0); c >= 7.0  && c < 46.0  }).count();
    let very_far = items.iter().filter(|m| m.total_cm.unwrap_or(0.0) < 7.0).count();

    KinshipStats {
        total_matches,
        total_segments,
        total_unique_cm,
        close_matches: close,
        medium_matches: medium,
        distant_matches: distant,
        very_distant_matches: very_far,
        tri_groups_total: groups.len(),
        tri_groups_3plus: groups.iter().filter(|g| g.match_names.len() >= 3).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predict_relationship() {
        assert_eq!(predict_relationship(3000.0), "Hermano/a completo");
        assert_eq!(predict_relationship(1800.0), "Medio hermano / Abuelo / Tío");
        assert_eq!(predict_relationship(750.0),  "Primo/a 1° / Bisabuelo");
        assert_eq!(predict_relationship(300.0),  "Primo/a 1°1R / Tatarabuelo");
        assert_eq!(predict_relationship(90.0),   "Primo/a 2° / 2°1R");
        assert_eq!(predict_relationship(20.0),   "Primo/a 3° o más distante");
        assert_eq!(predict_relationship(3.0),    "Coincidencia muy lejana / endogamia");
    }

    #[test]
    fn test_triangulation_two_matches() {
        use crate::dna::analysis::DnaMatchSegment;
        let make_seg = |chr: &str, s: i64, e: i64| DnaMatchSegment {
            match_name: String::new(),
            chromosome: chr.to_string(),
            start_pos: s,
            end_pos: e,
            centimorgans: Some(20.0),
            ancestry: None,
            branch_side: None,
            branch_label: None,
            uploaded_at: String::new(),
        };
        let items = vec![
            DnaMatchItem {
                match_name: "Alice".to_string(),
                total_cm: Some(80.0),
                segments_count: Some(2),
                predicted_relationship: None,
                side: None,
                notes: serde_json::Value::Null,
                updated_at: String::new(),
                segments: vec![make_seg("1", 10_000_000, 50_000_000)],
            },
            DnaMatchItem {
                match_name: "Bob".to_string(),
                total_cm: Some(60.0),
                segments_count: Some(1),
                predicted_relationship: None,
                side: None,
                notes: serde_json::Value::Null,
                updated_at: String::new(),
                segments: vec![make_seg("1", 20_000_000, 40_000_000)],
            },
        ];
        let groups = find_triangulation_groups(&items);
        // The overlap [20M, 40M] on chr1 should produce at least one group.
        assert!(!groups.is_empty());
        let g = &groups[0];
        assert_eq!(g.chromosome, "1");
        assert_eq!(g.match_names.len(), 2);
    }

    #[test]
    fn test_triangulation_no_overlap() {
        use crate::dna::analysis::DnaMatchSegment;
        let make_seg = |chr: &str, s: i64, e: i64, name: &str| DnaMatchSegment {
            match_name: name.to_string(),
            chromosome: chr.to_string(),
            start_pos: s, end_pos: e,
            centimorgans: Some(10.0),
            ancestry: None, branch_side: None, branch_label: None,
            uploaded_at: String::new(),
        };
        let items = vec![
            DnaMatchItem {
                match_name: "A".to_string(), total_cm: Some(30.0), segments_count: Some(1),
                predicted_relationship: None, side: None, notes: serde_json::Value::Null,
                updated_at: String::new(),
                segments: vec![make_seg("2", 0, 10_000_000, "A")],
            },
            DnaMatchItem {
                match_name: "B".to_string(), total_cm: Some(25.0), segments_count: Some(1),
                predicted_relationship: None, side: None, notes: serde_json::Value::Null,
                updated_at: String::new(),
                segments: vec![make_seg("2", 15_000_000, 25_000_000, "B")],
            },
        ];
        let groups = find_triangulation_groups(&items);
        assert!(groups.is_empty(), "Non-overlapping segments should produce no groups");
    }
}
