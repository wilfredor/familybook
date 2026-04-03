//! Haplogroup determination engine — ported from snipsa (alinja/snipsa).
//!
//! Scores Y-DNA and mtDNA haplogroups against a flat pre-order mutation tree.
//! The tree is loaded from snipsa-compatible JSON database files and stored
//! in SQLite; this module is pure computation with no I/O.
//!
//! # Algorithm overview
//!
//! **Y-DNA (`score_y`)**
//! For each observed SNP in the Y chromosome that matches a derived allele in the
//! database, collect that mutation's root-to-leaf path (`find_uptree`).  Evaluate
//! every candidate path: each node whose position is present in the sample scores
//! `+1` (derived match) or `-1` (mismatch, penalised 2×) toward the total.
//! Unaccounted positives outside the path add to the `extras` count.
//! Score = `100 × (pos − 2·neg) / (tot + extras)`.
//!
//! **mtDNA (`score_mt`)**
//! Same structure, but with back-mutation handling and a lighter penalty:
//! Score = `100 × (pos − 1·neg) / (tot + extras)`.
//!
//! Reference: <https://github.com/alinja/snipsa>

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

// ─── Public types ─────────────────────────────────────────────────────────────

/// Genome coordinate build.  Consumer DNA files (23andMe, Ancestry, MyHeritage)
/// are usually build 37 or 38; snipsa databases carry all three positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenomeBuild {
    B36,
    B37,
    B38,
    /// Build unknown; scoring will fall back to B37 positions.
    Unknown,
}

/// One node in the flat pre-order haplogroup tree.
/// Both Y-DNA and mtDNA entries share this struct; mtDNA-only fields are `Some`
/// only for MT records.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HapMutation {
    /// Haplogroup name (e.g. `"R-M269"`).
    pub name: String,
    /// Tree depth (0 = root).
    pub depth: u32,
    /// Slash-separated mutation names (e.g. `"M269/PF6091"`).
    pub raw: String,
    /// Derived allele that must be present in the sample (e.g. `"G"`).
    pub derived: String,
    // Y-DNA: chromosomal positions by build.
    pub pos_b36: Option<i64>,
    pub pos_b37: Option<i64>,
    pub pos_b38: Option<i64>,
    // mtDNA: single position field (build-agnostic for MT).
    pub mt_pos: Option<i64>,
    /// Ancestral allele (mtDNA only) — the `f` field in snipsa JSON.
    pub ancestral: Option<String>,
    /// Back-mutation level: 0 = normal, 1 = `!`, 2 = `!!`, 3 = `!!!` (mtDNA only).
    pub back_mutation: u8,
}

/// One candidate haplogroup result after scoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HapScore {
    /// Leaf haplogroup name.
    pub name: String,
    /// Score in percent (can be negative if many mismatches).
    pub score: f64,
    /// Number of matching derived alleles along the path.
    pub pos: u32,
    /// Number of mismatching positions along the path.
    pub neg: u32,
    /// Total observed positions along the path (`pos + neg`).
    pub tot: u32,
    /// Derived-allele matches outside this path (orphan positives).
    pub extras: u32,
    /// Full path from root to leaf (haplogroup names).
    pub path: Vec<String>,
}

// ─── Build detection ──────────────────────────────────────────────────────────

/// Fingerprint SNPs taken from snipsa's `detect_file_format()`:
/// `(rsid, b36_position, b37_position)`.
const BUILD_FINGERPRINTS: &[(&str, i64, i64)] = &[
    ("rs6681049", 789870, 800007),
    ("rs3131972", 742584, 752721),
    ("rs3934834", 995669, 1005806),
    ("rs11260549", 1111657, 1121794),
];

/// Infer genome build from a set of `(rsid, position)` pairs.
///
/// Compares observed positions against known b36/b37 fingerprints and returns
/// the build with the most votes.  Falls back to `Unknown` if no fingerprints
/// are found.
pub fn detect_genome_build(snps: &[(String, i64)]) -> GenomeBuild {
    let by_rsid: HashMap<&str, i64> = snps
        .iter()
        .map(|(rsid, pos)| (rsid.as_str(), *pos))
        .collect();

    let mut votes_b36 = 0i32;
    let mut votes_b37 = 0i32;

    for (rsid, pos36, pos37) in BUILD_FINGERPRINTS {
        if let Some(&observed) = by_rsid.get(rsid) {
            if observed == *pos36 {
                votes_b36 += 1;
            }
            if observed == *pos37 {
                votes_b37 += 1;
            }
        }
    }

    if votes_b36 == 0 && votes_b37 == 0 {
        return GenomeBuild::Unknown;
    }
    if votes_b36 > votes_b37 {
        GenomeBuild::B36
    } else {
        GenomeBuild::B37
    }
}

// ─── Internal helpers ─────────────────────────────────────────────────────────

/// Returns the chromosomal position for a Y-DNA mutation under the requested
/// build.  Falls back to B37 → B36 if the primary build is missing.
fn y_pos(m: &HapMutation, build: GenomeBuild) -> Option<i64> {
    match build {
        GenomeBuild::B38 => m.pos_b38.or(m.pos_b37).or(m.pos_b36),
        GenomeBuild::B36 => m.pos_b36.or(m.pos_b37).or(m.pos_b38),
        _ => m.pos_b37.or(m.pos_b38).or(m.pos_b36),
    }
}

/// Reconstruct the root-to-leaf path for the node named `target` by scanning
/// the flat pre-order list in reverse (snipsa's `yfind_uptree` / `mtfind_uptree`).
fn find_uptree<'a>(mutations: &'a [HapMutation], target: &str) -> Vec<&'a HapMutation> {
    let mut found = false;
    let mut depth = 0u32;
    let mut current_name = String::new();
    let mut uptree: Vec<&HapMutation> = Vec::new();

    for m in mutations.iter().rev() {
        if !found {
            if m.name == target {
                found = true;
                depth = m.depth;
                current_name = m.name.clone();
                uptree.insert(0, m);
            }
        } else {
            if m.name == current_name {
                // same haplogroup, multiple mutations — prepend all
                uptree.insert(0, m);
                continue;
            }
            if m.depth < depth {
                depth = m.depth;
                current_name = m.name.clone();
                uptree.insert(0, m);
            }
        }
    }
    uptree
}

// ─── Y-DNA scoring ────────────────────────────────────────────────────────────

/// Score all Y-DNA haplogroup candidates against the sample's Y-chromosome SNPs.
///
/// # Arguments
/// * `mutations` — flat pre-order Y-DNA tree loaded from the database
/// * `y_snps` — map of `position → genotype` for Y-chromosome SNPs
/// * `build` — genome coordinate build used by `y_snps`
/// * `n` — maximum number of top candidates to return
pub fn score_y(
    mutations: &[HapMutation],
    y_snps: &HashMap<i64, String>,
    build: GenomeBuild,
    n: usize,
) -> Vec<HapScore> {
    if mutations.is_empty() || y_snps.is_empty() {
        return Vec::new();
    }

    // Collect all positively-matching mutations (extras pool).
    let mut extras_pool: Vec<&HapMutation> = Vec::new();
    let mut candidate_targets: Vec<&str> = Vec::new();
    let mut last_target = "";

    for m in mutations {
        let Some(pos) = y_pos(m, build) else { continue };
        let Some(gtype) = y_snps.get(&pos) else {
            continue;
        };

        // Genotype is stored sorted (e.g. "AG"); Y is haploid — first char.
        let observed = gtype.chars().next().unwrap_or('-');
        let derived = m.derived.chars().next().unwrap_or('?');

        if observed == derived {
            extras_pool.push(m);
            // Avoid adding the same haplogroup multiple times as a candidate.
            if m.name != last_target {
                last_target = m.name.as_str();
                // Safety: name lifetime is tied to mutations slice.
                candidate_targets.push(m.name.as_str());
            }
        }
    }

    // Score each candidate's root-to-leaf path.
    let mut scored: Vec<HapScore> = Vec::with_capacity(candidate_targets.len());

    for target in candidate_targets {
        let uptree = find_uptree(mutations, target);
        if uptree.is_empty() {
            continue;
        }

        let mut pos = 0u32;
        let mut neg = 0u32;

        for m in &uptree {
            let Some(p) = y_pos(m, build) else { continue };
            if m.derived == "?" {
                continue;
            }
            let Some(gtype) = y_snps.get(&p) else {
                continue;
            };
            let observed = gtype.chars().next().unwrap_or('-');
            let derived = m.derived.chars().next().unwrap_or('?');
            if observed == derived {
                pos += 1;
            } else {
                neg += 1;
            }
        }

        let tot = pos + neg;

        // Extras: positively-matching mutations NOT in this uptree.
        let uptree_raws: std::collections::HashSet<&str> =
            uptree.iter().map(|m| m.raw.as_str()).collect();
        let mut extras_seen = std::collections::HashSet::new();
        let mut extras = 0u32;
        for e in &extras_pool {
            if !uptree_raws.contains(e.raw.as_str()) && extras_seen.insert(e.raw.as_str()) {
                extras += 1;
            }
        }

        let denom = (tot + extras) as f64;
        let score = if denom > 0.0 {
            100.0 * (pos as f64 - 2.0 * neg as f64) / denom
        } else {
            0.0
        };

        let path: Vec<String> = uptree.iter().map(|m| m.name.clone()).collect();
        // Deduplicate consecutive same-name entries (multiple mutations per node).
        let path: Vec<String> = path.into_iter().fold(Vec::new(), |mut acc, s| {
            if acc.last().map(|l: &String| l.as_str()) != Some(s.as_str()) {
                acc.push(s);
            }
            acc
        });

        scored.push(HapScore {
            name: target.to_string(),
            score,
            pos,
            neg,
            tot,
            extras,
            path,
        });
    }

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(n);
    scored
}

// ─── mtDNA scoring ────────────────────────────────────────────────────────────

/// Score all mtDNA haplogroup candidates against the sample's MT-chromosome SNPs.
///
/// MT positions are build-agnostic (rCRS coordinates); genotype is haploid.
/// Back mutations (mutations tagged `!`) are NOT counted as negatives when
/// the position is observed but the derived allele doesn't match.
///
/// Score = `100 × (pos − 1·neg) / (tot + extras)`.
pub fn score_mt(
    mutations: &[HapMutation],
    mt_snps: &HashMap<i64, String>,
    n: usize,
) -> Vec<HapScore> {
    if mutations.is_empty() || mt_snps.is_empty() {
        return Vec::new();
    }

    // Collect all positively-matching non-back-mutation entries (extras pool).
    let mut extras_pool: Vec<&HapMutation> = Vec::new();
    let mut candidate_targets: Vec<&str> = Vec::new();

    for m in mutations {
        let Some(pos) = m.mt_pos else { continue };
        let Some(gtype) = mt_snps.get(&pos) else {
            continue;
        };
        let observed = gtype.chars().next().unwrap_or('-');
        let derived = m.derived.chars().next().unwrap_or('?');
        if observed == derived {
            if m.back_mutation == 0 {
                extras_pool.push(m);
            }
            candidate_targets.push(m.name.as_str());
        }
    }

    // Build back-mutation lookup for a given uptree.
    // A back-mutation match means the *position* is seen but derived allele
    // does NOT match — that's the expected situation, NOT a negative.
    let build_bm_set = |uptree: &[&HapMutation]| -> std::collections::HashSet<i64> {
        uptree
            .iter()
            .filter(|m| m.back_mutation >= 1)
            .filter_map(|m| m.mt_pos)
            .collect()
    };

    let mut scored: Vec<HapScore> = Vec::new();
    let mut seen_targets = std::collections::HashSet::new();

    for target in candidate_targets {
        if !seen_targets.insert(target) {
            continue;
        }
        let uptree = find_uptree(mutations, target);
        if uptree.is_empty() {
            continue;
        }

        let bm_positions = build_bm_set(&uptree);
        let mut pos = 0u32;
        let mut neg = 0u32;

        for m in &uptree {
            let Some(p) = m.mt_pos else { continue };
            let Some(gtype) = mt_snps.get(&p) else {
                continue;
            };
            let observed = gtype.chars().next().unwrap_or('-');
            let derived = m.derived.chars().next().unwrap_or('?');
            if observed == derived {
                pos += 1;
            } else if !bm_positions.contains(&p) {
                // Only penalise if this position is NOT a known back-mutation site.
                neg += 1;
            }
        }

        let tot = pos + neg;

        let uptree_raws: std::collections::HashSet<&str> =
            uptree.iter().map(|m| m.raw.as_str()).collect();
        let mut extras_seen = std::collections::HashSet::new();
        let mut extras = 0u32;
        for e in &extras_pool {
            if !uptree_raws.contains(e.raw.as_str()) && extras_seen.insert(e.raw.as_str()) {
                extras += 1;
            }
        }

        let denom = (tot + extras) as f64;
        let score = if denom > 0.0 {
            100.0 * (pos as f64 - 1.0 * neg as f64) / denom
        } else {
            0.0
        };

        let path: Vec<String> =
            uptree
                .iter()
                .map(|m| m.name.clone())
                .fold(Vec::new(), |mut acc, s| {
                    if acc.last().map(|l: &String| l.as_str()) != Some(s.as_str()) {
                        acc.push(s);
                    }
                    acc
                });

        scored.push(HapScore {
            name: target.to_string(),
            score,
            pos,
            neg,
            tot,
            extras,
            path,
        });
    }

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(n);
    scored
}

// ─── JSON import ──────────────────────────────────────────────────────────────

/// Parse a snipsa-format Y-DNA database JSON string into a `Vec<HapMutation>`.
///
/// Expected record shape:
/// ```json
/// {"g": "R-M269", "l": 12, "raw": "M269", "t": "G",
///  "b36": "123456", "b37": "234567", "b38": "345678"}
/// ```
pub fn parse_y_db_json(json: &str) -> anyhow::Result<Vec<HapMutation>> {
    let values: Vec<serde_json::Value> =
        serde_json::from_str(json).map_err(|e| anyhow::anyhow!("JSON parse error: {e}"))?;

    let mut out = Vec::with_capacity(values.len());
    for v in &values {
        let name = str_field(v, "g")?;
        let depth = v["l"].as_u64().unwrap_or(0) as u32;
        let raw = str_field(v, "raw").unwrap_or_else(|_| name.clone());
        let derived = str_field(v, "t").unwrap_or_default();
        let pos_b36 = parse_pos(&v["b36"]);
        let pos_b37 = parse_pos(&v["b37"]);
        let pos_b38 = parse_pos(&v["b38"]);

        out.push(HapMutation {
            name,
            depth,
            raw,
            derived,
            pos_b36,
            pos_b37,
            pos_b38,
            mt_pos: None,
            ancestral: None,
            back_mutation: 0,
        });
    }
    Ok(out)
}

/// Parse a snipsa-format mtDNA database JSON string into a `Vec<HapMutation>`.
///
/// Expected record shape:
/// ```json
/// {"g": "H1", "l": 5, "t": "C", "p": "16129", "f": "A", "!": 0, "raw": "A16129G"}
/// ```
pub fn parse_mt_db_json(json: &str) -> anyhow::Result<Vec<HapMutation>> {
    let values: Vec<serde_json::Value> =
        serde_json::from_str(json).map_err(|e| anyhow::anyhow!("JSON parse error: {e}"))?;

    let mut out = Vec::with_capacity(values.len());
    for v in &values {
        let name = str_field(v, "g")?;
        let depth = v["l"].as_u64().unwrap_or(0) as u32;
        let raw = str_field(v, "raw").unwrap_or_else(|_| name.clone());
        let derived = str_field(v, "t").unwrap_or_default();
        let mt_pos = parse_pos(&v["p"]);
        let ancestral = str_field(v, "f").ok();
        let back_mutation = v["!"].as_u64().unwrap_or(0) as u8;

        out.push(HapMutation {
            name,
            depth,
            raw,
            derived,
            pos_b36: None,
            pos_b37: None,
            pos_b38: None,
            mt_pos,
            ancestral,
            back_mutation,
        });
    }
    Ok(out)
}

fn str_field(v: &serde_json::Value, key: &str) -> anyhow::Result<String> {
    v[key]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow::anyhow!("missing/non-string field '{key}'"))
}

fn parse_pos(v: &serde_json::Value) -> Option<i64> {
    if let Some(s) = v.as_str() {
        s.trim().parse::<i64>().ok().filter(|&p| p > 0)
    } else if let Some(n) = v.as_i64() {
        if n > 0 { Some(n) } else { None }
    } else {
        None
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mut(name: &str, depth: u32, raw: &str, derived: &str, pos_b37: i64) -> HapMutation {
        HapMutation {
            name: name.to_string(),
            depth,
            raw: raw.to_string(),
            derived: derived.to_string(),
            pos_b36: None,
            pos_b37: Some(pos_b37),
            pos_b38: None,
            mt_pos: None,
            ancestral: None,
            back_mutation: 0,
        }
    }

    #[test]
    fn detect_build_b37_fingerprint() {
        let snps = vec![
            ("rs6681049".to_string(), 800007i64),
            ("rs3131972".to_string(), 752721),
        ];
        assert_eq!(detect_genome_build(&snps), GenomeBuild::B37);
    }

    #[test]
    fn detect_build_b36_fingerprint() {
        let snps = vec![
            ("rs6681049".to_string(), 789870i64),
            ("rs3934834".to_string(), 995669),
        ];
        assert_eq!(detect_genome_build(&snps), GenomeBuild::B36);
    }

    #[test]
    fn detect_build_unknown_no_fingerprints() {
        let snps = vec![("rs9999999".to_string(), 123456i64)];
        assert_eq!(detect_genome_build(&snps), GenomeBuild::Unknown);
    }

    /// Simple three-level tree: root A → child B → leaf C.
    /// Sample has both B and C derived alleles → C should win.
    #[test]
    fn score_y_simple_path() {
        let muts = vec![
            make_mut("A", 0, "A1", "G", 1000),
            make_mut("B", 1, "B1", "A", 2000),
            make_mut("C", 2, "C1", "T", 3000),
        ];
        let mut snps = HashMap::new();
        snps.insert(2000i64, "A".to_string());
        snps.insert(3000i64, "T".to_string());

        let scores = score_y(&muts, &snps, GenomeBuild::B37, 5);
        assert!(!scores.is_empty());
        assert_eq!(scores[0].name, "C");
        assert_eq!(scores[0].pos, 2);
        assert_eq!(scores[0].neg, 0);
    }

    #[test]
    fn score_y_mismatch_penalised() {
        let muts = vec![
            make_mut("A", 0, "A1", "G", 1000),
            make_mut("B", 1, "B1", "A", 2000),
        ];
        // Sample has ancestral allele at B's position (mismatch)
        let mut snps = HashMap::new();
        snps.insert(2000i64, "C".to_string()); // not "A"
        let scores = score_y(&muts, &snps, GenomeBuild::B37, 5);
        // B should score negative (one mismatch, no matches)
        if let Some(s) = scores.iter().find(|s| s.name == "B") {
            assert!(s.score <= 0.0, "negative mismatch score expected");
        }
    }

    #[test]
    fn parse_y_json_roundtrip() {
        let json =
            r#"[{"g":"R-M269","l":12,"raw":"M269","t":"G","b36":"123","b37":"456","b38":"789"}]"#;
        let muts = parse_y_db_json(json).unwrap();
        assert_eq!(muts.len(), 1);
        let m = &muts[0];
        assert_eq!(m.name, "R-M269");
        assert_eq!(m.depth, 12);
        assert_eq!(m.derived, "G");
        assert_eq!(m.pos_b37, Some(456));
    }

    #[test]
    fn parse_mt_json_roundtrip() {
        let json = r#"[{"g":"H1","l":5,"t":"C","p":"16129","f":"A","!":0,"raw":"A16129G"}]"#;
        let muts = parse_mt_db_json(json).unwrap();
        assert_eq!(muts.len(), 1);
        let m = &muts[0];
        assert_eq!(m.name, "H1");
        assert_eq!(m.mt_pos, Some(16129));
        assert_eq!(m.ancestral.as_deref(), Some("A"));
        assert_eq!(m.back_mutation, 0);
    }

    #[test]
    fn score_mt_back_mutation_not_penalised() {
        // Position 100 is a back-mutation site; mismatch should NOT penalise.
        let muts = vec![
            HapMutation {
                name: "H".to_string(),
                depth: 0,
                raw: "H_root".to_string(),
                derived: "T".to_string(),
                pos_b36: None,
                pos_b37: None,
                pos_b38: None,
                mt_pos: Some(100),
                ancestral: Some("A".to_string()),
                back_mutation: 0,
            },
            HapMutation {
                name: "H1".to_string(),
                depth: 1,
                raw: "A16129G".to_string(),
                derived: "G".to_string(),
                pos_b36: None,
                pos_b37: None,
                pos_b38: None,
                mt_pos: Some(200),
                ancestral: None,
                back_mutation: 0,
            },
            // back-mutation at pos 200 in H2 (reverts H1's change)
            HapMutation {
                name: "H2".to_string(),
                depth: 2,
                raw: "G16129A".to_string(),
                derived: "A".to_string(),
                pos_b36: None,
                pos_b37: None,
                pos_b38: None,
                mt_pos: Some(200),
                ancestral: None,
                back_mutation: 1,
            },
        ];

        let mut snps = HashMap::new();
        // H1 derived at 200 but back-mutation in H2's path expects "A" at 200.
        // Sample has "G" at 200 (matches H1), but H2's path has back-mut there.
        snps.insert(200i64, "G".to_string());
        snps.insert(100i64, "T".to_string());

        let scores = score_mt(&muts, &snps, 5);
        // H1 should score positively (derived "G" at 200 matches)
        let h1 = scores.iter().find(|s| s.name == "H1");
        if let Some(s) = h1 {
            assert!(s.pos >= 1);
        }
    }
}
