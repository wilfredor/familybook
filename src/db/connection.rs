use std::collections::{BinaryHeap, HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::db::people::decorate_portrait_url;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct PersonMap {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    /// 0 = fully fetched, 1 = stub
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    pub portrait_url: Option<String>,
}

impl PersonMap {
    fn stub(person_id: impl Into<String>) -> Self {
        Self {
            person_id: person_id.into(),
            name: None,
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 1,
            portrait_local_path: None,
            portrait_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PathStep {
    pub person: PersonMap,
    pub edge_to_next: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PathResult {
    pub steps: Vec<PathStep>,
    pub relationship: String,
    pub length: usize,
}

#[derive(Debug, Serialize)]
pub struct ConnectionView {
    pub source: PersonMap,
    pub target: PersonMap,
    /// Legacy first-path steps
    pub path: Vec<PathStep>,
    pub paths: Vec<PathResult>,
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MultiConnectionEntry {
    pub source: PersonMap,
    pub target: PersonMap,
    pub paths: Vec<PathResult>,
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
}

#[derive(Debug)]
struct EdgePriority {
    priority: u8,
    label: String,
}

// ---------------------------------------------------------------------------
// Graph building
// ---------------------------------------------------------------------------

/// Build adjacency map: `person_id` -> `Vec<(neighbor_id, canonical_label)>`
fn build_relationship_graph(conn: &Connection) -> Result<HashMap<String, Vec<(String, String)>>> {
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
// k-Shortest paths (priority BFS / Yen-like)
// ---------------------------------------------------------------------------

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

fn find_k_shortest_paths(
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

fn filter_connection_paths(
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

// ---------------------------------------------------------------------------
// Person loading helpers
// ---------------------------------------------------------------------------

fn load_person_map(conn: &Connection, person_id: &str) -> Result<Option<PersonMap>> {
    conn.query_row(
        "SELECT p.person_id, p.name, p.gender, p.lifespan, p.birth_date, p.death_date,
                CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub,
                (SELECT mi.local_path FROM media_items mi
                 WHERE mi.person_id = p.person_id AND mi.media_role = 'portrait'
                   AND mi.local_path IS NOT NULL
                 ORDER BY mi.updated_at DESC LIMIT 1) AS portrait_local_path
         FROM persons p
         LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
         WHERE p.person_id = ?1",
        params![person_id],
        map_person_map_row,
    )
    .optional()
    .with_context(|| format!("load_person_map for {person_id}"))
}

fn load_person_maps_batch(
    conn: &Connection,
    person_ids: &[&str],
) -> Result<HashMap<String, PersonMap>> {
    if person_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let placeholders = person_ids
        .iter()
        .map(|_| "?")
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT p.person_id, p.name, p.gender, p.lifespan, p.birth_date, p.death_date,
                CASE WHEN pss.last_fetched_at IS NULL THEN 1 ELSE 0 END AS is_stub,
                (SELECT mi.local_path FROM media_items mi
                 WHERE mi.person_id = p.person_id AND mi.media_role = 'portrait'
                   AND mi.local_path IS NOT NULL
                 ORDER BY mi.updated_at DESC LIMIT 1) AS portrait_local_path
         FROM persons p
         LEFT JOIN person_sync_state pss ON pss.person_id = p.person_id
         WHERE p.person_id IN ({placeholders})"
    );
    let mut stmt = conn
        .prepare(&sql)
        .context("prepare load_person_maps_batch")?;
    let rows = stmt
        .query_map(
            rusqlite::params_from_iter(person_ids.iter()),
            map_person_map_row,
        )
        .context("query load_person_maps_batch")?;
    let mut out = HashMap::new();
    for row in rows {
        let pm = row.context("decode person_map row")?;
        out.insert(pm.person_id.clone(), pm);
    }
    Ok(out)
}

fn map_person_map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonMap> {
    let portrait_local_path: Option<String> = row.get(7)?;
    let portrait_url = decorate_portrait_url(portrait_local_path.as_deref());
    Ok(PersonMap {
        person_id: row.get(0)?,
        name: row.get(1)?,
        gender: row.get(2)?,
        lifespan: row.get(3)?,
        birth_date: row.get(4)?,
        death_date: row.get(5)?,
        is_stub: row.get(6)?,
        portrait_local_path,
        portrait_url,
    })
}

// ---------------------------------------------------------------------------
// Public API: get_connection_view
// ---------------------------------------------------------------------------

pub fn get_connection_view(
    conn: &Connection,
    source_id: &str,
    target_id: &str,
    max_depth: usize,
    max_paths: usize,
) -> Result<Option<ConnectionView>> {
    let Some(source_pm) = load_person_map(conn, source_id)
        .with_context(|| format!("load source person map for {source_id}"))?
    else {
        return Ok(None);
    };
    let Some(target_pm) = load_person_map(conn, target_id)
        .with_context(|| format!("load target person map for {target_id}"))?
    else {
        return Ok(None);
    };

    let graph = build_relationship_graph(conn)
        .context("build relationship graph for get_connection_view")?;
    let raw_paths = find_k_shortest_paths(&graph, source_id, target_id, max_paths, max_depth);
    let filtered = filter_connection_paths(raw_paths);

    if filtered.is_empty() {
        return Ok(Some(ConnectionView {
            source: source_pm,
            target: target_pm,
            path: vec![],
            paths: vec![],
            found: false,
            relationship: None,
        }));
    }

    // Collect all person IDs we need
    let all_ids: HashSet<&str> = filtered
        .iter()
        .flat_map(|(nodes, _)| nodes.iter().map(String::as_str))
        .collect();
    let all_ids: Vec<&str> = all_ids.into_iter().collect();

    let people_map = load_person_maps_batch(conn, &all_ids)
        .context("load path person maps for get_connection_view")?;

    let path_results = build_path_results(&filtered, &people_map);

    let first_relationship = path_results.first().map(|p| p.relationship.clone());
    let first_path = path_results
        .first()
        .map(|p| p.steps.clone())
        .unwrap_or_default();

    Ok(Some(ConnectionView {
        source: source_pm,
        target: target_pm,
        path: first_path,
        paths: path_results,
        found: true,
        relationship: first_relationship,
    }))
}

fn build_steps(
    nodes: &[String],
    edges: &[String],
    people_map: &HashMap<String, PersonMap>,
) -> Vec<PathStep> {
    nodes
        .iter()
        .enumerate()
        .map(|(i, person_id)| {
            let person = people_map
                .get(person_id)
                .cloned()
                .unwrap_or_else(|| PersonMap::stub(person_id.clone()));
            let edge_to_next = edges.get(i).cloned();
            PathStep {
                person,
                edge_to_next,
            }
        })
        .collect()
}

fn build_path_results(
    filtered: &[(Vec<String>, Vec<String>)],
    people_map: &HashMap<String, PersonMap>,
) -> Vec<PathResult> {
    filtered
        .iter()
        .map(|(nodes, edges)| {
            let steps = build_steps(nodes, edges, people_map);
            let relationship = describe_path_relationship(edges);
            let length = edges.len();
            PathResult {
                steps,
                relationship,
                length,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Public API: get_hub_connection_view
// ---------------------------------------------------------------------------

/// Find relationships from a single hub person to each of the target_ids.
/// The graph is built only once for efficiency.
pub fn get_hub_connection_view(
    conn: &Connection,
    hub_id: &str,
    target_ids: &[String],
    max_depth: usize,
    max_paths: usize,
) -> Result<Vec<MultiConnectionEntry>> {
    if target_ids.is_empty() {
        return Ok(vec![]);
    }

    let Some(hub_pm) = load_person_map(conn, hub_id)
        .with_context(|| format!("load hub person map for {hub_id}"))?
    else {
        return Ok(vec![]);
    };

    let graph = build_relationship_graph(conn)
        .context("build relationship graph for get_hub_connection_view")?;

    let mut out = Vec::new();
    for tgt_id in target_ids {
        if tgt_id == hub_id {
            continue;
        }
        let tgt_pm = load_person_map(conn, tgt_id)
            .with_context(|| format!("load target person map for {tgt_id}"))?;

        let tgt_pm = match tgt_pm {
            Some(pm) => pm,
            None => {
                out.push(MultiConnectionEntry {
                    source: hub_pm.clone(),
                    target: PersonMap::stub(tgt_id.clone()),
                    paths: vec![],
                    found: false,
                    relationship: None,
                });
                continue;
            }
        };

        let raw_paths = find_k_shortest_paths(&graph, hub_id, tgt_id, max_paths, max_depth);
        let filtered = filter_connection_paths(raw_paths);

        if filtered.is_empty() {
            out.push(MultiConnectionEntry {
                source: hub_pm.clone(),
                target: tgt_pm,
                paths: vec![],
                found: false,
                relationship: None,
            });
        } else {
            let all_ids: HashSet<&str> = filtered
                .iter()
                .flat_map(|(nodes, _)| nodes.iter().map(String::as_str))
                .collect();
            let all_ids: Vec<&str> = all_ids.into_iter().collect();
            let people_map = load_person_maps_batch(conn, &all_ids)
                .context("load path person maps for get_hub_connection_view")?;

            let path_results = build_path_results(&filtered, &people_map);
            let first_rel = path_results.first().map(|p| p.relationship.clone());

            out.push(MultiConnectionEntry {
                source: hub_pm.clone(),
                target: tgt_pm,
                paths: path_results,
                found: true,
                relationship: first_rel,
            });
        }
    }

    Ok(out)
}

// ---------------------------------------------------------------------------
// Public API: get_multi_connection_view
// ---------------------------------------------------------------------------

pub fn get_multi_connection_view(
    conn: &Connection,
    person_ids: &[String],
    max_depth: usize,
    max_paths: usize,
) -> Result<Vec<MultiConnectionEntry>> {
    if person_ids.len() < 2 {
        return Ok(vec![]);
    }

    // Build graph once
    let graph = build_relationship_graph(conn)
        .context("build relationship graph for get_multi_connection_view")?;

    let mut out = Vec::new();
    for window in person_ids.windows(2) {
        let src_id = &window[0];
        let tgt_id = &window[1];

        let src_pm = load_person_map(conn, src_id)
            .with_context(|| format!("load source person map for {src_id}"))?;
        let tgt_pm = load_person_map(conn, tgt_id)
            .with_context(|| format!("load target person map for {tgt_id}"))?;

        match (src_pm, tgt_pm) {
            (Some(src_pm), Some(tgt_pm)) => {
                let raw_paths = find_k_shortest_paths(&graph, src_id, tgt_id, max_paths, max_depth);
                let filtered = filter_connection_paths(raw_paths);

                if filtered.is_empty() {
                    out.push(MultiConnectionEntry {
                        source: src_pm,
                        target: tgt_pm,
                        paths: vec![],
                        found: false,
                        relationship: None,
                    });
                } else {
                    let all_ids: HashSet<&str> = filtered
                        .iter()
                        .flat_map(|(nodes, _)| nodes.iter().map(String::as_str))
                        .collect();
                    let all_ids: Vec<&str> = all_ids.into_iter().collect();
                    let people_map = load_person_maps_batch(conn, &all_ids)
                        .context("load path person maps for get_multi_connection_view")?;

                    let path_results = build_path_results(&filtered, &people_map);

                    let first_rel = path_results.first().map(|p| p.relationship.clone());

                    out.push(MultiConnectionEntry {
                        source: src_pm,
                        target: tgt_pm,
                        paths: path_results,
                        found: true,
                        relationship: first_rel,
                    });
                }
            }
            (src_pm, tgt_pm) => {
                // One or both not found — return stub entries
                let src_pm = src_pm.unwrap_or_else(|| PersonMap::stub(src_id.clone()));
                let tgt_pm = tgt_pm.unwrap_or_else(|| PersonMap::stub(tgt_id.clone()));
                out.push(MultiConnectionEntry {
                    source: src_pm,
                    target: tgt_pm,
                    paths: vec![],
                    found: false,
                    relationship: None,
                });
            }
        }
    }

    Ok(out)
}
