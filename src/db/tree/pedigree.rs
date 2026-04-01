use std::collections::{HashMap, VecDeque};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::helpers::{load_parent_ids, load_person_summary, load_person_summary_cached};
use super::types::{PedigreeEdge, PedigreeLevel, PedigreeNode, PedigreeTree};

pub fn get_pedigree(
    conn: &Connection,
    root_id: &str,
    generations: u32,
) -> Result<Option<PedigreeTree>> {
    let generations = generations.clamp(1, 8);
    let Some(root) = load_person_summary(conn, root_id)
        .with_context(|| format!("load root summary for get_pedigree {root_id}"))?
    else {
        return Ok(None);
    };

    let mut summary_cache = HashMap::new();
    summary_cache.insert(root.person_id.clone(), Some(root.clone()));

    let mut levels_by_generation = vec![Vec::<(u32, String)>::new(); generations as usize];
    levels_by_generation[0].push((1, root.person_id.clone()));

    let mut queue = VecDeque::from([(0_u32, 1_u32, root.person_id.clone())]);
    let mut edges = Vec::new();

    while let Some((generation, slot, person_id)) = queue.pop_front() {
        if generation + 1 >= generations {
            continue;
        }

        let parents = load_parent_ids(conn, &person_id)
            .with_context(|| format!("load parent ids for pedigree person {person_id}"))?;

        if let Some(father_id) = parents.father {
            let father_slot = slot * 2;
            if let Some(father) = load_person_summary_cached(conn, &mut summary_cache, &father_id)
                .with_context(|| format!("load father summary for {father_id}"))?
            {
                levels_by_generation[(generation + 1) as usize]
                    .push((father_slot, father.person_id.clone()));
                edges.push(PedigreeEdge {
                    from: father_slot,
                    to: slot,
                });
                queue.push_back((generation + 1, father_slot, father.person_id));
            }
        }

        if let Some(mother_id) = parents.mother {
            let mother_slot = slot * 2 + 1;
            if let Some(mother) = load_person_summary_cached(conn, &mut summary_cache, &mother_id)
                .with_context(|| format!("load mother summary for {mother_id}"))?
            {
                levels_by_generation[(generation + 1) as usize]
                    .push((mother_slot, mother.person_id.clone()));
                edges.push(PedigreeEdge {
                    from: mother_slot,
                    to: slot,
                });
                queue.push_back((generation + 1, mother_slot, mother.person_id));
            }
        }
    }

    let mut levels = Vec::with_capacity(generations as usize);
    for generation in 0..generations {
        let mut slots = levels_by_generation[generation as usize].clone();
        slots.sort_by_key(|(slot, _)| *slot);

        let nodes = slots
            .into_iter()
            .enumerate()
            .filter_map(|(index, (slot, person_id))| {
                summary_cache
                    .get(&person_id)
                    .and_then(Clone::clone)
                    .map(|person| PedigreeNode {
                        slot,
                        index,
                        person_id,
                        person,
                    })
            })
            .collect();

        levels.push(PedigreeLevel { generation, nodes });
    }

    edges.sort_by(|left, right| {
        left.to
            .cmp(&right.to)
            .then_with(|| left.from.cmp(&right.from))
    });

    Ok(Some(PedigreeTree {
        root_person_id: root.person_id.clone(),
        root,
        generations,
        levels,
        edges,
    }))
}
