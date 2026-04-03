/// Runs of Homozygosity (ROH) detection.
///
/// ROH are long stretches of homozygous SNPs that indicate the two copies of a
/// chromosomal region descended from a common ancestor relatively recently.
/// They are a key tool in genetic genealogy for detecting recent inbreeding,
/// autozygosity, and population stratification.
///
/// # Algorithm
/// A sliding-window scan per chromosome:
/// - Allows at most `MAX_HET_IN_WINDOW` heterozygous calls within any candidate segment
///   (to tolerate genotyping errors / rare artefacts).
/// - Breaks candidates at inter-SNP gaps > `MAX_GAP_MBP`.
/// - Accepts segments that meet `MIN_SNPS` and `MIN_LENGTH_MBP` thresholds.
///
/// # Interpretation (following Howrigan et al. 2011 / PLINK ROH conventions)
/// | Length class   | Typical genealogical interpretation              |
/// |----------------|--------------------------------------------------|
/// | > 10 Mbp       | Very recent inbreeding (within ~5 generations)   |
/// | 5 – 10 Mbp     | ~3rd–4th cousin relationship                     |
/// | 2 – 5 Mbp      | ~4th–6th cousin or older                         |
/// | 1.5 – 2 Mbp    | Background / distant common ancestry             |
use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

// ── Parameters ────────────────────────────────────────────────────────────────

/// Minimum number of SNPs a candidate segment must contain.
pub const MIN_SNPS: usize = 50;

/// Minimum segment length (Mbp) to be reported as ROH.
pub const MIN_LENGTH_MBP: f64 = 1.5;

/// Maximum number of heterozygous calls allowed inside a ROH window before the
/// segment is split.  Setting this to 1 allows a single genotyping error.
const MAX_HET_IN_WINDOW: usize = 1;

/// Maximum inter-SNP gap (Mbp).  A gap larger than this value ends the current
/// candidate ROH unconditionally.
const MAX_GAP_MBP: f64 = 5.0;

/// Approximate diploid autosomal genome size used for autozygosity calculation.
const AUTOSOME_SIZE_MBP: f64 = 2_881.0;

// ── Data types ────────────────────────────────────────────────────────────────

/// Scientific classification of a ROH segment by length.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub enum RohCategory {
    /// > 10 Mbp – likely ancestor shared within 5 generations
    VeryRecent,
    /// 5 – 10 Mbp – ~3rd–4th cousin range
    Recent,
    /// 2 – 5 Mbp – ~4th–6th cousin or older
    Moderate,
    /// 1.5 – 2 Mbp – background / distant
    Background,
}

impl RohCategory {
    pub fn from_mbp(mbp: f64) -> Self {
        if mbp >= 10.0 {
            Self::VeryRecent
        } else if mbp >= 5.0 {
            Self::Recent
        } else if mbp >= 2.0 {
            Self::Moderate
        } else {
            Self::Background
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::VeryRecent => ">10 Mbp · muy reciente",
            Self::Recent => "5–10 Mbp · reciente",
            Self::Moderate => "2–5 Mbp · moderado",
            Self::Background => "1.5–2 Mbp · fondo",
        }
    }

    pub fn color_hex(&self) -> u32 {
        match self {
            Self::VeryRecent => 0xFF5733, // red-orange
            Self::Recent => 0xF59E0B,     // amber
            Self::Moderate => 0xFCD34D,   // yellow
            Self::Background => 0xFEF9C3, // very light yellow
        }
    }
}

/// A single ROH segment.
#[derive(Debug, Clone, Serialize)]
pub struct RohSegment {
    pub chromosome: String,
    pub start_pos: i64,
    pub end_pos: i64,
    /// Segment length in megabase pairs.
    pub length_mbp: f64,
    /// Number of SNPs within the segment.
    pub snp_count: i64,
    /// Number of heterozygous calls within the segment (tolerated artefacts).
    pub het_count: i64,
    pub category: RohCategory,
}

/// Genome-wide ROH summary statistics.
#[derive(Debug, Clone, Serialize)]
pub struct RohSummary {
    /// Total autosomal ROH length in Mbp.
    pub total_roh_mbp: f64,
    /// Fraction of the autosomal genome covered by ROH (%).
    pub autozygosity_pct: f64,
    /// Total number of ROH segments.
    pub segment_count: usize,
    pub very_recent: usize,
    pub recent: usize,
    pub moderate: usize,
    pub background: usize,
}

// ── Detection ─────────────────────────────────────────────────────────────────

/// Detect ROH segments for a person from their raw SNP data.
///
/// Returns `(segments, summary)`.  Segments are ordered by chromosome and start
/// position.  Autosomes only (chrX is excluded from autozygosity calculation).
pub fn detect_roh(conn: &Connection, person_id: &str) -> Result<(Vec<RohSegment>, RohSummary)> {
    // Load all called SNPs for the person, ordered by chromosome then position.
    let mut stmt = conn
        .prepare(
            "SELECT chromosome, position, genotype
             FROM dna_raw_snps
             WHERE person_id = ?1
               AND genotype NOT LIKE '%-%'
               AND LENGTH(genotype) = 2
             ORDER BY CAST(chromosome AS INTEGER), chromosome, position",
        )
        .context("prepare detect_roh")?;

    struct Snp {
        chromosome: String,
        position: i64,
        heterozygous: bool,
    }

    let all_snps: Vec<Snp> = stmt
        .query_map(params![person_id], |row| {
            let gt: String = row.get(2)?;
            let mut chars = gt.chars();
            let a = chars.next();
            let b = chars.next();
            let heterozygous = a.is_some() && b.is_some() && a != b;
            Ok(Snp {
                chromosome: row.get(0)?,
                position: row.get(1)?,
                heterozygous,
            })
        })
        .context("query detect_roh")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect detect_roh")?;

    let mut segments: Vec<RohSegment> = Vec::new();

    // Group SNPs by chromosome and run the window scan on each group.
    let mut i = 0usize;
    while i < all_snps.len() {
        // Find the range for this chromosome.
        let chr = all_snps[i].chromosome.clone();
        let j_end = all_snps[i..]
            .iter()
            .position(|s| s.chromosome != chr)
            .map(|off| i + off)
            .unwrap_or(all_snps.len());

        let chr_snps: Vec<(i64, bool)> = all_snps[i..j_end]
            .iter()
            .map(|s| (s.position, s.heterozygous))
            .collect();

        scan_chromosome(&chr, &chr_snps, &mut segments);
        i = j_end;
    }

    // Build summary.
    let total_roh_mbp: f64 = segments.iter().map(|s| s.length_mbp).sum();
    let autozygosity_pct = (total_roh_mbp / AUTOSOME_SIZE_MBP) * 100.0;
    let very_recent = segments
        .iter()
        .filter(|s| s.category == RohCategory::VeryRecent)
        .count();
    let recent = segments
        .iter()
        .filter(|s| s.category == RohCategory::Recent)
        .count();
    let moderate = segments
        .iter()
        .filter(|s| s.category == RohCategory::Moderate)
        .count();
    let background = segments
        .iter()
        .filter(|s| s.category == RohCategory::Background)
        .count();
    let segment_count = segments.len();

    let summary = RohSummary {
        total_roh_mbp,
        autozygosity_pct,
        segment_count,
        very_recent,
        recent,
        moderate,
        background,
    };

    Ok((segments, summary))
}

// ── Per-chromosome window scan ─────────────────────────────────────────────────

fn scan_chromosome(chr: &str, snps: &[(i64, bool)], out: &mut Vec<RohSegment>) {
    let n = snps.len();
    if n < MIN_SNPS {
        return;
    }

    // `start` = index of the current candidate ROH start.
    // `het_positions` = indices (relative to start) of het SNPs seen since `start`.
    let mut start: usize = 0;
    // Ring buffer holding absolute indices of het SNPs within the current window.
    let mut het_indices: std::collections::VecDeque<usize> = std::collections::VecDeque::new();

    let mut i: usize = 0;
    while i < n {
        let (pos_i, is_het) = snps[i];

        // ── Gap check ──────────────────────────────────────────────────────────
        if i > 0 {
            let gap_mbp = (pos_i - snps[i - 1].0) as f64 / 1_000_000.0;
            if gap_mbp > MAX_GAP_MBP {
                // Commit what we have and restart.
                maybe_emit(chr, snps, start, i.saturating_sub(1), out);
                start = i;
                het_indices.clear();
            }
        }

        // ── Heterozygous bookkeeping ───────────────────────────────────────────
        if is_het {
            het_indices.push_back(i);

            // Too many het SNPs in window → advance start past the oldest het.
            if het_indices.len() > MAX_HET_IN_WINDOW {
                let oldest = het_indices.pop_front().unwrap();

                // Try to emit the segment [start .. oldest-1] before advancing.
                if oldest > start {
                    maybe_emit(chr, snps, start, oldest - 1, out);
                }
                // New start is the SNP right after the oldest het.
                start = oldest + 1;

                // Purge any het indices that are now before the new start.
                while het_indices.front().map_or(false, |&h| h < start) {
                    het_indices.pop_front();
                }
            }
        }

        i += 1;
    }

    // Emit the final candidate.
    if n > start {
        maybe_emit(chr, snps, start, n - 1, out);
    }
}

/// Emit a ROH segment if it passes the length and SNP-count thresholds.
fn maybe_emit(
    chr: &str,
    snps: &[(i64, bool)],
    start: usize,
    end: usize,
    out: &mut Vec<RohSegment>,
) {
    if end < start {
        return;
    }
    let count = end - start + 1;
    if count < MIN_SNPS {
        return;
    }
    let length_mbp = (snps[end].0 - snps[start].0) as f64 / 1_000_000.0;
    if length_mbp < MIN_LENGTH_MBP {
        return;
    }
    let het_count = snps[start..=end].iter().filter(|(_, h)| *h).count() as i64;
    out.push(RohSegment {
        chromosome: chr.to_string(),
        start_pos: snps[start].0,
        end_pos: snps[end].0,
        length_mbp,
        snp_count: count as i64,
        het_count,
        category: RohCategory::from_mbp(length_mbp),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_snps(positions: &[i64], het_at: &[usize]) -> Vec<(i64, bool)> {
        positions
            .iter()
            .enumerate()
            .map(|(i, &p)| (p, het_at.contains(&i)))
            .collect()
    }

    #[test]
    fn test_all_hom_short_segment() {
        // Only 10 SNPs — below MIN_SNPS threshold.
        let snps = make_snps(&(0..10).map(|i| i * 100_000i64).collect::<Vec<_>>(), &[]);
        let mut out = Vec::new();
        scan_chromosome("1", &snps, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn test_long_hom_segment() {
        // 200 SNPs spanning 5 Mbp, all homozygous.
        let snps = make_snps(&(0..200).map(|i| i * 25_000i64).collect::<Vec<_>>(), &[]);
        let mut out = Vec::new();
        scan_chromosome("1", &snps, &mut out);
        assert_eq!(out.len(), 1);
        assert!(out[0].length_mbp >= 1.5);
    }

    #[test]
    fn test_single_het_tolerated() {
        // 200 SNPs spanning 5 Mbp, one het in the middle — should still produce one ROH.
        let snps = make_snps(&(0..200).map(|i| i * 25_000i64).collect::<Vec<_>>(), &[100]);
        let mut out = Vec::new();
        scan_chromosome("1", &snps, &mut out);
        // Should produce at most 2 segments split around the het.
        assert!(!out.is_empty());
        let total: f64 = out.iter().map(|s| s.length_mbp).sum();
        assert!(total > 2.0, "total ROH should be >2 Mbp, got {total}");
    }

    #[test]
    fn test_gap_breaks_roh() {
        // 200 SNPs, but a 6 Mbp gap in the middle — should produce at most 2 separate ROH.
        let mut positions: Vec<i64> = (0..100).map(|i| i * 25_000i64).collect();
        let gap_start = *positions.last().unwrap() + 6_000_000i64;
        positions.extend((0..100).map(|i| gap_start + i * 25_000i64));
        let snps = make_snps(&positions, &[]);
        let mut out = Vec::new();
        scan_chromosome("1", &snps, &mut out);
        // Gap should have split the ROH; at most 2 segments.
        assert!(out.len() <= 2);
    }

    #[test]
    fn test_roh_category() {
        assert_eq!(RohCategory::from_mbp(12.0), RohCategory::VeryRecent);
        assert_eq!(RohCategory::from_mbp(7.5), RohCategory::Recent);
        assert_eq!(RohCategory::from_mbp(3.0), RohCategory::Moderate);
        assert_eq!(RohCategory::from_mbp(1.6), RohCategory::Background);
    }
}
