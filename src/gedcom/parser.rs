use std::collections::HashMap;

use anyhow::{Context, Result};
use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomLine {
    pub level: u8,
    pub xref: Option<String>,
    pub tag: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomIndividual {
    pub xref: String,
    pub name: Option<String>,
    pub sex: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    pub famc: Vec<String>,
    pub fams: Vec<String>,
    pub fsid: Option<String>,
    pub media: Vec<GedcomMedia>,
    pub custom_tags: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomMedia {
    pub media_key: Option<String>,
    pub file: Option<String>,
    pub format: Option<String>,
    pub title: Option<String>,
    pub media_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomFamily {
    pub xref: String,
    pub husband: Option<String>,
    pub wife: Option<String>,
    pub children: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GedcomHeader {
    /// Value of HEAD > SOUR (the exporting software identifier).
    pub source: String,
    /// Value of HEAD > SOUR > NAME (human-readable software name).
    pub source_name: Option<String>,
    /// Value of HEAD > SOUR > VERS (software version).
    pub source_version: Option<String>,
    /// Value of HEAD > CHAR (character encoding declared in the file).
    pub encoding: Option<String>,
    /// Value of HEAD > GEDC > VERS (GEDCOM standard version, e.g. "5.5.1").
    pub gedcom_version: Option<String>,
}

/// Parse only the HEAD record of a GEDCOM file.
pub fn parse_gedcom_header(bytes: &[u8]) -> Result<GedcomHeader> {
    let lines = parse_gedcom_bytes(bytes)?;
    Ok(build_header_from_lines(&lines))
}

fn build_header_from_lines(lines: &[GedcomLine]) -> GedcomHeader {
    let mut header = GedcomHeader {
        source: String::new(),
        source_name: None,
        source_version: None,
        encoding: None,
        gedcom_version: None,
    };
    let mut in_head = false;
    let mut in_sour = false;
    let mut in_gedc = false;

    for line in lines {
        if line.level == 0 {
            if line.tag == "HEAD" {
                in_head = true;
            } else {
                break; // First non-HEAD level-0 record — stop scanning
            }
            continue;
        }
        if !in_head {
            continue;
        }
        if line.level == 1 {
            in_sour = line.tag == "SOUR";
            in_gedc = line.tag == "GEDC";
            if in_sour {
                header.source = line.value.clone();
            } else if line.tag == "CHAR" {
                header.encoding = non_empty(line.value.as_str());
            }
        } else if line.level == 2 {
            if in_sour {
                if line.tag == "NAME" {
                    header.source_name = non_empty(line.value.as_str());
                } else if line.tag == "VERS" {
                    header.source_version = non_empty(line.value.as_str());
                }
            } else if in_gedc && line.tag == "VERS" {
                header.gedcom_version = non_empty(line.value.as_str());
            }
        }
    }

    header
}

pub fn parse_gedcom_bytes(bytes: &[u8]) -> Result<Vec<GedcomLine>> {
    let text = decode_gedcom_text(bytes)?;

    let mut lines = Vec::<GedcomLine>::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }

        let mut parts = line.splitn(3, ' ');
        let level_str = parts
            .next()
            .ok_or_else(|| anyhow::anyhow!("invalid GEDCOM line {}", idx + 1))?;
        let level = level_str
            .parse::<u8>()
            .with_context(|| format!("invalid GEDCOM level at line {}", idx + 1))?;

        let second = parts.next().unwrap_or_default();
        let third = parts.next().unwrap_or_default();

        let (xref, tag, value) = if second.starts_with('@') && second.ends_with('@') {
            let mut rest = third.splitn(2, ' ');
            let tag = rest.next().unwrap_or_default().trim().to_string();
            let value = rest.next().unwrap_or_default().trim().to_string();
            (Some(second.to_string()), tag, value)
        } else {
            (None, second.trim().to_string(), third.trim().to_string())
        };

        if tag.is_empty() {
            continue;
        }

        lines.push(GedcomLine {
            level,
            xref,
            tag,
            value,
        });
    }

    Ok(lines)
}

pub fn parse_gedcom_records(bytes: &[u8]) -> Result<(Vec<GedcomIndividual>, Vec<GedcomFamily>)> {
    let lines = parse_gedcom_bytes(bytes)?;
    build_records_from_lines(&lines)
}

/// Parse a GEDCOM file and return the raw lines, individuals, families, and header in one pass.
pub fn parse_gedcom_full(
    bytes: &[u8],
) -> Result<(
    Vec<GedcomLine>,
    Vec<GedcomIndividual>,
    Vec<GedcomFamily>,
    GedcomHeader,
)> {
    let lines = parse_gedcom_bytes(bytes)?;
    let header = build_header_from_lines(&lines);
    let (individuals, families) = build_records_from_lines(&lines)?;
    Ok((lines, individuals, families, header))
}

pub fn build_records_from_lines(
    lines: &[GedcomLine],
) -> Result<(Vec<GedcomIndividual>, Vec<GedcomFamily>)> {
    let mut individuals = Vec::<GedcomIndividual>::new();
    let mut families = Vec::<GedcomFamily>::new();
    let shared_media = collect_shared_media(lines);

    let mut i = 0usize;
    while i < lines.len() {
        let line = &lines[i];
        if line.level == 0 && line.tag == "INDI" {
            let xref = line
                .xref
                .clone()
                .ok_or_else(|| anyhow::anyhow!("INDI record without xref"))?;
            let record_end = find_record_end(lines, i + 1);
            let indi = parse_indi_record(lines, xref, i, record_end, &shared_media);
            individuals.push(indi);
            i = record_end;
            continue;
        }

        if line.level == 0 && line.tag == "FAM" {
            let xref = line
                .xref
                .clone()
                .ok_or_else(|| anyhow::anyhow!("FAM record without xref"))?;
            let record_end = find_record_end(lines, i + 1);
            let fam = parse_fam_record(lines, xref, i, record_end);
            families.push(fam);
            i = record_end;
            continue;
        }

        i += 1;
    }

    Ok((individuals, families))
}

fn parse_indi_record(
    lines: &[GedcomLine],
    xref: String,
    start: usize,
    record_end: usize,
    shared_media: &HashMap<String, Vec<GedcomMedia>>,
) -> GedcomIndividual {
    let mut indi = GedcomIndividual {
        xref,
        name: None,
        sex: None,
        birth_date: None,
        birth_place: None,
        death_date: None,
        death_place: None,
        famc: Vec::new(),
        fams: Vec::new(),
        fsid: None,
        media: Vec::new(),
        custom_tags: Vec::new(),
    };

    let mut j = start + 1;
    while j < record_end {
        let entry = &lines[j];
        if entry.level == 1 {
            match entry.tag.as_str() {
                "NAME" => {
                    indi.name = non_empty(entry.value.as_str());
                }
                "SEX" => {
                    indi.sex = non_empty(entry.value.as_str());
                }
                "FAMC" => {
                    if let Some(value) = non_empty(entry.value.as_str()) {
                        indi.famc.push(value);
                    }
                }
                "FAMS" => {
                    if let Some(value) = non_empty(entry.value.as_str()) {
                        indi.fams.push(value);
                    }
                }
                "BIRT" => {
                    let (date, place, consumed) = parse_event_details(lines, j + 1, record_end);
                    indi.birth_date = date;
                    indi.birth_place = place;
                    j = consumed;
                    continue;
                }
                "DEAT" => {
                    let (date, place, consumed) = parse_event_details(lines, j + 1, record_end);
                    indi.death_date = date;
                    indi.death_place = place;
                    j = consumed;
                    continue;
                }
                "_FSFTID" => {
                    indi.fsid = non_empty(entry.value.as_str());
                }
                "OBJE" => {
                    if let Some(reference) = non_empty(entry.value.as_str())
                        && reference.starts_with('@')
                        && reference.ends_with('@')
                        && let Some(items) = shared_media.get(&reference)
                    {
                        indi.media.extend(items.iter().cloned());
                    }

                    let (inline_media, consumed) =
                        parse_media_entries(lines, j + 1, record_end, entry.level);
                    if !inline_media.is_empty() {
                        for (inline_idx, mut media) in inline_media.into_iter().enumerate() {
                            if media.media_key.is_none() {
                                media.media_key =
                                    Some(format!("{}:inline:{j}:{inline_idx}", indi.xref));
                            }
                            indi.media.push(media);
                        }
                    }
                    j = consumed;
                    continue;
                }
                other if other.starts_with('_') => {
                    indi.custom_tags
                        .push((other.to_string(), entry.value.clone()));
                }
                _ => {}
            }
        }
        j += 1;
    }

    indi
}

fn parse_fam_record(
    lines: &[GedcomLine],
    xref: String,
    start: usize,
    record_end: usize,
) -> GedcomFamily {
    let mut fam = GedcomFamily {
        xref,
        husband: None,
        wife: None,
        children: Vec::new(),
    };

    for entry in lines.iter().take(record_end).skip(start + 1) {
        if entry.level != 1 {
            continue;
        }
        match entry.tag.as_str() {
            "HUSB" => {
                fam.husband = non_empty(entry.value.as_str());
            }
            "WIFE" => {
                fam.wife = non_empty(entry.value.as_str());
            }
            "CHIL" => {
                if let Some(value) = non_empty(entry.value.as_str()) {
                    fam.children.push(value);
                }
            }
            _ => {}
        }
    }

    fam
}

fn decode_gedcom_text(bytes: &[u8]) -> Result<String> {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (text, _, _) = UTF_16LE.decode(&bytes[2..]);
        return Ok(text.into_owned());
    }

    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (text, _, _) = UTF_16BE.decode(&bytes[2..]);
        return Ok(text.into_owned());
    }

    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let utf8 = std::str::from_utf8(&bytes[3..]).context("decode UTF-8 BOM GEDCOM")?;
        return Ok(utf8.to_string());
    }

    std::str::from_utf8(bytes).map_or_else(
        |_| {
            let (text, _, _) = WINDOWS_1252.decode(bytes);
            Ok(text.into_owned())
        },
        |utf8| Ok(utf8.to_string()),
    )
}

fn find_record_end(lines: &[GedcomLine], start: usize) -> usize {
    let mut idx = start;
    while idx < lines.len() {
        if lines[idx].level == 0 {
            break;
        }
        idx += 1;
    }
    idx
}

fn parse_event_details(
    lines: &[GedcomLine],
    mut idx: usize,
    record_end: usize,
) -> (Option<String>, Option<String>, usize) {
    let mut date = None::<String>;
    let mut place = None::<String>;

    while idx < record_end {
        let line = &lines[idx];
        if line.level <= 1 {
            break;
        }

        if line.level == 2 {
            match line.tag.as_str() {
                "DATE" => {
                    date = non_empty(line.value.as_str());
                }
                "PLAC" => {
                    place = non_empty(line.value.as_str());
                }
                _ => {}
            }
        }

        idx += 1;
    }

    (date, place, idx)
}

fn collect_shared_media(lines: &[GedcomLine]) -> HashMap<String, Vec<GedcomMedia>> {
    let mut out = HashMap::<String, Vec<GedcomMedia>>::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = &lines[i];
        if line.level == 0 && line.tag == "OBJE" {
            let record_end = find_record_end(lines, i + 1);
            if let Some(xref) = line.xref.clone() {
                let (media_entries, _) = parse_media_entries(lines, i + 1, record_end, 0);
                if !media_entries.is_empty() {
                    let mut entries = Vec::new();
                    for (idx, mut media) in media_entries.into_iter().enumerate() {
                        if media.media_key.is_none() {
                            media.media_key = Some(format!("{xref}:{idx}"));
                        }
                        entries.push(media);
                    }
                    out.insert(xref, entries);
                }
            }
            i = record_end;
            continue;
        }

        i += 1;
    }

    out
}

fn parse_media_entries(
    lines: &[GedcomLine],
    mut idx: usize,
    record_end: usize,
    parent_level: u8,
) -> (Vec<GedcomMedia>, usize) {
    let mut files = Vec::<GedcomMedia>::new();
    let mut current_file_index = None::<usize>;
    let mut object_title = None::<String>;
    let mut object_format = None::<String>;
    let mut object_type = None::<String>;

    while idx < record_end {
        let entry = &lines[idx];
        if entry.level <= parent_level {
            break;
        }

        match entry.tag.as_str() {
            "FILE" => {
                if let Some(file_path) = non_empty(entry.value.as_str()) {
                    files.push(GedcomMedia {
                        media_key: None,
                        file: Some(file_path),
                        format: None,
                        title: None,
                        media_type: None,
                    });
                    current_file_index = Some(files.len() - 1);
                }
            }
            "FORM" => {
                let form_value = non_empty(entry.value.as_str());
                if let Some(file_idx) = current_file_index {
                    if files[file_idx].format.is_none() {
                        files[file_idx].format.clone_from(&form_value);
                    }
                } else if object_format.is_none() {
                    object_format = form_value;
                }
            }
            "TITL" => {
                let title_value = non_empty(entry.value.as_str());
                if let Some(file_idx) = current_file_index {
                    if files[file_idx].title.is_none() {
                        files[file_idx].title.clone_from(&title_value);
                    }
                } else if object_title.is_none() {
                    object_title = title_value;
                }
            }
            "TYPE" | "_TYPE" | "MEDI" => {
                let type_value = non_empty(entry.value.as_str());
                if let Some(file_idx) = current_file_index {
                    if files[file_idx].media_type.is_none() {
                        files[file_idx].media_type.clone_from(&type_value);
                    }
                } else if object_type.is_none() {
                    object_type = type_value;
                }
            }
            _ => {}
        }

        idx += 1;
    }

    for media in &mut files {
        if media.title.is_none() {
            media.title.clone_from(&object_title);
        }
        if media.format.is_none() {
            media.format.clone_from(&object_format);
        }
        if media.media_type.is_none() {
            media.media_type.clone_from(&object_type);
        }
    }

    (files, idx)
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
