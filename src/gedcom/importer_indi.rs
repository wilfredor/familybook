use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

use crate::db;
use crate::db::{external_ids, person_facts_v2, person_names};
use crate::domain::person::{
    DateQualifier, ExternalPersonId, FactType, NormalizedDate, PersonFact, PersonName,
};
use crate::domain::text::as_http_url;
use crate::gedcom::parser::{GedcomIndividual, GedcomMedia};

// ---------------------------------------------------------------------------
// Person persistence helpers
// ---------------------------------------------------------------------------

pub(super) fn upsert_person(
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

    db::people::upsert_person_row(
        conn,
        person_id,
        cleaned_name,
        gender.as_deref(),
        lifespan.as_deref(),
        indi.birth_date.as_deref(),
        indi.birth_place.as_deref(),
        indi.death_date.as_deref(),
        indi.death_place.as_deref(),
        &raw_json,
        now,
    )?;

    // GEDCOM imports create full local people, not FamilySearch stubs.
    conn.execute(
        "
        INSERT INTO person_sync_state(person_id, last_fetched_at)
        VALUES(?1, ?2)
        ON CONFLICT(person_id) DO UPDATE SET
            last_fetched_at = excluded.last_fetched_at
        ",
        params![person_id, now],
    )
    .with_context(|| format!("upsert person_sync_state for GEDCOM {person_id}"))?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Media
// ---------------------------------------------------------------------------

pub(super) fn upsert_person_media(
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
        let file = resolve_media_file(media)?;
        let Some(file) = file else { continue };

        if !seen.insert(make_dedupe_key(&file, media)) {
            continue;
        }

        insert_media_item(
            conn,
            person_id,
            idx,
            &file,
            media,
            &mut portrait_assigned,
            now,
        )?;
    }

    Ok(())
}

fn resolve_media_file(media: &GedcomMedia) -> Result<Option<String>> {
    Ok(media
        .file
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string))
}

fn make_dedupe_key(file: &str, media: &GedcomMedia) -> String {
    format!(
        "{}|{}|{}",
        file,
        media.title.as_deref().unwrap_or_default(),
        media.media_type.as_deref().unwrap_or_default()
    )
}

fn insert_media_item(
    conn: &Connection,
    person_id: &str,
    idx: usize,
    file: &str,
    media: &GedcomMedia,
    portrait_assigned: &mut bool,
    now: &str,
) -> Result<()> {
    let kind = infer_gedcom_media_kind(file, media.format.as_deref(), media.media_type.as_deref());
    let media_role = if kind == "image" && !*portrait_assigned {
        *portrait_assigned = true;
        "portrait"
    } else {
        kind
    };
    let mime_type = infer_gedcom_mime_type(file, media.format.as_deref());
    let remote_url = as_http_url(file);
    let local_path = if remote_url.is_none() {
        Some(file.to_string())
    } else {
        None
    };
    let status = determine_media_status(remote_url.as_deref(), local_path.as_deref());
    let title = media
        .title
        .clone()
        .or_else(|| basename_from_location(file))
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

    Ok(())
}

fn determine_media_status(remote_url: Option<&str>, local_path: Option<&str>) -> &'static str {
    if remote_url.is_some() {
        "remote"
    } else if local_path.map(Path::new).is_some_and(Path::exists) {
        "linked"
    } else {
        "indexed"
    }
}

// ---------------------------------------------------------------------------
// Domain tables
// ---------------------------------------------------------------------------

pub(super) fn upsert_domain_tables_from_gedcom(
    conn: &Connection,
    person_id: &str,
    indi: &GedcomIndividual,
    fsid: Option<&str>,
) -> Result<()> {
    upsert_person_names(conn, person_id, indi)?;
    upsert_person_facts(conn, person_id, indi)?;
    upsert_external_id(conn, person_id, fsid)?;
    Ok(())
}

fn upsert_person_names(conn: &Connection, person_id: &str, indi: &GedcomIndividual) -> Result<()> {
    let (given_name, surname) = parse_gedcom_name_parts(indi.name.as_deref());
    if given_name.is_none() && surname.is_none() {
        return Ok(());
    }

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
        given_name,
        surname,
        prefix: None,
        suffix: None,
        language: None,
    };
    person_names::insert_person_name(conn, person_id, &name)
        .with_context(|| format!("insert person_name for gedcom {person_id}"))
        .map(|_| ())
}

fn upsert_person_facts(conn: &Connection, person_id: &str, indi: &GedcomIndividual) -> Result<()> {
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

    Ok(())
}

fn upsert_external_id(conn: &Connection, person_id: &str, fsid: Option<&str>) -> Result<()> {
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

// ---------------------------------------------------------------------------
// Matching helpers
// ---------------------------------------------------------------------------

pub(super) struct ExistingPerson {
    pub person_id: String,
    pub name: Option<String>,
    pub name_norm: String,
    pub father_id: Option<String>,
    pub birth_date: Option<String>,
    pub birth_year: Option<i64>,
    pub birth_place: Option<String>,
    pub birth_place_norm: String,
    pub death_date: Option<String>,
    pub death_year: Option<i64>,
    pub raw_json: String,
}

impl Clone for ExistingPerson {
    fn clone(&self) -> Self {
        Self {
            person_id: self.person_id.clone(),
            name: self.name.clone(),
            name_norm: self.name_norm.clone(),
            father_id: self.father_id.clone(),
            birth_date: self.birth_date.clone(),
            birth_year: self.birth_year,
            birth_place: self.birth_place.clone(),
            birth_place_norm: self.birth_place_norm.clone(),
            death_date: self.death_date.clone(),
            death_year: self.death_year,
            raw_json: self.raw_json.clone(),
        }
    }
}

pub(super) fn load_existing_people(conn: &Connection) -> Result<Vec<ExistingPerson>> {
    let mut father_by_person = HashMap::<String, String>::new();
    let mut rel_stmt = conn
        .prepare(
            "SELECT person_id, related_person_id FROM relationships WHERE relation_type = 'father'",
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
            "SELECT person_id, name, birth_date, birth_place, death_date, raw_json FROM persons",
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

pub(super) fn person_changed(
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

pub(super) fn find_matching_person(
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
                && existing.father_id.as_deref() == Some(father_id)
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

pub(super) fn resolve_fsid(indi: &GedcomIndividual) -> Option<String> {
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

pub(super) fn resolve_father_known_id(
    indi: &GedcomIndividual,
    family_map: &HashMap<String, crate::gedcom::parser::GedcomFamily>,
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

pub(super) fn allocate_person_id(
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

// ---------------------------------------------------------------------------
// Data transformation helpers
// ---------------------------------------------------------------------------

pub(super) fn build_person_raw_json(indi: &GedcomIndividual, fsid: Option<&str>) -> Result<String> {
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

pub(super) fn normalize_gender(value: Option<&str>) -> Option<String> {
    let first = value.and_then(|v| v.chars().next())?;
    match first {
        'M' | 'm' => Some("M".to_string()),
        'F' | 'f' => Some("F".to_string()),
        _ => Some("U".to_string()),
    }
}

pub(super) fn build_lifespan(birth_date: Option<&str>, death_date: Option<&str>) -> Option<String> {
    crate::domain::text::build_lifespan(birth_date, death_date)
}

pub(super) fn clean_gedcom_name(name: Option<&str>) -> Option<String> {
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

pub(super) fn extract_year(value: Option<&str>) -> Option<i64> {
    crate::domain::text::extract_year_opt(value).map(i64::from)
}

pub(super) fn normalize_text(value: &str) -> String {
    crate::domain::text::normalize_for_identity(value)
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

const fn year_delta(left: Option<i64>, right: Option<i64>) -> i64 {
    match (left, right) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => i64::MAX,
    }
}

// ---------------------------------------------------------------------------
// GEDCOM date parsing
// ---------------------------------------------------------------------------

fn parse_gedcom_name_parts(raw: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(raw) = raw else {
        return (None, None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return (None, None);
    }

    let mut parts = raw.splitn(3, '/');
    let before = parts.next().unwrap_or("").trim();
    let middle = parts.next().unwrap_or("").trim();

    let given = if before.is_empty() {
        None
    } else {
        Some(before.to_string())
    };
    let surname = if middle.is_empty() {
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

pub(super) fn parse_gedcom_date_to_domain(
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
