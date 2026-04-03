use std::collections::{HashMap, HashSet};

use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;
use crate::gedcom::importer_indi::{
    ExistingPerson, allocate_person_id, build_person_raw_json, clean_gedcom_name, extract_year,
    find_matching_person, load_existing_people, normalize_text, person_changed,
    resolve_father_known_id, resolve_fsid, upsert_domain_tables_from_gedcom, upsert_person,
    upsert_person_media,
};
use crate::gedcom::parser::{GedcomFamily, GedcomIndividual};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportReport {
    pub created: u32,
    pub updated: u32,
    pub skipped: u32,
    pub errors: Vec<String>,
}

pub fn import_gedcom(
    conn: &Connection,
    individuals: &[GedcomIndividual],
    families: &[GedcomFamily],
) -> Result<ImportReport> {
    let mut report = ImportReport {
        created: 0,
        updated: 0,
        skipped: 0,
        errors: Vec::new(),
    };

    let now = db::events::utc_now();
    let mut existing_people = load_existing_people(conn)?;
    let mut existing_by_id: HashMap<String, ExistingPerson> = existing_people
        .iter()
        .map(|p| (p.person_id.clone(), p.clone()))
        .collect();

    let mut used_ids: HashSet<String> = existing_people
        .iter()
        .map(|p| p.person_id.clone())
        .collect();
    let mut xref_to_person_id = HashMap::<String, String>::new();

    let family_map: HashMap<String, GedcomFamily> = families
        .iter()
        .map(|f| (f.xref.clone(), f.clone()))
        .collect();

    let mut ordered_individuals: Vec<&GedcomIndividual> = individuals.iter().collect();
    ordered_individuals.sort_by_key(|indi| i32::from(!indi.famc.is_empty()));

    let mut generated_counter: usize = 1;

    for indi in ordered_individuals {
        process_individual(
            conn,
            indi,
            &family_map,
            &mut xref_to_person_id,
            &mut existing_people,
            &mut existing_by_id,
            &mut used_ids,
            &mut generated_counter,
            &now,
            &mut report,
        );
    }

    process_families(conn, families, &xref_to_person_id, &now, &mut report);

    Ok(report)
}

fn process_individual(
    conn: &Connection,
    indi: &GedcomIndividual,
    family_map: &HashMap<String, GedcomFamily>,
    xref_to_person_id: &mut HashMap<String, String>,
    existing_people: &mut Vec<ExistingPerson>,
    existing_by_id: &mut HashMap<String, ExistingPerson>,
    used_ids: &mut HashSet<String>,
    generated_counter: &mut usize,
    now: &str,
    report: &mut ImportReport,
) {
    let cleaned_name = clean_gedcom_name(indi.name.as_deref());
    let name_norm = normalize_text(cleaned_name.as_deref().unwrap_or_default());
    let birth_year = extract_year(indi.birth_date.as_deref());
    let birth_place_norm = normalize_text(indi.birth_place.as_deref().unwrap_or_default());
    let death_year = extract_year(indi.death_date.as_deref());

    let fsid = resolve_fsid(indi);
    let father_known_id = resolve_father_known_id(indi, family_map, xref_to_person_id);

    let matched = find_matching_person(
        existing_people,
        &name_norm,
        birth_year,
        &birth_place_norm,
        father_known_id.as_deref(),
        death_year,
        fsid.as_deref(),
    );

    if let Some(existing_id) = matched {
        update_existing_individual(
            conn,
            indi,
            &existing_id,
            &cleaned_name,
            &father_known_id,
            fsid.as_deref(),
            now,
            existing_people,
            existing_by_id,
            xref_to_person_id,
            report,
        );
    } else {
        create_new_individual(
            conn,
            indi,
            &cleaned_name,
            &father_known_id,
            birth_year,
            &birth_place_norm,
            death_year,
            fsid.as_deref(),
            now,
            existing_people,
            existing_by_id,
            used_ids,
            generated_counter,
            xref_to_person_id,
            report,
        );
    }
}

fn update_existing_individual(
    conn: &Connection,
    indi: &GedcomIndividual,
    existing_id: &str,
    cleaned_name: &Option<String>,
    father_known_id: &Option<String>,
    fsid: Option<&str>,
    now: &str,
    existing_people: &mut Vec<ExistingPerson>,
    existing_by_id: &mut HashMap<String, ExistingPerson>,
    xref_to_person_id: &mut HashMap<String, String>,
    report: &mut ImportReport,
) {
    let Some(existing) = existing_by_id.get(existing_id).cloned() else {
        report
            .errors
            .push(format!("No existing person found for {existing_id}"));
        return;
    };

    xref_to_person_id.insert(indi.xref.clone(), existing_id.to_string());

    let changed = person_changed(&existing, cleaned_name.as_ref(), indi, fsid);
    if !changed {
        report.skipped = report.skipped.saturating_add(1);
        return;
    }

    if let Err(err) = upsert_person(conn, existing_id, indi, cleaned_name.as_deref(), now, fsid) {
        report
            .errors
            .push(format!("Error actualizando {existing_id}: {err}"));
        return;
    }
    if let Err(err) = upsert_person_media(conn, existing_id, &indi.media, now) {
        report
            .errors
            .push(format!("Error media GEDCOM {existing_id}: {err}"));
        return;
    }
    if let Err(err) = upsert_domain_tables_from_gedcom(conn, existing_id, indi, fsid) {
        report
            .errors
            .push(format!("Error domain tables GEDCOM {existing_id}: {err}"));
    }

    if let Some(entry) = existing_people
        .iter_mut()
        .find(|p| p.person_id == existing_id)
    {
        entry.name.clone_from(cleaned_name);
        entry.name_norm = normalize_text(cleaned_name.as_deref().unwrap_or_default());
        entry.father_id.clone_from(father_known_id);
        entry.birth_date.clone_from(&indi.birth_date);
        entry.birth_year = extract_year(indi.birth_date.as_deref());
        entry.birth_place.clone_from(&indi.birth_place);
        entry.birth_place_norm = normalize_text(indi.birth_place.as_deref().unwrap_or_default());
        entry.death_date.clone_from(&indi.death_date);
        entry.death_year = extract_year(indi.death_date.as_deref());
        entry.raw_json = build_person_raw_json(indi, fsid).unwrap_or_else(|_| "{}".to_string());
        existing_by_id.insert(existing_id.to_string(), entry.clone());
    }

    report.updated = report.updated.saturating_add(1);
}

#[allow(clippy::too_many_arguments)]
fn create_new_individual(
    conn: &Connection,
    indi: &GedcomIndividual,
    cleaned_name: &Option<String>,
    father_known_id: &Option<String>,
    birth_year: Option<i64>,
    birth_place_norm: &str,
    death_year: Option<i64>,
    fsid: Option<&str>,
    now: &str,
    existing_people: &mut Vec<ExistingPerson>,
    existing_by_id: &mut HashMap<String, ExistingPerson>,
    used_ids: &mut HashSet<String>,
    generated_counter: &mut usize,
    xref_to_person_id: &mut HashMap<String, String>,
    report: &mut ImportReport,
) {
    let person_id = allocate_person_id(fsid, used_ids, generated_counter);
    if let Err(err) = upsert_person(conn, &person_id, indi, cleaned_name.as_deref(), now, fsid) {
        report
            .errors
            .push(format!("Error creando {}: {err}", indi.xref));
        return;
    }
    if let Err(err) = upsert_person_media(conn, &person_id, &indi.media, now) {
        report
            .errors
            .push(format!("Error media GEDCOM {}: {err}", indi.xref));
        return;
    }
    if let Err(err) = upsert_domain_tables_from_gedcom(conn, &person_id, indi, fsid) {
        report
            .errors
            .push(format!("Error domain tables GEDCOM {}: {err}", indi.xref));
    }

    let candidate = ExistingPerson {
        person_id: person_id.clone(),
        name: cleaned_name.clone(),
        name_norm: normalize_text(cleaned_name.as_deref().unwrap_or_default()),
        father_id: father_known_id.clone(),
        birth_date: indi.birth_date.clone(),
        birth_year,
        birth_place: indi.birth_place.clone(),
        birth_place_norm: birth_place_norm.to_string(),
        death_date: indi.death_date.clone(),
        death_year,
        raw_json: build_person_raw_json(indi, fsid).unwrap_or_else(|_| "{}".to_string()),
    };
    existing_people.push(candidate.clone());
    existing_by_id.insert(person_id.clone(), candidate);
    xref_to_person_id.insert(indi.xref.clone(), person_id);
    report.created = report.created.saturating_add(1);
}

fn process_families(
    conn: &Connection,
    families: &[GedcomFamily],
    xref_to_person_id: &HashMap<String, String>,
    now: &str,
    report: &mut ImportReport,
) {
    for fam in families {
        let husb = fam
            .husband
            .as_ref()
            .and_then(|xref| xref_to_person_id.get(xref))
            .cloned();
        let wife = fam
            .wife
            .as_ref()
            .and_then(|xref| xref_to_person_id.get(xref))
            .cloned();

        if let (Some(a), Some(b)) = (husb.as_deref(), wife.as_deref()) {
            upsert_rel_or_report(conn, a, "spouses", b, now, report);
            upsert_rel_or_report(conn, b, "spouses", a, now, report);
        }

        for child_xref in &fam.children {
            let Some(child_id) = xref_to_person_id.get(child_xref).cloned() else {
                continue;
            };

            if let Some(father_id) = husb.as_deref() {
                upsert_rel_or_report(conn, &child_id, "father", father_id, now, report);
                upsert_rel_or_report(conn, father_id, "children", &child_id, now, report);
            }
            if let Some(mother_id) = wife.as_deref() {
                upsert_rel_or_report(conn, &child_id, "mother", mother_id, now, report);
                upsert_rel_or_report(conn, mother_id, "children", &child_id, now, report);
            }
        }
    }
}

fn upsert_rel_or_report(
    conn: &Connection,
    person_id: &str,
    rel_type: &str,
    related_id: &str,
    now: &str,
    report: &mut ImportReport,
) {
    if let Err(err) =
        db::relationships::upsert_relationship(conn, person_id, rel_type, related_id, now)
    {
        report.errors.push(format!(
            "Relationship error {rel_type} {person_id}->{related_id}: {err}"
        ));
    }
}
