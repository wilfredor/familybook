use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::db;
use crate::db::{external_ids, person_facts_v2, person_names};
use crate::domain::person::{
    DateQualifier, ExternalPersonId, FactType, NormalizedDate, PersonFact, PersonName,
};
use crate::gedcom::parser::{GedcomFamily, GedcomIndividual, GedcomMedia};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportReport {
    pub created: u32,
    pub updated: u32,
    pub skipped: u32,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
struct ExistingPerson {
    person_id: String,
    name: Option<String>,
    name_norm: String,
    father_id: Option<String>,
    birth_date: Option<String>,
    birth_year: Option<i64>,
    birth_place: Option<String>,
    birth_place_norm: String,
    death_date: Option<String>,
    death_year: Option<i64>,
    raw_json: String,
}

#[allow(clippy::too_many_lines)]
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
            let Some(existing) = existing_by_id.get(&existing_id).cloned() else {
                report.errors.push(format!(
                    "No se encontro persona existente para {existing_id}"
                ));
                continue;
            };

            xref_to_person_id.insert(indi.xref.clone(), existing_id.clone());

            let changed = person_changed(&existing, cleaned_name.as_ref(), indi, fsid.as_deref());
            if !changed {
                report.skipped = report.skipped.saturating_add(1);
                continue;
            }

            if let Err(err) = upsert_person(
                conn,
                &existing_id,
                indi,
                cleaned_name.as_deref(),
                &now,
                fsid.as_deref(),
            ) {
                report
                    .errors
                    .push(format!("Error actualizando {existing_id}: {err}"));
                continue;
            }
            if let Err(err) = upsert_person_media(conn, &existing_id, &indi.media, &now) {
                report
                    .errors
                    .push(format!("Error media GEDCOM {existing_id}: {err}"));
                continue;
            }
            if let Err(err) =
                upsert_domain_tables_from_gedcom(conn, &existing_id, indi, fsid.as_deref())
            {
                report
                    .errors
                    .push(format!("Error domain tables GEDCOM {existing_id}: {err}"));
            }

            if let Some(entry) = existing_people
                .iter_mut()
                .find(|p| p.person_id == existing_id)
            {
                entry.name.clone_from(&cleaned_name);
                entry.name_norm = normalize_text(cleaned_name.as_deref().unwrap_or_default());
                entry.father_id.clone_from(&father_known_id);
                entry.birth_date.clone_from(&indi.birth_date);
                entry.birth_year = extract_year(indi.birth_date.as_deref());
                entry.birth_place.clone_from(&indi.birth_place);
                entry.birth_place_norm =
                    normalize_text(indi.birth_place.as_deref().unwrap_or_default());
                entry.death_date.clone_from(&indi.death_date);
                entry.death_year = extract_year(indi.death_date.as_deref());
                entry.raw_json = build_person_raw_json(indi, fsid.as_deref())
                    .unwrap_or_else(|_| "{}".to_string());
                existing_by_id.insert(existing_id.clone(), entry.clone());
            }

            report.updated = report.updated.saturating_add(1);
            continue;
        }

        let person_id = allocate_person_id(fsid.as_deref(), &mut used_ids, &mut generated_counter);
        if let Err(err) = upsert_person(
            conn,
            &person_id,
            indi,
            cleaned_name.as_deref(),
            &now,
            fsid.as_deref(),
        ) {
            report
                .errors
                .push(format!("Error creando {}: {err}", indi.xref));
            continue;
        }
        if let Err(err) = upsert_person_media(conn, &person_id, &indi.media, &now) {
            report
                .errors
                .push(format!("Error media GEDCOM {}: {err}", indi.xref));
            continue;
        }
        if let Err(err) = upsert_domain_tables_from_gedcom(conn, &person_id, indi, fsid.as_deref())
        {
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
            birth_place_norm,
            death_date: indi.death_date.clone(),
            death_year,
            raw_json: build_person_raw_json(indi, fsid.as_deref())
                .unwrap_or_else(|_| "{}".to_string()),
        };
        existing_people.push(candidate.clone());
        existing_by_id.insert(person_id.clone(), candidate);
        xref_to_person_id.insert(indi.xref.clone(), person_id);
        report.created = report.created.saturating_add(1);
    }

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
            if let Err(err) = upsert_relationship(conn, a, "spouses", b, &now) {
                report
                    .errors
                    .push(format!("Error relacion spouses {a}->{b}: {err}"));
            }
            if let Err(err) = upsert_relationship(conn, b, "spouses", a, &now) {
                report
                    .errors
                    .push(format!("Error relacion spouses {b}->{a}: {err}"));
            }
        }

        for child_xref in &fam.children {
            let Some(child_id) = xref_to_person_id.get(child_xref).cloned() else {
                continue;
            };

            if let Some(father_id) = husb.as_deref() {
                if let Err(err) = upsert_relationship(conn, &child_id, "father", father_id, &now) {
                    report.errors.push(format!(
                        "Error relacion father {child_id}->{father_id}: {err}"
                    ));
                }
                if let Err(err) = upsert_relationship(conn, father_id, "children", &child_id, &now)
                {
                    report.errors.push(format!(
                        "Error relacion children {father_id}->{child_id}: {err}"
                    ));
                }
            }

            if let Some(mother_id) = wife.as_deref() {
                if let Err(err) = upsert_relationship(conn, &child_id, "mother", mother_id, &now) {
                    report.errors.push(format!(
                        "Error relacion mother {child_id}->{mother_id}: {err}"
                    ));
                }
                if let Err(err) = upsert_relationship(conn, mother_id, "children", &child_id, &now)
                {
                    report.errors.push(format!(
                        "Error relacion children {mother_id}->{child_id}: {err}"
                    ));
                }
            }
        }
    }

    Ok(report)
}

fn load_existing_people(conn: &Connection) -> Result<Vec<ExistingPerson>> {
    let mut father_by_person = HashMap::<String, String>::new();
    let mut rel_stmt = conn
        .prepare(
            "
            SELECT person_id, related_person_id
            FROM relationships
            WHERE relation_type = 'father'
            ",
        )
        .context("prepare load_existing_people father relationships")?;
    let rel_rows = rel_stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query load_existing_people father relationships")?;
    for row in rel_rows {
        let (person_id, father_id) = row.context("decode father relationship row")?;
        father_by_person.insert(person_id, father_id);
    }

    let mut stmt = conn
        .prepare(
            "
            SELECT person_id, name, birth_date, birth_place, death_date, raw_json
            FROM persons
            ",
        )
        .context("prepare load_existing_people")?;

    let rows = stmt
        .query_map([], |row| {
            let person_id: String = row.get(0)?;
            let name: Option<String> = row.get(1)?;
            let birth_date: Option<String> = row.get(2)?;
            let birth_place: Option<String> = row.get(3)?;
            let death_date: Option<String> = row.get(4)?;
            let raw_json: String = row.get(5)?;

            Ok(ExistingPerson {
                name_norm: normalize_text(name.as_deref().unwrap_or_default()),
                father_id: father_by_person.get(&person_id).cloned(),
                birth_year: extract_year(birth_date.as_deref()),
                birth_place_norm: normalize_text(birth_place.as_deref().unwrap_or_default()),
                death_year: extract_year(death_date.as_deref()),
                person_id,
                name,
                birth_date,
                birth_place,
                death_date,
                raw_json,
            })
        })
        .context("query load_existing_people")?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .context("collect load_existing_people")
}

fn person_changed(
    existing: &ExistingPerson,
    cleaned_name: Option<&String>,
    indi: &GedcomIndividual,
    fsid: Option<&str>,
) -> bool {
    if normalize_text(existing.name.as_deref().unwrap_or_default())
        != normalize_text(cleaned_name.map(String::as_str).unwrap_or_default())
    {
        return true;
    }

    if normalize_text(existing.birth_place.as_deref().unwrap_or_default())
        != normalize_text(indi.birth_place.as_deref().unwrap_or_default())
    {
        return true;
    }

    if existing.birth_date.as_deref().map(str::trim) != indi.birth_date.as_deref().map(str::trim) {
        return true;
    }

    if existing.death_date.as_deref().map(str::trim) != indi.death_date.as_deref().map(str::trim) {
        return true;
    }

    if let Some(fsid) = fsid
        && !existing.person_id.eq_ignore_ascii_case(fsid)
        && !existing.raw_json.contains(fsid)
    {
        return true;
    }

    false
}

fn upsert_person(
    conn: &Connection,
    person_id: &str,
    indi: &GedcomIndividual,
    cleaned_name: Option<&str>,
    now: &str,
    fsid: Option<&str>,
) -> Result<()> {
    let gender = normalize_gender(indi.sex.as_deref());
    let lifespan = build_lifespan(indi.birth_date.as_deref(), indi.death_date.as_deref());
    let raw_json = build_person_raw_json(indi, fsid)?;

    conn.execute(
        "
        INSERT INTO persons(
            person_id,
            name,
            gender,
            lifespan,
            birth_date,
            birth_place,
            death_date,
            death_place,
            raw_json,
            updated_at
        )
        VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(person_id) DO UPDATE SET
            name = excluded.name,
            gender = excluded.gender,
            lifespan = excluded.lifespan,
            birth_date = excluded.birth_date,
            birth_place = excluded.birth_place,
            death_date = excluded.death_date,
            death_place = excluded.death_place,
            raw_json = excluded.raw_json,
            updated_at = excluded.updated_at
        ",
        params![
            person_id,
            cleaned_name,
            gender,
            lifespan,
            indi.birth_date,
            indi.birth_place,
            indi.death_date,
            indi.death_place,
            raw_json,
            now,
        ],
    )
    .with_context(|| format!("upsert person {person_id}"))?;

    Ok(())
}

fn upsert_relationship(
    conn: &Connection,
    person_id: &str,
    relation_type: &str,
    related_person_id: &str,
    now: &str,
) -> Result<()> {
    conn.execute(
        "
        INSERT INTO relationships(
            person_id,
            relation_type,
            related_person_id,
            value_json,
            fs_relationship_id,
            updated_at
        )
        VALUES(?1, ?2, ?3, '{}', NULL, ?4)
        ON CONFLICT(person_id, relation_type, related_person_id) DO UPDATE SET
            value_json = excluded.value_json,
            updated_at = excluded.updated_at
        ",
        params![person_id, relation_type, related_person_id, now],
    )
    .with_context(|| {
        format!("upsert relationship {person_id}:{relation_type}:{related_person_id}")
    })?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn upsert_person_media(
    conn: &Connection,
    person_id: &str,
    media_items: &[GedcomMedia],
    now: &str,
) -> Result<()> {
    conn.execute(
        "DELETE FROM media_items WHERE person_id = ?1 AND media_key LIKE 'gedcom:%'",
        params![person_id],
    )
    .with_context(|| format!("delete GEDCOM media for {person_id}"))?;

    let mut seen = HashSet::<String>::new();
    let mut portrait_assigned = false;

    for (idx, media) in media_items.iter().enumerate() {
        let file = media
            .file
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string);
        let Some(file) = file else { continue };

        let dedupe_key = format!(
            "{}|{}|{}",
            file,
            media.title.as_deref().unwrap_or_default(),
            media.media_type.as_deref().unwrap_or_default()
        );
        if !seen.insert(dedupe_key) {
            continue;
        }

        let kind =
            infer_gedcom_media_kind(&file, media.format.as_deref(), media.media_type.as_deref());
        let media_role = if kind == "image" && !portrait_assigned {
            portrait_assigned = true;
            "portrait"
        } else {
            kind
        };
        let mime_type = infer_gedcom_mime_type(&file, media.format.as_deref());
        let remote_url = if is_http_url(&file) {
            Some(file.clone())
        } else {
            None
        };
        let local_path = if remote_url.is_none() {
            Some(file.clone())
        } else {
            None
        };
        let status = if remote_url.is_some() {
            "remote"
        } else if local_path
            .as_deref()
            .map(Path::new)
            .is_some_and(Path::exists)
        {
            "linked"
        } else {
            "indexed"
        };
        let title = media
            .title
            .clone()
            .or_else(|| basename_from_location(&file))
            .filter(|value| !value.trim().is_empty());
        let raw_json = serde_json::to_string(media).context("serialize GEDCOM media")?;

        let key_source = media
            .media_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map_or_else(|| format!("inline:{idx}:{file}"), ToString::to_string);
        let media_key = format!(
            "gedcom:{person_id}:{}",
            normalized_media_key_component(&key_source)
        );

        conn.execute(
            "
            INSERT INTO media_items(
                media_key, person_id, media_role, title, remote_url, local_path,
                mime_type, bytes_size, sha256, status, raw_json, memory_key, source_key, updated_at
            )
            VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, NULL, ?8, ?9, NULL, NULL, ?10)
            ON CONFLICT(media_key) DO UPDATE SET
                person_id = excluded.person_id,
                media_role = excluded.media_role,
                title = excluded.title,
                remote_url = excluded.remote_url,
                local_path = excluded.local_path,
                mime_type = excluded.mime_type,
                bytes_size = excluded.bytes_size,
                sha256 = excluded.sha256,
                status = excluded.status,
                raw_json = excluded.raw_json,
                memory_key = excluded.memory_key,
                source_key = excluded.source_key,
                updated_at = excluded.updated_at
            ",
            params![
                media_key, person_id, media_role, title, remote_url, local_path, mime_type, status,
                raw_json, now
            ],
        )
        .with_context(|| format!("upsert GEDCOM media for {person_id}"))?;
    }

    Ok(())
}

fn find_matching_person(
    existing_people: &[ExistingPerson],
    name_norm: &str,
    birth_year: Option<i64>,
    birth_place_norm: &str,
    father_known_id: Option<&str>,
    death_year: Option<i64>,
    fsid: Option<&str>,
) -> Option<String> {
    if let Some(fsid) = fsid {
        for existing in existing_people {
            if existing.person_id.eq_ignore_ascii_case(fsid) || existing.raw_json.contains(fsid) {
                return Some(existing.person_id.clone());
            }
        }
    }

    if let Some(by) = birth_year {
        for existing in existing_people {
            if existing.name_norm == name_norm && year_delta(existing.birth_year, Some(by)) <= 1 {
                return Some(existing.person_id.clone());
            }
        }
    }

    if let Some(by) = birth_year
        && !birth_place_norm.is_empty()
    {
        for existing in existing_people {
            if existing.name_norm == name_norm
                && existing.birth_place_norm == birth_place_norm
                && year_delta(existing.birth_year, Some(by)) <= 2
            {
                return Some(existing.person_id.clone());
            }
        }
    }

    if let (Some(by), Some(father_id)) = (birth_year, father_known_id) {
        for existing in existing_people {
            if existing.name_norm == name_norm
                && year_delta(existing.birth_year, Some(by)) <= 3
                && has_father_relationship(existing, father_id)
            {
                return Some(existing.person_id.clone());
            }
        }
    }

    if let Some(dy) = death_year {
        for existing in existing_people {
            if existing.name_norm == name_norm && year_delta(existing.death_year, Some(dy)) <= 1 {
                return Some(existing.person_id.clone());
            }
        }
    }

    None
}

fn has_father_relationship(existing: &ExistingPerson, father_id: &str) -> bool {
    existing.father_id.as_deref() == Some(father_id)
}

const fn year_delta(left: Option<i64>, right: Option<i64>) -> i64 {
    match (left, right) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => i64::MAX,
    }
}

fn resolve_father_known_id(
    indi: &GedcomIndividual,
    family_map: &HashMap<String, GedcomFamily>,
    xref_to_person_id: &HashMap<String, String>,
) -> Option<String> {
    for family_xref in &indi.famc {
        if let Some(family) = family_map.get(family_xref)
            && let Some(father_xref) = family.husband.as_deref()
            && let Some(person_id) = xref_to_person_id.get(father_xref)
        {
            return Some(person_id.clone());
        }
    }
    None
}

fn resolve_fsid(indi: &GedcomIndividual) -> Option<String> {
    if let Some(fsid) = indi
        .fsid
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        return Some(fsid.to_string());
    }

    for (tag, value) in &indi.custom_tags {
        if tag == "_1_EXTERN_ID" {
            let trimmed = value.trim();
            if let Some(rest) = trimmed.strip_prefix("FSID:") {
                let fsid = rest.trim();
                if !fsid.is_empty() {
                    return Some(fsid.to_string());
                }
            }
        }
    }

    None
}

fn allocate_person_id(
    fsid: Option<&str>,
    used_ids: &mut HashSet<String>,
    counter: &mut usize,
) -> String {
    if let Some(fsid) = fsid {
        let trimmed = fsid.trim();
        if !trimmed.is_empty() && !used_ids.contains(trimmed) {
            let chosen = trimmed.to_string();
            used_ids.insert(chosen.clone());
            return chosen;
        }
    }

    loop {
        let candidate = format!("GED-{counter:07}");
        *counter += 1;
        if used_ids.insert(candidate.clone()) {
            return candidate;
        }
    }
}

fn build_person_raw_json(indi: &GedcomIndividual, fsid: Option<&str>) -> Result<String> {
    let payload = serde_json::json!({
        "source": "gedcom_import",
        "xref": indi.xref,
        "name": indi.name,
        "sex": indi.sex,
        "birth_date": indi.birth_date,
        "birth_place": indi.birth_place,
        "death_date": indi.death_date,
        "death_place": indi.death_place,
        "famc": indi.famc,
        "fams": indi.fams,
        "fsid": fsid,
        "media": indi.media,
        "custom_tags": indi.custom_tags,
    });

    serde_json::to_string(&payload).context("serialize imported person raw_json")
}

fn normalize_gender(value: Option<&str>) -> Option<String> {
    let first = value.and_then(|v| v.chars().next())?;
    match first {
        'M' | 'm' => Some("M".to_string()),
        'F' | 'f' => Some("F".to_string()),
        _ => Some("U".to_string()),
    }
}

fn build_lifespan(birth_date: Option<&str>, death_date: Option<&str>) -> Option<String> {
    let birth_year = extract_year(birth_date);
    let death_year = extract_year(death_date);

    match (birth_year, death_year) {
        (Some(b), Some(d)) => Some(format!("{b}-{d}")),
        (Some(b), None) => Some(format!("{b}-")),
        (None, Some(d)) => Some(format!("-{d}")),
        (None, None) => None,
    }
}

fn clean_gedcom_name(name: Option<&str>) -> Option<String> {
    let raw = name?.trim();
    if raw.is_empty() {
        return None;
    }

    let cleaned = raw.replace('/', " ");
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn extract_year(value: Option<&str>) -> Option<i64> {
    let text = value?.trim();
    if text.is_empty() {
        return None;
    }

    for token in text.split(|c: char| !c.is_ascii_digit()) {
        if token.len() == 4
            && let Ok(year) = token.parse::<i64>()
            && (1000..=2100).contains(&year)
        {
            return Some(year);
        }
    }

    None
}

fn normalize_text(value: &str) -> String {
    let lowered = value.trim().to_lowercase();
    let no_accents: String = lowered.nfd().filter(|ch| !is_combining_mark(*ch)).collect();

    let mut normalized = String::new();
    let mut prev_space = false;
    for ch in no_accents.chars() {
        let keep = ch.is_ascii_alphanumeric();
        if keep {
            normalized.push(ch);
            prev_space = false;
        } else if !prev_space {
            normalized.push(' ');
            prev_space = true;
        }
    }

    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_http_url(value: &str) -> bool {
    let lowered = value.to_ascii_lowercase();
    lowered.starts_with("https://") || lowered.starts_with("http://")
}

fn basename_from_location(value: &str) -> Option<String> {
    let without_query = value.split('?').next().unwrap_or(value);
    let without_fragment = without_query.split('#').next().unwrap_or(without_query);
    let candidate = without_fragment
        .rsplit('/')
        .next()
        .unwrap_or(without_fragment);
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn infer_gedcom_media_kind(
    file: &str,
    format: Option<&str>,
    media_type: Option<&str>,
) -> &'static str {
    let joined = format!(
        "{} {} {}",
        file.to_ascii_lowercase(),
        format.unwrap_or_default().to_ascii_lowercase(),
        media_type.unwrap_or_default().to_ascii_lowercase()
    );

    if has_any_token(
        &joined,
        &[
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "image", "photo",
            "portrait",
        ],
    ) {
        "image"
    } else if has_any_token(
        &joined,
        &["mp3", "wav", "m4a", "aac", "flac", "ogg", "audio", "sound"],
    ) {
        "audio"
    } else if has_any_token(
        &joined,
        &["mp4", "mov", "avi", "mkv", "webm", "video", "film"],
    ) {
        "video"
    } else if has_any_token(
        &joined,
        &[
            "pdf", "doc", "docx", "txt", "rtf", "odt", "xls", "xlsx", "ppt", "pptx", "xml", "json",
            "html", "record", "document",
        ],
    ) {
        "document"
    } else {
        "attachment"
    }
}

fn infer_gedcom_mime_type(file: &str, format: Option<&str>) -> Option<String> {
    let extension = file
        .split('?')
        .next()
        .unwrap_or(file)
        .split('#')
        .next()
        .unwrap_or(file)
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let normalized_format = format.unwrap_or_default().trim().to_ascii_lowercase();
    let key = if extension.is_empty() {
        normalized_format
    } else {
        extension
    };

    match key.as_str() {
        "jpg" | "jpeg" => Some("image/jpeg".to_string()),
        "png" => Some("image/png".to_string()),
        "gif" => Some("image/gif".to_string()),
        "webp" => Some("image/webp".to_string()),
        "bmp" => Some("image/bmp".to_string()),
        "tif" | "tiff" => Some("image/tiff".to_string()),
        "pdf" => Some("application/pdf".to_string()),
        "txt" => Some("text/plain".to_string()),
        "json" => Some("application/json".to_string()),
        "xml" => Some("application/xml".to_string()),
        "mp3" => Some("audio/mpeg".to_string()),
        "wav" => Some("audio/wav".to_string()),
        "m4a" => Some("audio/mp4".to_string()),
        "ogg" => Some("audio/ogg".to_string()),
        "mp4" => Some("video/mp4".to_string()),
        "mov" => Some("video/quicktime".to_string()),
        "webm" => Some("video/webm".to_string()),
        "doc" => Some("application/msword".to_string()),
        "docx" => Some(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document".to_string(),
        ),
        "xls" => Some("application/vnd.ms-excel".to_string()),
        "xlsx" => {
            Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string())
        }
        "ppt" => Some("application/vnd.ms-powerpoint".to_string()),
        "pptx" => Some(
            "application/vnd.openxmlformats-officedocument.presentationml.presentation".to_string(),
        ),
        _ => None,
    }
}

fn normalized_media_key_component(value: &str) -> String {
    let mut compact = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            compact.push(ch.to_ascii_lowercase());
        } else {
            compact.push('_');
        }
    }
    let collapsed = compact
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let key = if collapsed.is_empty() {
        short_hash(value)
    } else {
        collapsed
    };
    if key.len() > 80 {
        format!("{}{}", &key[..60], short_hash(value))
    } else {
        key
    }
}

fn short_hash(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    let mut out = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn has_any_token(haystack: &str, tokens: &[&str]) -> bool {
    tokens.iter().any(|token| haystack.contains(token))
}

// ---------------------------------------------------------------------------
// Domain tables integration
// ---------------------------------------------------------------------------

fn upsert_domain_tables_from_gedcom(
    conn: &Connection,
    person_id: &str,
    indi: &GedcomIndividual,
    fsid: Option<&str>,
) -> Result<()> {
    // 1. person_names — parse "Given /Surname/" format
    let (given_name, surname) = parse_gedcom_name_parts(indi.name.as_deref());
    if given_name.is_some() || surname.is_some() {
        conn.execute(
            "DELETE FROM person_names WHERE person_id = ?1",
            rusqlite::params![person_id],
        )
        .with_context(|| format!("delete person_names for gedcom {person_id}"))?;

        let full_text = {
            let mut parts = Vec::new();
            if let Some(ref g) = given_name {
                parts.push(g.as_str());
            }
            if let Some(ref s) = surname {
                parts.push(s.as_str());
            }
            parts.join(" ")
        };

        let name = PersonName {
            name_type: crate::domain::person::NameType::Birth,
            preferred: true,
            full_text,
            given_name: given_name.clone(),
            surname: surname.clone(),
            prefix: None,
            suffix: None,
            language: None,
        };
        person_names::insert_person_name(conn, person_id, &name)
            .with_context(|| format!("insert person_name for gedcom {person_id}"))?;
    }

    // 2. person_facts_v2 — birth and death
    conn.execute(
        "DELETE FROM person_facts_v2 WHERE person_id = ?1 AND fact_type IN ('birth', 'death')",
        rusqlite::params![person_id],
    )
    .with_context(|| format!("delete person_facts_v2 for gedcom {person_id}"))?;

    let (birth_norm, birth_qualifier) = parse_gedcom_date_to_domain(indi.birth_date.as_deref());
    if birth_norm.is_some() || indi.birth_place.is_some() {
        let fact = PersonFact {
            fact_type: FactType::Birth,
            date_original: indi.birth_date.clone(),
            date_normalized: birth_norm,
            date_qualifier: birth_qualifier,
            place_original: indi.birth_place.clone(),
            place_normalized: indi.birth_place.clone(),
            value: None,
            is_primary: true,
        };
        person_facts_v2::insert_person_fact(conn, person_id, &fact, 0)
            .with_context(|| format!("insert birth fact for gedcom {person_id}"))?;
    }

    let (death_norm, death_qualifier) = parse_gedcom_date_to_domain(indi.death_date.as_deref());
    if death_norm.is_some() || indi.death_place.is_some() {
        let fact = PersonFact {
            fact_type: FactType::Death,
            date_original: indi.death_date.clone(),
            date_normalized: death_norm,
            date_qualifier: death_qualifier,
            place_original: indi.death_place.clone(),
            place_normalized: indi.death_place.clone(),
            value: None,
            is_primary: true,
        };
        person_facts_v2::insert_person_fact(conn, person_id, &fact, 1)
            .with_context(|| format!("insert death fact for gedcom {person_id}"))?;
    }

    // 3. person_external_ids — fsid
    if let Some(fsid) = fsid {
        let ext = ExternalPersonId {
            source_system: "familysearch".to_string(),
            external_id: fsid.to_string(),
        };
        external_ids::upsert_external_id(conn, person_id, &ext)
            .with_context(|| format!("upsert external_id for gedcom {person_id}"))?;
    }

    Ok(())
}

/// Parse GEDCOM name format "Given Names /Surname/" → (given_name, surname).
fn parse_gedcom_name_parts(raw: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(raw) = raw else {
        return (None, None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return (None, None);
    }

    // Split on slashes to extract surname delimited by /Surname/
    let mut parts = raw.splitn(3, '/');
    let before = parts.next().unwrap_or("").trim();
    let middle = parts.next().unwrap_or("").trim(); // inside slashes = surname
    // 'after' (third part) is ignored (suffix)

    let given = if before.is_empty() {
        None
    } else {
        Some(before.to_string())
    };
    let surname = if middle.is_empty() {
        // No slashes — try splitting last word as surname
        let words: Vec<&str> = raw.split_whitespace().collect();
        if words.len() >= 2 {
            let surname_word = words[words.len() - 1].to_string();
            let given_words = words[..words.len() - 1].join(" ");
            return (Some(given_words), Some(surname_word));
        }
        return (Some(raw.to_string()), None);
    } else {
        Some(middle.to_string())
    };

    (given, surname)
}

/// Parse GEDCOM date string to domain NormalizedDate + DateQualifier.
/// GEDCOM dates: "15 MAR 1935", "ABT 1910", "BEF 1920", "AFT 1900", "EST 1750", "CAL 1800", "1875"
fn parse_gedcom_date_to_domain(
    value: Option<&str>,
) -> (Option<NormalizedDate>, Option<DateQualifier>) {
    let Some(raw) = value else {
        return (None, None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return (None, None);
    }

    let upper = raw.to_uppercase();
    let tokens: Vec<&str> = upper.split_whitespace().collect();
    if tokens.is_empty() {
        return (None, None);
    }

    // Detect qualifier prefix
    let (qualifier, rest) = match tokens[0] {
        "ABT" | "ABOUT" | "CIRCA" | "C." => (Some(DateQualifier::About), &tokens[1..]),
        "BEF" | "BEFORE" => (Some(DateQualifier::Before), &tokens[1..]),
        "AFT" | "AFTER" => (Some(DateQualifier::After), &tokens[1..]),
        "EST" => (Some(DateQualifier::Estimated), &tokens[1..]),
        "CAL" => (Some(DateQualifier::Calculated), &tokens[1..]),
        _ => (None, &tokens[..]),
    };

    if rest.is_empty() {
        return (None, qualifier);
    }

    // Parse remaining tokens: optional DD, optional MON, YYYY
    let mut year: Option<u32> = None;
    let mut month: Option<u32> = None;
    let mut day: Option<u32> = None;

    for token in rest {
        if token.len() == 4 {
            if let Ok(y) = token.parse::<u32>() {
                if (1000..=2100).contains(&y) {
                    year = Some(y);
                    continue;
                }
            }
        }
        if let Some(m) = gedcom_month_to_num(token) {
            month = Some(m);
            continue;
        }
        if day.is_none() {
            if let Ok(d) = token.parse::<u32>() {
                if (1..=31).contains(&d) {
                    day = Some(d);
                }
            }
        }
    }

    let Some(year) = year else {
        return (None, qualifier);
    };

    let normalized = NormalizedDate {
        year: year as i32,
        month,
        day,
    };
    let qualifier = qualifier.or(Some(DateQualifier::Exact));

    (Some(normalized), qualifier)
}

const fn gedcom_month_to_num(token: &str) -> Option<u32> {
    match token.as_bytes() {
        b"JAN" => Some(1),
        b"FEB" => Some(2),
        b"MAR" => Some(3),
        b"APR" => Some(4),
        b"MAY" => Some(5),
        b"JUN" => Some(6),
        b"JUL" => Some(7),
        b"AUG" => Some(8),
        b"SEP" => Some(9),
        b"OCT" => Some(10),
        b"NOV" => Some(11),
        b"DEC" => Some(12),
        _ => None,
    }
}
