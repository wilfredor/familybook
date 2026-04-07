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
use crate::gedcom::platform::GedcomPlatform;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportReport {
    pub created: u32,
    pub updated: u32,
    pub skipped: u32,
    pub errors: Vec<String>,
}

// ─── Preview / conflict-resolution types ────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictResolution {
    /// Update the existing person with data from the GEDCOM record.
    Update,
    /// Keep the existing person unchanged; ignore this GEDCOM record.
    Skip,
    /// Insert the GEDCOM record as a brand-new person even though a match was found.
    CreateNew,
}

impl Default for ConflictResolution {
    fn default() -> Self {
        ConflictResolution::Update
    }
}

/// A single GEDCOM individual that would update an existing DB person.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomConflict {
    /// GEDCOM xref of the incoming individual (e.g. "@I001@").
    pub xref: String,
    /// Cleaned name from the GEDCOM file.
    pub incoming_name: Option<String>,
    /// Birth year from the GEDCOM file.
    pub incoming_birth_year: Option<i64>,
    /// Birth place from the GEDCOM file.
    pub incoming_birth_place: Option<String>,
    /// ID of the matching person already in the DB.
    pub existing_id: String,
    /// Name of the matching person already in the DB.
    pub existing_name: Option<String>,
}

/// Dry-run summary of what a GEDCOM import would do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomPreview {
    pub platform: GedcomPlatform,
    pub total_individuals: usize,
    pub total_families: usize,
    pub would_create: usize,
    pub would_update: usize,
    pub would_skip: usize,
    /// Individuals that matched an existing DB person (need user resolution).
    pub conflicts: Vec<GedcomConflict>,
}

// ─── Preview (dry-run) ───────────────────────────────────────────────────────

/// Run a read-only pass over the GEDCOM data and return a preview of what
/// `import_gedcom_with_opts` would do. No writes are performed.
pub fn preview_gedcom(
    conn: &Connection,
    individuals: &[GedcomIndividual],
    families: &[GedcomFamily],
    platform: GedcomPlatform,
) -> Result<GedcomPreview> {
    let existing_people = load_existing_people(conn)?;
    let family_map: HashMap<String, GedcomFamily> = families
        .iter()
        .map(|f| (f.xref.clone(), f.clone()))
        .collect();

    // Snapshot of resolved IDs (mirrors the real import pass, but read-only).
    let mut xref_to_person_id = HashMap::<String, String>::new();
    let existing_ids: HashSet<String> = existing_people
        .iter()
        .map(|p| p.person_id.clone())
        .collect();
    let existing_by_id: HashMap<String, ExistingPerson> = existing_people
        .iter()
        .map(|p| (p.person_id.clone(), p.clone()))
        .collect();

    let mut would_create = 0usize;
    let mut would_update = 0usize;
    let mut would_skip = 0usize;
    let mut conflicts = Vec::<GedcomConflict>::new();

    let mut ordered: Vec<&GedcomIndividual> = individuals.iter().collect();
    ordered.sort_by_key(|i| i32::from(!i.famc.is_empty()));

    for indi in ordered {
        let cleaned_name = clean_gedcom_name(indi.name.as_deref());
        let name_norm = normalize_text(cleaned_name.as_deref().unwrap_or_default());
        let birth_year = extract_year(indi.birth_date.as_deref());
        let birth_place_norm = normalize_text(indi.birth_place.as_deref().unwrap_or_default());
        let death_year = extract_year(indi.death_date.as_deref());
        let fsid = resolve_fsid(indi);
        let father_known_id = resolve_father_known_id(indi, &family_map, &xref_to_person_id);

        let matched = find_matching_person(
            &existing_people,
            &name_norm,
            birth_year,
            &birth_place_norm,
            father_known_id.as_deref(),
            death_year,
            fsid.as_deref(),
        );

        if let Some(existing_id) = matched {
            xref_to_person_id.insert(indi.xref.clone(), existing_id.clone());
            let (changed, existing_name) = if let Some(existing) = existing_by_id.get(&existing_id)
            {
                let c = person_changed(existing, cleaned_name.as_ref(), indi, fsid.as_deref());
                (c, existing.name.clone())
            } else {
                (true, None) // Can't find it in the map — assume changed
            };
            if changed {
                would_update += 1;
                conflicts.push(GedcomConflict {
                    xref: indi.xref.clone(),
                    incoming_name: cleaned_name,
                    incoming_birth_year: birth_year,
                    incoming_birth_place: indi.birth_place.clone(),
                    existing_id,
                    existing_name,
                });
            } else {
                would_skip += 1;
            }
        } else {
            // New person — allocate a synthetic ID (without mutating a real counter)
            let fake_id = if let Some(ref fsid) = fsid {
                if !existing_ids.contains(fsid.as_str()) {
                    fsid.clone()
                } else {
                    format!("GED-preview-{}", indi.xref)
                }
            } else {
                format!("GED-preview-{}", indi.xref)
            };
            xref_to_person_id.insert(indi.xref.clone(), fake_id);
            would_create += 1;
        }
    }

    Ok(GedcomPreview {
        platform,
        total_individuals: individuals.len(),
        total_families: families.len(),
        would_create,
        would_update,
        would_skip,
        conflicts,
    })
}

// ─── Full import with options ────────────────────────────────────────────────

/// Import GEDCOM data with optional per-conflict resolution overrides and
/// platform-aware external ID storage.
///
/// * `resolutions` — map of GEDCOM xref → `ConflictResolution`.
///   Defaults to `Update` for any xref not present in the map.
pub fn import_gedcom_with_opts(
    conn: &Connection,
    individuals: &[GedcomIndividual],
    families: &[GedcomFamily],
    platform: &GedcomPlatform,
    resolutions: &HashMap<String, ConflictResolution>,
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

    let mut ordered: Vec<&GedcomIndividual> = individuals.iter().collect();
    ordered.sort_by_key(|i| i32::from(!i.famc.is_empty()));

    let mut generated_counter: usize = 1;

    for indi in ordered {
        let resolution = resolutions
            .get(indi.xref.as_str())
            .cloned()
            .unwrap_or_default();
        process_individual_with_opts(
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
            &resolution,
            platform,
        );
    }

    process_families(conn, families, &xref_to_person_id, &now, &mut report);

    Ok(report)
}

/// Simple import without platform-awareness or conflict resolution overrides.
/// Kept for backward-compat (tests, CLI, etc.).
pub fn import_gedcom(
    conn: &Connection,
    individuals: &[GedcomIndividual],
    families: &[GedcomFamily],
) -> Result<ImportReport> {
    import_gedcom_with_opts(
        conn,
        individuals,
        families,
        &GedcomPlatform::Generic,
        &HashMap::new(),
    )
}

#[allow(clippy::too_many_arguments)]
fn process_individual_with_opts(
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
    resolution: &ConflictResolution,
    platform: &GedcomPlatform,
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

    // Apply the user's conflict resolution choice.
    let effective_match = match resolution {
        ConflictResolution::Skip => {
            // If there's a match, skip this record entirely.
            if matched.is_some() {
                report.skipped = report.skipped.saturating_add(1);
                // Still need to register xref so family links work.
                if let Some(existing_id) = matched {
                    xref_to_person_id.insert(indi.xref.clone(), existing_id);
                }
                return;
            }
            matched
        }
        ConflictResolution::CreateNew => None, // Ignore any match; always create
        ConflictResolution::Update => matched,
    };

    if let Some(existing_id) = effective_match {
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
            platform,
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
            platform,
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
    platform: &GedcomPlatform,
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
    upsert_platform_ids_or_report(conn, existing_id, indi, platform, report);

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
    platform: &GedcomPlatform,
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
    upsert_platform_ids_or_report(conn, &person_id, indi, platform, report);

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

fn upsert_platform_ids_or_report(
    conn: &Connection,
    person_id: &str,
    indi: &GedcomIndividual,
    platform: &GedcomPlatform,
    report: &mut ImportReport,
) {
    let Some(tag) = platform.person_id_tag() else {
        return;
    };
    let Some(source) = platform.external_id_source() else {
        return;
    };
    for (custom_tag, value) in &indi.custom_tags {
        if custom_tag == tag {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ext = crate::domain::person::ExternalPersonId {
                source_system: source.to_string(),
                external_id: trimmed.to_string(),
            };
            if let Err(err) = crate::db::external_ids::upsert_external_id(conn, person_id, &ext) {
                report.errors.push(format!(
                    "Error storing {source} external_id for {person_id}: {err}"
                ));
            }
            break; // Only the first match matters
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
