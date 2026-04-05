use std::collections::BTreeMap;

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde::Serialize;

mod loaders;
mod normalizers;

#[derive(Debug, Serialize, Clone)]
pub struct PersonDetail {
    pub person: PersonDetailPerson,
    pub facts: Vec<PersonFact>,
    pub relationships: Vec<RelationshipRow>,
    pub grouped_relationships: BTreeMap<String, Vec<GroupedRelationship>>,
    pub related_people: BTreeMap<String, RelatedPersonSummary>,
    pub stats: PersonDetailStats,
    pub biography: Option<PersonBiography>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonDetailPerson {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    pub updated_at: String,
    pub last_fetched_at: Option<String>,
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    pub portrait_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonFact {
    pub seq: i64,
    /// Row id in `person_facts_v2`, if the fact came from that table (None for legacy/FS facts).
    pub fact_id: Option<i64>,
    pub fact_type: String,
    pub fact_label: String,
    pub fact_group: String,
    pub date_original: Option<String>,
    pub place_original: Option<String>,
    pub fact_value: Option<String>,
    pub fact_url: Option<String>,
    pub has_visible_value: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct RelationshipRow {
    pub relation_type: String,
    pub related_person_id: String,
    pub fs_relationship_id: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct GroupedRelationship {
    pub relation_type: String,
    pub related_person_id: String,
    pub fs_relationship_id: Option<String>,
    pub related_person: Option<RelatedPersonSummary>,
}

#[derive(Debug, Serialize, Clone)]
pub struct RelatedPersonSummary {
    pub person_id: String,
    pub name: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    pub portrait_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonDetailStats {
    pub facts: usize,
    pub relationships: usize,
    pub parents: usize,
    pub spouses: usize,
    pub children: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonBiography {
    pub text: String,
    pub source: String,
    pub label: String,
}

pub fn get_person_detail(conn: &Connection, person_id: &str) -> Result<Option<PersonDetail>> {
    let Some(person) = loaders::load_person_detail_person(conn, person_id)
        .with_context(|| format!("load person row for {person_id}"))?
    else {
        return Ok(None);
    };

    let facts = loaders::list_person_detail_facts(conn, person_id)
        .with_context(|| format!("list facts for {person_id}"))?;
    let note_rows = loaders::list_person_detail_notes(conn, person_id)
        .with_context(|| format!("list notes for {person_id}"))?;
    let relationships = loaders::list_person_detail_relationships(conn, person_id)
        .with_context(|| format!("list relationships for {person_id}"))?;
    let related_ids = loaders::collect_related_ids(&relationships);
    let related_people = loaders::list_related_people(conn, &related_ids)
        .with_context(|| format!("list related people for {person_id}"))?;

    let mut grouped_relationships: BTreeMap<String, Vec<GroupedRelationship>> = BTreeMap::new();
    grouped_relationships.insert("father".to_string(), Vec::new());
    grouped_relationships.insert("mother".to_string(), Vec::new());
    grouped_relationships.insert("parent".to_string(), Vec::new()); // generic (gender unknown)
    grouped_relationships.insert("spouses".to_string(), Vec::new());
    grouped_relationships.insert("children".to_string(), Vec::new());

    for rel in &relationships {
        let group_key = normalizers::normalize_relation_group(&rel.relation_type);
        let grouped = GroupedRelationship {
            relation_type: rel.relation_type.clone(),
            related_person_id: rel.related_person_id.clone(),
            fs_relationship_id: rel.fs_relationship_id.clone(),
            related_person: related_people.get(&rel.related_person_id).cloned(),
        };

        grouped_relationships
            .entry(group_key)
            .or_default()
            .push(grouped);
    }

    let stats = PersonDetailStats {
        facts: facts.len(),
        relationships: relationships.len(),
        parents: grouped_relationships.get("father").map_or(0, Vec::len)
            + grouped_relationships.get("mother").map_or(0, Vec::len)
            + grouped_relationships.get("parent").map_or(0, Vec::len),
        spouses: grouped_relationships.get("spouses").map_or(0, Vec::len),
        children: grouped_relationships.get("children").map_or(0, Vec::len),
    };

    let biography = normalizers::extract_biography(&facts, &note_rows);

    Ok(Some(PersonDetail {
        person,
        facts,
        relationships,
        grouped_relationships,
        related_people,
        stats,
        biography,
    }))
}
