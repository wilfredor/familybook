/// IBD segment-based match clustering.
///
/// Two DNA matches are considered "connected" if they share at least one
/// overlapping genomic segment on the same chromosome AND both segments
/// exceed a minimum cM threshold.  Connected components of this graph
/// (found via Union-Find) become clusters — groups of matches that likely
/// descend from the same common ancestor(s).
///
/// This mirrors the "Leeds Method" popularised by Dana Leeds (2018) but is
/// computed from segment data rather than shared-match lists.
use crate::dna::analysis::{DnaMatchItem, DnaMatchSegment};

// ── Public types ──────────────────────────────────────────────────────────────

/// A group of matches that share overlapping IBD segments.
#[derive(Debug, Clone)]
pub struct MatchCluster {
    /// 0-based cluster index (sorted by descending total cM).
    pub cluster_id: usize,
    /// Hex colour for this cluster (from CLUSTER_COLORS palette).
    pub color_hex: u32,
    /// Names of the matches in this cluster.
    pub match_names: Vec<String>,
    /// Sum of total_cm for all matches in the cluster.
    pub total_cm: f64,
    /// Number of distinct chromosomes covered by the cluster's segments.
    pub chromosomes: Vec<String>,
    /// User-assigned label (replaces "Cluster N" in the UI).
    pub user_label: Option<String>,
    /// User-assigned ancestral branch (e.g. "Materna Pérez").
    pub branch: Option<String>,
}

/// Genome-wide cluster statistics.
#[derive(Debug, Clone)]
pub struct ClusterStats {
    pub total_clusters: usize,
    pub largest_cluster: usize, // match count
    pub singleton_clusters: usize,
    pub analyzed_matches: usize,
    pub connected_matches: usize, // matches in clusters of size ≥ 2
}

// ── Colour palette (10 visually distinct colours) ────────────────────────────

pub const CLUSTER_COLORS: [u32; 10] = [
    0xEF4444, // red
    0x3B82F6, // blue
    0x22C55E, // green
    0xF59E0B, // amber
    0x8B5CF6, // violet
    0xEC4899, // pink
    0x14B8A6, // teal
    0xF97316, // orange
    0x6366F1, // indigo
    0x84CC16, // lime
];

pub fn cluster_color(cluster_id: usize) -> u32 {
    CLUSTER_COLORS[cluster_id % CLUSTER_COLORS.len()]
}

// ── Union-Find ────────────────────────────────────────────────────────────────

struct UnionFind {
    parent: Vec<usize>,
    rank: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
            rank: vec![0; n],
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]]; // path compression
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        match self.rank[ra].cmp(&self.rank[rb]) {
            std::cmp::Ordering::Less => self.parent[ra] = rb,
            std::cmp::Ordering::Greater => self.parent[rb] = ra,
            std::cmp::Ordering::Equal => {
                self.parent[rb] = ra;
                self.rank[ra] += 1;
            }
        }
    }
}

// ── Core algorithm ────────────────────────────────────────────────────────────

/// Return true if segment `a` and segment `b` overlap AND both have at least
/// `min_cm` centimorgans.
fn segments_overlap(a: &DnaMatchSegment, b: &DnaMatchSegment, min_cm: f64) -> bool {
    if a.chromosome != b.chromosome {
        return false;
    }
    let a_cm = a.centimorgans.unwrap_or(0.0);
    let b_cm = b.centimorgans.unwrap_or(0.0);
    if a_cm < min_cm || b_cm < min_cm {
        return false;
    }
    // Overlap: intervals [a.start, a.end] and [b.start, b.end] intersect.
    a.start_pos < b.end_pos && b.start_pos < a.end_pos
}

/// Compute IBD clusters from a list of DNA matches.
///
/// Only considers matches whose `total_cm` is ≥ `min_match_cm`.
/// Two matches are merged into the same cluster if they share an overlapping
/// segment (per `segments_overlap` above).
pub fn compute_clusters(
    items: &[DnaMatchItem],
    min_match_cm: f64,
    min_seg_cm: f64,
) -> (Vec<MatchCluster>, ClusterStats) {
    // Filter to matches with enough cM and at least one segment.
    let eligible: Vec<&DnaMatchItem> = items
        .iter()
        .filter(|m| m.total_cm.unwrap_or(0.0) >= min_match_cm && !m.segments.is_empty())
        .collect();

    let n = eligible.len();
    if n == 0 {
        let stats = ClusterStats {
            total_clusters: 0,
            largest_cluster: 0,
            singleton_clusters: 0,
            analyzed_matches: 0,
            connected_matches: 0,
        };
        return (Vec::new(), stats);
    }

    let mut uf = UnionFind::new(n);

    // O(n² × s²) — tolerable for n ≤ 500, s (avg segments) ≤ 20.
    for i in 0..n {
        for j in (i + 1)..n {
            'outer: for seg_a in &eligible[i].segments {
                for seg_b in &eligible[j].segments {
                    if segments_overlap(seg_a, seg_b, min_seg_cm) {
                        uf.union(i, j);
                        break 'outer;
                    }
                }
            }
        }
    }

    // Collect components.
    let mut component_map: std::collections::HashMap<usize, Vec<usize>> =
        std::collections::HashMap::new();
    for i in 0..n {
        let root = uf.find(i);
        component_map.entry(root).or_default().push(i);
    }

    // Build MatchCluster list, sorted by total_cm descending.
    let mut raw: Vec<(f64, Vec<usize>)> = component_map
        .into_values()
        .map(|indices| {
            let total_cm: f64 = indices.iter().filter_map(|&i| eligible[i].total_cm).sum();
            (total_cm, indices)
        })
        .collect();
    raw.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let analyzed_matches = n;
    let mut clusters = Vec::with_capacity(raw.len());

    for (cluster_id, (total_cm, indices)) in raw.into_iter().enumerate() {
        let mut match_names: Vec<String> = indices
            .iter()
            .map(|&i| eligible[i].match_name.clone())
            .collect();
        match_names.sort();

        // Collect distinct chromosomes that appear in this cluster's segments.
        let mut chrs: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for &i in &indices {
            for seg in &eligible[i].segments {
                chrs.insert(&seg.chromosome);
            }
        }
        let mut chromosomes: Vec<String> = chrs.into_iter().map(|s| s.to_string()).collect();
        // Sort chromosomally
        chromosomes.sort_by_key(|c| c.parse::<u32>().unwrap_or(if c == "X" { 23 } else { 25 }));

        clusters.push(MatchCluster {
            cluster_id,
            color_hex: cluster_color(cluster_id),
            match_names,
            total_cm,
            chromosomes,
            user_label: None,
            branch: None,
        });
    }

    let singleton_clusters = clusters.iter().filter(|c| c.match_names.len() == 1).count();
    let largest_cluster = clusters
        .iter()
        .map(|c| c.match_names.len())
        .max()
        .unwrap_or(0);
    let connected_matches = clusters
        .iter()
        .filter(|c| c.match_names.len() >= 2)
        .map(|c| c.match_names.len())
        .sum();

    let stats = ClusterStats {
        total_clusters: clusters.len(),
        largest_cluster,
        singleton_clusters,
        analyzed_matches,
        connected_matches,
    };

    (clusters, stats)
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dna::analysis::DnaMatchSegment;

    fn seg(chr: &str, start: i64, end: i64, cm: f64) -> DnaMatchSegment {
        DnaMatchSegment {
            match_name: "test".to_string(),
            chromosome: chr.to_string(),
            start_pos: start,
            end_pos: end,
            centimorgans: Some(cm),
            ancestry: None,
            branch_side: None,
            branch_label: None,
            uploaded_at: String::new(),
        }
    }

    fn item(name: &str, total_cm: f64, segs: Vec<DnaMatchSegment>) -> DnaMatchItem {
        DnaMatchItem {
            match_name: name.to_string(),
            total_cm: Some(total_cm),
            segments_count: Some(segs.len() as i64),
            predicted_relationship: None,
            side: None,
            notes: serde_json::Value::Null,
            updated_at: String::new(),
            segments: segs,
        }
    }

    #[test]
    fn two_overlapping_matches_form_one_cluster() {
        let items = vec![
            item("Alice", 120.0, vec![seg("3", 50_000_000, 80_000_000, 30.0)]),
            item("Bob", 110.0, vec![seg("3", 60_000_000, 90_000_000, 25.0)]),
        ];
        let (clusters, stats) = compute_clusters(&items, 10.0, 7.0);
        // Both share chr3 overlap → one cluster
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0].match_names.len(), 2);
        assert_eq!(stats.singleton_clusters, 0);
        assert_eq!(stats.connected_matches, 2);
    }

    #[test]
    fn non_overlapping_matches_form_separate_clusters() {
        let items = vec![
            item("Alice", 120.0, vec![seg("3", 50_000_000, 80_000_000, 30.0)]),
            item("Bob", 110.0, vec![seg("7", 100_000_000, 130_000_000, 25.0)]),
        ];
        let (clusters, stats) = compute_clusters(&items, 10.0, 7.0);
        assert_eq!(clusters.len(), 2);
        assert_eq!(stats.singleton_clusters, 2);
    }

    #[test]
    fn three_matches_transitive_clustering() {
        // A-B overlap, B-C overlap → A, B, C all in one cluster
        let items = vec![
            item("Alice", 120.0, vec![seg("1", 10_000_000, 40_000_000, 20.0)]),
            item(
                "Bob",
                115.0,
                vec![
                    seg("1", 30_000_000, 60_000_000, 15.0),
                    seg("5", 20_000_000, 45_000_000, 12.0),
                ],
            ),
            item(
                "Charlie",
                90.0,
                vec![seg("5", 35_000_000, 65_000_000, 10.0)],
            ),
        ];
        let (clusters, _) = compute_clusters(&items, 10.0, 7.0);
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0].match_names.len(), 3);
    }

    #[test]
    fn min_cm_filter_excludes_small_segments() {
        let items = vec![
            item("Alice", 120.0, vec![seg("3", 50_000_000, 80_000_000, 5.0)]), // < 7 cM
            item("Bob", 110.0, vec![seg("3", 60_000_000, 90_000_000, 5.0)]),   // < 7 cM
        ];
        // Segments exist but are below min_seg_cm threshold
        let (clusters, _) = compute_clusters(&items, 10.0, 7.0);
        // Still 2 clusters (singletons) because the overlap doesn't count
        assert_eq!(clusters.len(), 2);
    }
}
