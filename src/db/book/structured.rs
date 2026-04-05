//! Generates a `BookStructuredView` from the DB — Fase 25.
//!
//! This mirrors `generate_book_markdown` but returns structured data for the
//! visual GPUI preview instead of a Markdown string.

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::builder::build_ordered_pids;
use super::book_i18n::i18n_for;
use super::page_model::{BookPersonView, BookStructuredView};
use super::queries::{load_book_indexes, today_string, default_root_person_id};

pub fn generate_book_structured(
    conn: &Connection,
    root_person_id: Option<&str>,
    lang: &str,
) -> Result<BookStructuredView> {
    let lx = i18n_for(lang);
    let indexes = load_book_indexes(conn)?;

    let mut root_pid = root_person_id
        .filter(|pid| !pid.trim().is_empty())
        .map(str::to_string);
    if root_pid
        .as_ref()
        .is_none_or(|pid| !indexes.persons.contains_key(pid))
    {
        root_pid = default_root_person_id(conn).context("query default root person")?;
        if root_pid.is_none() {
            root_pid = indexes.first_person_id.clone();
        }
    }

    let (ordered_pids, generation_map) =
        build_ordered_pids(&root_pid, &indexes.persons, &indexes.rel_index);

    let total_persons = indexes.persons.len();
    let root_name = root_pid
        .as_ref()
        .and_then(|pid| indexes.persons.get(pid))
        .and_then(|p| p.name.clone())
        .unwrap_or_else(|| lx.unknown.to_string());

    let today = today_string(conn).context("query date for book")?;

    let mut persons = Vec::with_capacity(ordered_pids.len());

    for pid in &ordered_pids {
        let Some(person) = indexes.persons.get(pid) else {
            continue;
        };

        let generation = generation_map.get(pid).copied().unwrap_or(0);
        let is_root = root_pid.as_deref() == Some(pid.as_str());

        let resolve_name = |related_pid: &str| -> String {
            indexes
                .persons
                .get(related_pid)
                .and_then(|p| p.name.as_deref())
                .unwrap_or(lx.unknown)
                .to_string()
        };

        let parents: Vec<(String, String)> = indexes
            .rel_index
            .get(pid)
            .map(|rel| {
                rel.father
                    .iter()
                    .chain(rel.mother.iter())
                    .map(|ppid| (ppid.clone(), resolve_name(ppid)))
                    .collect()
            })
            .unwrap_or_default();

        let spouses: Vec<(String, String)> = indexes
            .rel_index
            .get(pid)
            .map(|rel| {
                rel.spouses
                    .iter()
                    .map(|spid| (spid.clone(), resolve_name(spid)))
                    .collect()
            })
            .unwrap_or_default();

        let children: Vec<(String, String)> = indexes
            .rel_index
            .get(pid)
            .map(|rel| {
                rel.children
                    .iter()
                    .map(|cpid| (cpid.clone(), resolve_name(cpid)))
                    .collect()
            })
            .unwrap_or_default();

        let notes: Vec<String> = indexes
            .notes_index
            .get(pid)
            .cloned()
            .unwrap_or_default();

        let sources: Vec<String> = indexes
            .sources_index
            .get(pid)
            .map(|v| {
                v.iter()
                    .filter_map(|s| s.title.clone())
                    .collect()
            })
            .unwrap_or_default();

        persons.push(BookPersonView {
            person_id: pid.clone(),
            name: person.name.clone().unwrap_or_else(|| lx.unknown.to_string()),
            generation,
            gender: person.gender.clone(),
            lifespan: person.lifespan.clone(),
            birth_date: person.birth_date.clone(),
            birth_place: person.birth_place.clone(),
            death_date: person.death_date.clone(),
            death_place: person.death_place.clone(),
            parents,
            spouses,
            children,
            notes,
            sources,
            is_root,
        });
    }

    Ok(BookStructuredView {
        root_pid,
        root_name,
        total_persons,
        today,
        persons,
    })
}
