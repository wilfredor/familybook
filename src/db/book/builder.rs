use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::book_i18n::i18n_for;
use super::queries::{PersonRow, Relationships};
use super::renderer::{render_person_entry_lines, render_toc_lines};

// ---------------------------------------------------------------------------
// Book assembly
// ---------------------------------------------------------------------------

#[allow(clippy::literal_string_with_formatting_args)]
pub fn generate_book_markdown(
    conn: &Connection,
    root_person_id: Option<&str>,
    lang: &str,
) -> Result<String> {
    let lx = i18n_for(lang);
    let indexes = super::queries::load_book_indexes(conn)?;

    let mut root_pid = root_person_id
        .filter(|candidate| !candidate.trim().is_empty())
        .map(str::to_string);
    if root_pid
        .as_ref()
        .is_none_or(|candidate| !indexes.persons.contains_key(candidate))
    {
        root_pid = super::queries::default_root_person_id(conn)
            .context("query default root person id for book")?;
        if root_pid.is_none() {
            root_pid = indexes.first_person_id.clone();
        }
    }

    let (ordered_pids, generation_map) =
        build_ordered_pids(&root_pid, &indexes.persons, &indexes.rel_index);

    let total_count = indexes.persons.len();
    let root_name = root_pid
        .as_ref()
        .and_then(|pid| indexes.persons.get(pid))
        .and_then(|person| person.name.clone())
        .unwrap_or_else(|| lx.unknown.to_string());

    let today = super::queries::today_string(conn).context("query current date for book")?;

    let mut lines = Vec::new();

    lines.push(format!(
        "# {}",
        lx.book_title.replace("{name}", root_name.as_str())
    ));
    lines.push(String::new());
    lines.push(format!(
        "*{}*",
        lx.generated_by
            .replace("{date}", &today)
            .replace("{count}", &total_count.to_string())
    ));
    lines.push(String::new());

    render_toc_lines(
        lx,
        &ordered_pids,
        &indexes.persons,
        &generation_map,
        &root_pid,
        &mut lines,
    );

    lines.push(String::new());

    for pid in &ordered_pids {
        render_person_entry_lines(lx, pid, &indexes, &generation_map, &root_pid, &mut lines);
    }

    Ok(lines.join("\n"))
}

// ---------------------------------------------------------------------------
// Ordering / pagination
// ---------------------------------------------------------------------------

pub(super) fn build_ordered_pids(
    root_pid: &Option<String>,
    persons: &HashMap<String, PersonRow>,
    rel_index: &HashMap<String, Relationships>,
) -> (Vec<String>, HashMap<String, i32>) {
    let mut generation_map: HashMap<String, i32> = HashMap::new();

    if let Some(root) = root_pid {
        let mut queue_up: VecDeque<(String, i32)> = VecDeque::from([(root.clone(), 0)]);
        let mut visited = HashSet::new();

        while let Some((pid, generation)) = queue_up.pop_front() {
            if visited.contains(&pid) {
                continue;
            }
            visited.insert(pid.clone());
            generation_map.insert(pid.clone(), generation);

            if let Some(rels) = rel_index.get(&pid) {
                for parent_id in rels.father.iter().chain(rels.mother.iter()) {
                    if !visited.contains(parent_id) {
                        queue_up.push_back((parent_id.clone(), generation - 1));
                    }
                }
            }
        }

        let mut queue_down: VecDeque<(String, i32)> = VecDeque::from([(root.clone(), 0)]);
        let mut visited_down = HashSet::from([root.clone()]);

        while let Some((pid, generation)) = queue_down.pop_front() {
            if let Some(rels) = rel_index.get(&pid) {
                for child_id in &rels.children {
                    if !visited_down.contains(child_id) {
                        visited_down.insert(child_id.clone());
                        generation_map
                            .entry(child_id.clone())
                            .or_insert(generation + 1);
                        queue_down.push_back((child_id.clone(), generation + 1));
                    }
                }
            }
        }

        for pid in visited.union(&visited_down) {
            generation_map.entry(pid.clone()).or_insert(0);
        }

        for pid in persons.keys() {
            generation_map.entry(pid.clone()).or_insert(0);
        }

        let mut ids: Vec<String> = persons.keys().cloned().collect();
        ids.sort_by(|left, right| {
            let left_gen = generation_map.get(left).copied().unwrap_or(0);
            let right_gen = generation_map.get(right).copied().unwrap_or(0);
            let left_name = persons
                .get(left)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            let right_name = persons
                .get(right)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            left_gen
                .cmp(&right_gen)
                .then_with(|| left_name.cmp(right_name))
                .then_with(|| left.cmp(right))
        });
        (ids, generation_map)
    } else {
        let mut ids: Vec<String> = persons.keys().cloned().collect();
        ids.sort_by(|left, right| {
            let left_name = persons
                .get(left)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            let right_name = persons
                .get(right)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            left_name.cmp(right_name).then_with(|| left.cmp(right))
        });

        for pid in &ids {
            generation_map.insert(pid.clone(), 0);
        }
        (ids, generation_map)
    }
}
