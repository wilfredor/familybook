/// Automatic priority scoring for DNA matches.
///
/// Each match receives a composite score (0–100) built from up to five
/// independent components.  The scorer is pure: it receives pre-loaded data
/// and returns a `MatchScore` without touching the database.
use crate::dna::analysis::DnaMatchItem;
use crate::dna::clustering::MatchCluster;
use crate::dna::tree_linker::TreeLinkCandidate;

// ── Public types ──────────────────────────────────────────────────────────────

/// The final score and human-readable breakdown for one match.
#[derive(Debug, Clone)]
pub struct MatchScore {
    /// Composite priority score 0–100 (higher = investigate first).
    pub score: f32,
    /// Short reasons that explain the score (in descending contribution order).
    pub reasons: Vec<String>,
}

// ── Scoring weights ───────────────────────────────────────────────────────────

const W_CM: f32 = 35.0; // cM tier (raw shared DNA)
const W_MAX_SEG: f32 = 20.0; // Longest single segment
const W_CLUSTER: f32 = 20.0; // Cluster has a named branch
const W_LINK: f32 = 20.0; // Tree link status
const W_ANALYZED: f32 = -15.0; // Penalty: already analyzed

// ── Main scorer ───────────────────────────────────────────────────────────────

/// Compute a priority score for `item`.
///
/// - `links`:    `(candidate, status)` pairs already loaded for this match
///               (status ∈ `"accepted"` | `"rejected"` | `"deferred"` | `"pending"`).
/// - `cluster`:  The cluster this match belongs to, if any.
/// - `analyzed`: Whether the user has already marked this match as analyzed.
pub fn score_match(
    item: &DnaMatchItem,
    links: &[(TreeLinkCandidate, String)],
    cluster: Option<&MatchCluster>,
    analyzed: bool,
) -> MatchScore {
    let mut total = 0.0f32;
    let mut reasons: Vec<String> = Vec::new();

    // ── Component 1: cM tier ─────────────────────────────────────────────────
    let cm = item.total_cm.unwrap_or(0.0);
    let cm_factor = cm_tier_factor(cm);
    let cm_pts = W_CM * cm_factor;
    total += cm_pts;
    if cm_pts > 0.1 {
        reasons.push(format!("cM: {:.0} ({:.0}pts)", cm, cm_pts));
    }

    // ── Component 2: largest single segment ──────────────────────────────────
    let max_seg_cm = item
        .segments
        .iter()
        .filter_map(|s| s.centimorgans)
        .fold(0.0f64, f64::max) as f32;
    let seg_factor = (max_seg_cm / 100.0).min(1.0);
    let seg_pts = W_MAX_SEG * seg_factor;
    total += seg_pts;
    if seg_pts > 0.5 {
        reasons.push(format!("Seg máx: {:.0}cM ({:.0}pts)", max_seg_cm, seg_pts));
    }

    // ── Component 3: cluster with named branch ────────────────────────────────
    let cluster_pts = if let Some(cl) = cluster {
        if cl.branch.is_some() {
            reasons.push("Clúster con rama asignada".to_string());
            W_CLUSTER
        } else if cl.user_label.is_some() {
            reasons.push("Clúster etiquetado".to_string());
            W_CLUSTER * 0.5
        } else {
            W_CLUSTER * 0.2
        }
    } else {
        0.0
    };
    total += cluster_pts;

    // ── Component 4: tree-link status ─────────────────────────────────────────
    let accepted = links.iter().any(|(_, s)| s == "accepted");
    let pending = links.iter().any(|(_, s)| s == "pending");
    let link_pts = if accepted {
        reasons.push("Vínculo en árbol aceptado".to_string());
        W_LINK * 0.4 // informational; lower priority since already resolved
    } else if pending {
        reasons.push("Sugerencia de vínculo pendiente".to_string());
        W_LINK
    } else {
        0.0
    };
    total += link_pts;

    // ── Component 5: analyzed penalty ────────────────────────────────────────
    if analyzed {
        total += W_ANALYZED;
        reasons.push("Ya analizado".to_string());
    }

    MatchScore {
        score: total.clamp(0.0, 100.0),
        reasons,
    }
}

/// Map a cM value to a 0–1 factor using genealogy-relevant thresholds.
fn cm_tier_factor(cm: f64) -> f32 {
    match cm {
        c if c >= 1800.0 => 1.0, // identical / full sibling
        c if c >= 900.0 => 0.95, // parent-child / half-sib
        c if c >= 450.0 => 0.88, // grandparent / avuncular
        c if c >= 200.0 => 0.78, // 1st cousin range
        c if c >= 90.0 => 0.65,  // 2nd cousin range
        c if c >= 45.0 => 0.50,  // 3rd cousin range
        c if c >= 20.0 => 0.35,  // 4th cousin range
        c if c >= 7.0 => 0.18,   // distant match
        _ => 0.05,
    }
}

// ── Batch scorer ─────────────────────────────────────────────────────────────

/// Score every match and return `(match_name, MatchScore)` sorted descending.
pub fn score_all_matches(
    items: &[DnaMatchItem],
    links_by_name: &std::collections::HashMap<String, Vec<(TreeLinkCandidate, String)>>,
    cluster_by_name: &std::collections::HashMap<String, usize>,
    clusters: &[MatchCluster],
    analyzed_names: &std::collections::HashSet<String>,
) -> Vec<(String, MatchScore)> {
    let mut scored: Vec<(String, MatchScore)> = items
        .iter()
        .map(|item| {
            let links = links_by_name
                .get(&item.match_name)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let cluster = cluster_by_name
                .get(&item.match_name)
                .and_then(|&id| clusters.get(id));
            let analyzed = analyzed_names.contains(&item.match_name);
            let score = score_match(item, links, cluster, analyzed);
            (item.match_name.clone(), score)
        })
        .collect();

    scored.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    scored
}
