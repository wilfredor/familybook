use std::collections::{BinaryHeap, HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::Connection;

// ---------------------------------------------------------------------------
// Graph building
// ---------------------------------------------------------------------------

/// Build adjacency map: `person_id` -> `Vec<(neighbor_id, canonical_label)>`
pub(super) fn build_relationship_graph(
    conn: &Connection,
) -> Result<HashMap<String, Vec<(String, String)>>> {
    let mut stmt = conn
        .prepare("SELECT person_id, relation_type, related_person_id FROM relationships")
        .context("prepare build_relationship_graph")?;

    #[allow(clippy::items_after_statements)]
    #[derive(Debug)]
    struct RawRel {
        person_id: String,
        relation_type: String,
        related_person_id: String,
    }

    let rows: Vec<RawRel> = stmt
        .query_map([], |row| {
            Ok(RawRel {
                person_id: row.get(0)?,
                relation_type: row.get(1)?,
                related_person_id: row.get(2)?,
            })
        })
        .context("query relationships")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect relationships")?;

    // adjacency: node -> list of (neighbor, label)
    // We merge multiple edges between the same pair by priority.
    // For efficiency we store a map: (from, to) -> best_label
    let mut best: HashMap<(String, String), EdgePriority> = HashMap::new();

    let reverse_labels: HashMap<&str, &str> = [
        ("father", "child"),
        ("mother", "child"),
        ("child", "parent"),
        ("children", "parent"),
        ("spouse", "spouse"),
        ("spouses", "spouse"),
    ]
    .iter()
    .copied()
    .collect();

    for rel in &rows {
        let fwd_label = canonical_label(&rel.relation_type);
        let fwd_priority = label_priority(&fwd_label);

        // Forward edge: person -> related
        let key_fwd = (rel.person_id.clone(), rel.related_person_id.clone());
        let entry = best.entry(key_fwd).or_insert_with(|| EdgePriority {
            priority: 0,
            label: fwd_label.clone(),
        });
        if fwd_priority > entry.priority {
            entry.priority = fwd_priority;
            entry.label = fwd_label.clone();
        }

        // Reverse edge: related -> person
        if let Some(&rev_raw) = reverse_labels.get(rel.relation_type.as_str()) {
            let rev_label = canonical_label(rev_raw);
            let rev_priority = label_priority(&rev_label);
            let key_rev = (rel.related_person_id.clone(), rel.person_id.clone());
            let entry = best.entry(key_rev).or_insert_with(|| EdgePriority {
                priority: 0,
                label: rev_label.clone(),
            });
            if rev_priority > entry.priority {
                entry.priority = rev_priority;
                entry.label = rev_label.clone();
            }
        }
    }

    // Build final adjacency list
    let mut graph: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for ((from, to), edge) in best {
        graph.entry(from).or_default().push((to, edge.label));
    }

    Ok(graph)
}

fn canonical_label(rel: &str) -> String {
    match rel {
        "spouses" | "spouse" => "spouse".to_string(),
        "children" | "child" => "child".to_string(),
        other => other.to_string(),
    }
}

fn label_priority(label: &str) -> u8 {
    match label {
        "father" | "mother" => 5,
        "parent" => 4,
        "child" => 3,
        "spouse" => 2,
        _ => 1,
    }
}

// ---------------------------------------------------------------------------
// Internal types
// ---------------------------------------------------------------------------

struct EdgePriority {
    priority: u8,
    label: String,
}

/// A heap item for our BFS.
/// Using `Reverse` so that `BinaryHeap` becomes a min-heap by cost,
/// then by counter for FIFO ordering.
#[derive(Debug, Clone, Eq, PartialEq)]
struct HeapItem {
    cost: usize,
    counter: usize,
    path_nodes: Vec<String>,
    path_edges: Vec<String>,
}

impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // min-heap: smaller cost first, then smaller counter
        other
            .cost
            .cmp(&self.cost)
            .then_with(|| other.counter.cmp(&self.counter))
    }
}

impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// ---------------------------------------------------------------------------
// k-Shortest paths (priority BFS / Yen-like)
// ---------------------------------------------------------------------------

pub(super) fn find_k_shortest_paths(
    graph: &HashMap<String, Vec<(String, String)>>,
    source: &str,
    target: &str,
    k: usize,
    max_depth: usize,
) -> Vec<(Vec<String>, Vec<String>)> {
    let mut paths: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    // pop_count[node] = how many times popped
    let mut pop_count: HashMap<String, usize> = HashMap::new();
    let mut counter = 0usize;

    let mut heap: BinaryHeap<HeapItem> = BinaryHeap::new();
    heap.push(HeapItem {
        cost: 0,
        counter: 0,
        path_nodes: vec![source.to_string()],
        path_edges: vec![],
    });

    while let Some(item) = heap.pop() {
        let Some(current) = item.path_nodes.last() else {
            continue;
        };

        let cnt = pop_count.entry(current.clone()).or_insert(0);
        *cnt += 1;
        if *cnt > k {
            continue;
        }

        if current == target {
            paths.push((item.path_nodes, item.path_edges));
            if paths.len() >= k {
                break;
            }
            continue;
        }

        if item.cost >= max_depth {
            continue;
        }

        let path_set: HashSet<&str> = item.path_nodes.iter().map(String::as_str).collect();

        if let Some(neighbors) = graph.get(current) {
            for (neighbor, edge_label) in neighbors {
                if path_set.contains(neighbor.as_str()) {
                    continue;
                }
                counter += 1;
                let mut new_nodes = Vec::with_capacity(item.path_nodes.len() + 1);
                new_nodes.extend(item.path_nodes.iter().cloned());
                new_nodes.push(neighbor.clone());
                let mut new_edges = Vec::with_capacity(item.path_edges.len() + 1);
                new_edges.extend(item.path_edges.iter().cloned());
                new_edges.push(edge_label.clone());
                heap.push(HeapItem {
                    cost: item.cost + 1,
                    counter,
                    path_nodes: new_nodes,
                    path_edges: new_edges,
                });
            }
        }
    }

    paths
}

// ---------------------------------------------------------------------------
// Filter + describe
// ---------------------------------------------------------------------------

pub(super) fn filter_connection_paths(
    paths: Vec<(Vec<String>, Vec<String>)>,
) -> Vec<(Vec<String>, Vec<String>)> {
    if paths.is_empty() {
        return vec![];
    }
    let min_len = paths.iter().map(|(n, _)| n.len()).min().unwrap_or(0);
    // deduplicate by node signature
    let mut seen: HashSet<Vec<String>> = HashSet::new();
    let mut out = Vec::new();
    for (nodes, edges) in paths {
        if nodes.len() == min_len && seen.insert(nodes.clone()) {
            out.push((nodes, edges));
        }
    }
    out
}

fn ancestor_label(n: usize) -> String {
    match n {
        1 => "parent".to_string(),
        2 => "grandparent".to_string(),
        n => format!("{}great-grandparent", "great-".repeat(n - 2)),
    }
}

fn descendant_label(n: usize) -> String {
    match n {
        1 => "child".to_string(),
        2 => "grandchild".to_string(),
        n => format!("{}great-grandchild", "great-".repeat(n - 2)),
    }
}

fn ordinal(n: usize) -> String {
    match n {
        1 => "1st".to_string(),
        2 => "2nd".to_string(),
        3 => "3rd".to_string(),
        n => format!("{n}th"),
    }
}

#[must_use]
pub fn describe_path_relationship(edges: &[String]) -> String {
    if edges.is_empty() {
        return "self".to_string();
    }

    let up_labels: HashSet<&str> = ["father", "mother", "parent"].iter().copied().collect();
    let down_labels: HashSet<&str> = std::iter::once(&"child").copied().collect();
    let side_labels: HashSet<&str> = std::iter::once(&"spouse").copied().collect();

    let up_count = edges
        .iter()
        .filter(|e| up_labels.contains(e.as_str()))
        .count();
    let down_count = edges
        .iter()
        .filter(|e| down_labels.contains(e.as_str()))
        .count();
    let side_count = edges
        .iter()
        .filter(|e| side_labels.contains(e.as_str()))
        .count();

    // All spouses
    if side_count == edges.len() {
        return "spouse".to_string();
    }

    let last = edges.last().map_or("", String::as_str);

    // Descendant-in-law: down>0, spouse at end, all before are children
    if down_count > 0 && last == "spouse" {
        let before_last = &edges[..edges.len() - 1];
        if before_last.iter().all(|e| down_labels.contains(e.as_str())) {
            let desc = descendant_label(down_count);
            return format!("{desc}-in-law");
        }
    }

    // Ancestor-in-law: up>0, spouse at end, all before are parents
    if up_count > 0 && last == "spouse" {
        let before_last = &edges[..edges.len() - 1];
        if before_last.iter().all(|e| up_labels.contains(e.as_str())) {
            let anc = ancestor_label(up_count);
            return format!("{anc}-in-law");
        }
    }

    // In-law connection (has spouse somewhere but not pure)
    if side_count > 0 {
        return "in-law connection".to_string();
    }

    // Pure ancestor
    if up_count > 0 && down_count == 0 {
        return ancestor_label(up_count);
    }

    // Pure descendant
    if down_count > 0 && up_count == 0 {
        return descendant_label(down_count);
    }

    // Cousin math: find pivot (first "child" after up sequence)
    // Count steps up (p1) then steps down (p2)
    let mut pivot = None;
    let mut in_up = true;
    let mut p1 = 0usize;
    let mut p2 = 0usize;

    for (i, edge) in edges.iter().enumerate() {
        if in_up && up_labels.contains(edge.as_str()) {
            p1 += 1;
        } else if in_up && down_labels.contains(edge.as_str()) {
            in_up = false;
            pivot = Some(i);
            p2 += 1;
        } else if !in_up && down_labels.contains(edge.as_str()) {
            p2 += 1;
        } else {
            // Mixed / unexpected
            return format!("{} steps", edges.len());
        }
    }

    if pivot.is_some() && p1 > 0 && p2 > 0 {
        let degree = p1.min(p2).saturating_sub(1);
        let removed = p1.abs_diff(p2);

        if degree == 0 && removed == 0 {
            return "sibling".to_string();
        }
        if degree == 0 && removed == 1 {
            if p1 > p2 {
                return "aunt/uncle".to_string();
            }
            return "niece/nephew".to_string();
        }
        if degree > 0 {
            let ord = ordinal(degree);
            if removed == 0 {
                return format!("{ord} cousin");
            }
            return format!("{ord} cousin {removed}× removed");
        }
    }

    format!("{} steps", edges.len())
}
