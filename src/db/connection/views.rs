use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::db::people::decorate_portrait_url;

use super::graph::{build_relationship_graph, filter_connection_paths, find_k_shortest_paths};
use super::{ConnectionView, MultiConnectionEntry, PathResult, PathStep, PersonMap};

// ---------------------------------------------------------------------------
// Person loading helpers
// ---------------------------------------------------------------------------

pub(super) fn load_person_map(conn: &Connection, person_id: &str) -> Result<Option<PersonMap>> {
    conn.query_row(
        "SELECT p.person_id,
                COALESCE(
                    NULLIF(trim(p.name), ''),
                    (
                        SELECT COALESCE(
                            NULLIF(trim(pn.full_text), ''),
                            NULLIF(
                                trim(
                                    COALESCE(pn.prefix || ' ', '') ||
                                    COALESCE(pn.given_name || ' ', '') ||
                                    COALESCE(pn.surname || ' ', '') ||
                                    COALESCE(pn.suffix, '')
                                ),
                                ''
                            )
                        )
                        FROM person_names pn
                        WHERE pn.person_id = p.person_id
                          AND pn.preferred = 1
                        ORDER BY pn.id ASC
                        LIMIT 1
                    )
                ) AS name,
                p.gender, p.lifespan, p.birth_date, p.death_date,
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

pub(super) fn load_person_maps_batch(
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
        "SELECT p.person_id,
                COALESCE(
                    NULLIF(trim(p.name), ''),
                    (
                        SELECT COALESCE(
                            NULLIF(trim(pn.full_text), ''),
                            NULLIF(
                                trim(
                                    COALESCE(pn.prefix || ' ', '') ||
                                    COALESCE(pn.given_name || ' ', '') ||
                                    COALESCE(pn.surname || ' ', '') ||
                                    COALESCE(pn.suffix, '')
                                ),
                                ''
                            )
                        )
                        FROM person_names pn
                        WHERE pn.person_id = p.person_id
                          AND pn.preferred = 1
                        ORDER BY pn.id ASC
                        LIMIT 1
                    )
                ) AS name,
                p.gender, p.lifespan, p.birth_date, p.death_date,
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
// View assembly helpers
// ---------------------------------------------------------------------------

pub(super) fn build_steps(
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

pub(super) fn build_path_results(
    filtered: &[(Vec<String>, Vec<String>)],
    people_map: &HashMap<String, PersonMap>,
) -> Vec<PathResult> {
    filtered
        .iter()
        .map(|(nodes, edges)| {
            let steps = build_steps(nodes, edges, people_map);
            let relationship = super::graph::describe_path_relationship(edges);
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
