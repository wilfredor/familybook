use std::collections::{HashMap, HashSet, VecDeque};

use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import_helpers::{
    add_discovered_person, get_or_fetch_relations, relation_neighbors,
};
use crate::sync::tree_import_utils::send_line;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::CachedRelations;

pub(super) enum DiscoveryMode {
    Ancestors,
    Descendants,
    Collateral,
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn discover_persons_bfs(
    client: &dyn PersonDataProvider,
    root_id: &str,
    max_depth: u32,
    label: &str,
    mode: DiscoveryMode,
    relation_cache: &mut HashMap<String, CachedRelations>,
    target_ids: &mut Vec<String>,
    target_set: &mut HashSet<String>,
    cancelled: &mut bool,
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: &CancellationToken,
) {
    let mut queue = VecDeque::from([(root_id.to_string(), 0_u32)]);
    let mut visited = HashSet::from([root_id.to_string()]);

    while let Some((person_id, depth)) = queue.pop_front() {
        if cancellation.is_cancelled() {
            *cancelled = true;
            break;
        }
        if depth >= max_depth {
            continue;
        }

        let relations = match get_or_fetch_relations(client, &person_id, relation_cache).await {
            Ok(value) => value,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Could not read relationships ({label}) for {person_id}: {err}"),
                );
                continue;
            }
        };

        send_line(
            progress_tx,
            format!(
                "  [{}/{}] {} → father={}, mother={}, children={}, spouses={}",
                depth + 1,
                label,
                person_id,
                relations.index.father.as_deref().unwrap_or("-"),
                relations.index.mother.as_deref().unwrap_or("-"),
                relations.index.children.len(),
                relations.index.spouses.len(),
            ),
        );

        let neighbors: Vec<String> = match mode {
            DiscoveryMode::Ancestors => [
                relations.index.father.clone(),
                relations.index.mother.clone(),
            ]
            .into_iter()
            .flatten()
            .collect(),
            DiscoveryMode::Descendants => relations.index.children.clone(),
            DiscoveryMode::Collateral => relation_neighbors(&relations.index),
        };

        for neighbor in neighbors {
            if visited.insert(neighbor.clone()) {
                add_discovered_person(target_ids, target_set, neighbor.clone());
                queue.push_back((neighbor, depth + 1));
            }
        }
    }
}
