use std::collections::BTreeMap;
use std::io::Read as IoRead;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::db::dna::{
    DnaEthnicityInput, DnaMatchInput, DnaMatchSegmentInput, DnaRawSnpInput, DnaSegmentInput,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DnaFormat {
    TwentyThreeAndMe,
    AncestryDna,
    /// FamilyTreeDNA segments format (position1/position2 columns).
    Ftdna,
    /// MyHeritage raw DNA — also matches FamilyTreeDNA raw download
    /// (both use RSID,CHROMOSOME,POSITION,RESULT).
    MyHeritage,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnaSegment {
    pub rsid: String,
    pub chromosome: String,
    pub position: i64,
    pub end_position: Option<i64>,
    pub genotype: String,
}

#[derive(Debug, Clone, Default)]
pub struct DnaHaplogroupsInput {
    pub y_haplogroup: Option<String>,
    pub mt_haplogroup: Option<String>,
    pub y_timeline: Option<Value>,
    pub mt_timeline: Option<Value>,
    pub notes: Option<Value>,
}

/// Detects DNA provider format from a column header line.
#[must_use]
pub fn detect_format(header: &str) -> DnaFormat {
    let normalized = normalize_header(header);

    // MyHeritage raw (and FamilyTreeDNA raw): RSID, CHROMOSOME, POSITION, RESULT
    // Must be checked before 23andMe because both have rsid/chromosome/position.
    if normalized.contains("rsid")
        && normalized.contains("chromosome")
        && normalized.contains("position")
        && normalized.contains("result")
        && !normalized.contains("allele")
        && !normalized.contains("genotype")
    {
        return DnaFormat::MyHeritage;
    }

    // 23andMe: rsid, chromosome, position, genotype
    if normalized.contains("rsid")
        && normalized.contains("chromosome")
        && normalized.contains("position")
        && normalized.contains("genotype")
    {
        return DnaFormat::TwentyThreeAndMe;
    }

    // AncestryDNA: rsid, chromosome, position, allele1, allele2
    if normalized.contains("rsid")
        && normalized.contains("chromosome")
        && normalized.contains("position")
        && normalized.contains("allele1")
        && normalized.contains("allele2")
    {
        return DnaFormat::AncestryDna;
    }

    // FamilyTreeDNA segments: chromosome, position1, position2, genotype
    if normalized.contains("chromosome")
        && normalized.contains("position1")
        && normalized.contains("position2")
        && normalized.contains("genotype")
    {
        return DnaFormat::Ftdna;
    }

    DnaFormat::Unknown
}

/// Detects DNA provider by scanning `#` comment lines first (more reliable),
/// then falling back to column-header detection.
///
/// MyHeritage and FamilyTreeDNA share the same column schema
/// (`RSID,CHROMOSOME,POSITION,RESULT`); the provider is only distinguishable
/// from the comment header.  Both are valid and parse identically.
#[must_use]
pub fn detect_raw_format(text: &str) -> DnaFormat {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed.starts_with('#') {
            break; // reached first data / header line
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("myheritage") {
            return DnaFormat::MyHeritage;
        }
        if lower.contains("familytree") || lower.contains("family tree dna") {
            return DnaFormat::Ftdna;
        }
        if lower.contains("ancestry") {
            return DnaFormat::AncestryDna;
        }
        if lower.contains("23andme") {
            return DnaFormat::TwentyThreeAndMe;
        }
    }
    // Fall back to column-header detection.
    let header = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("");
    detect_format(header)
}

pub fn parse_dna_csv(bytes: &[u8]) -> Result<(DnaFormat, Vec<DnaSegment>)> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines();

    let mut header_line = None::<String>;
    for line in lines.by_ref() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        header_line = Some(trimmed.trim_start_matches('\u{feff}').to_string());
        break;
    }

    let header = header_line.ok_or_else(|| anyhow!("DNA CSV without header"))?;
    let format = detect_format(&header);
    if format == DnaFormat::Unknown {
        return Ok((DnaFormat::Unknown, Vec::new()));
    }

    let delimiter = if header.contains('\t') { '\t' } else { ',' };
    let columns = split_fields(&header, delimiter);

    let mut segments = Vec::<DnaSegment>::new();
    for raw in lines {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let values = split_fields(line, delimiter);
        if values.is_empty() {
            continue;
        }

        match format {
            DnaFormat::MyHeritage => {
                // MyHeritage raw and FamilyTreeDNA raw: RSID,CHROMOSOME,POSITION,RESULT
                let rsid = value_for(&columns, &values, "rsid").unwrap_or_default();
                let chromosome = value_for(&columns, &values, "chromosome").unwrap_or_default();
                let position = value_for(&columns, &values, "position").unwrap_or_default();
                let genotype = value_for(&columns, &values, "result").unwrap_or_default();

                let Some(position_num) = parse_i64(&position) else {
                    continue;
                };
                if rsid.is_empty() || chromosome.is_empty() {
                    continue;
                }

                segments.push(DnaSegment {
                    rsid,
                    chromosome,
                    position: position_num,
                    end_position: None,
                    genotype: genotype.to_ascii_uppercase(),
                });
            }
            DnaFormat::TwentyThreeAndMe => {
                let rsid = value_for(&columns, &values, "rsid").unwrap_or_default();
                let chromosome = value_for(&columns, &values, "chromosome").unwrap_or_default();
                let position = value_for(&columns, &values, "position").unwrap_or_default();
                let genotype = value_for(&columns, &values, "genotype").unwrap_or_default();

                let Some(position_num) = parse_i64(&position) else {
                    continue;
                };

                if rsid.is_empty() || chromosome.is_empty() {
                    continue;
                }

                segments.push(DnaSegment {
                    rsid,
                    chromosome,
                    position: position_num,
                    end_position: None,
                    genotype,
                });
            }
            DnaFormat::AncestryDna => {
                let rsid = value_for(&columns, &values, "rsid").unwrap_or_default();
                let chromosome = value_for(&columns, &values, "chromosome").unwrap_or_default();
                let position = value_for(&columns, &values, "position").unwrap_or_default();
                let allele1 = value_for(&columns, &values, "allele1").unwrap_or_default();
                let allele2 = value_for(&columns, &values, "allele2").unwrap_or_default();

                let Some(position_num) = parse_i64(&position) else {
                    continue;
                };

                if rsid.is_empty() || chromosome.is_empty() {
                    continue;
                }

                segments.push(DnaSegment {
                    rsid,
                    chromosome,
                    position: position_num,
                    end_position: None,
                    genotype: format!("{}{}", allele1.trim(), allele2.trim()),
                });
            }
            DnaFormat::Ftdna => {
                let chromosome = value_for(&columns, &values, "chromosome").unwrap_or_default();
                let position1 = value_for(&columns, &values, "position1").unwrap_or_default();
                let position2 = value_for(&columns, &values, "position2").unwrap_or_default();
                let genotype = value_for(&columns, &values, "genotype").unwrap_or_default();

                let Some(start_pos) = parse_i64(&position1) else {
                    continue;
                };
                let end_pos = parse_i64(&position2);

                if chromosome.is_empty() {
                    continue;
                }

                segments.push(DnaSegment {
                    rsid: format!("FTDNA:{chromosome}:{start_pos}"),
                    chromosome,
                    position: start_pos,
                    end_position: end_pos,
                    genotype,
                });
            }
            DnaFormat::Unknown => {}
        }
    }

    Ok((format, segments))
}

// ── File loader (handles plain text + ZIP) ───────────────────────────────────

/// Load raw DNA bytes from `path`, transparently decompressing ZIP archives.
///
/// For ZIP files the function scans entries and returns the content of the
/// first entry whose name ends in `.txt` or `.csv` and whose content looks
/// like a DNA file (has a header with "rsid" or "chromosome").  If no
/// suitable entry is found, the first non-empty entry is used.
///
/// Returns `(display_name, text)` where `display_name` is the original file
/// name (or the inner entry name for ZIPs).
pub fn load_dna_bytes(path: &Path) -> Result<(String, Vec<u8>)> {
    let display = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();

    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;

    // Detect ZIP by magic bytes: PK\x03\x04
    if raw.starts_with(b"PK\x03\x04") {
        let cursor = std::io::Cursor::new(&raw);
        let mut archive = zip::ZipArchive::new(cursor).context("abrir archivo ZIP")?;

        // Score each entry: prefer entries named *.txt or *.csv whose
        // first non-comment line contains "rsid" or "chromosome".
        let mut best: Option<(usize, String, Vec<u8>)> = None; // (score, name, bytes)

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .with_context(|| format!("leer entrada ZIP #{i}"))?;

            if entry.is_dir() {
                continue;
            }

            let name = entry.name().to_string();
            let name_lower = name.to_ascii_lowercase();

            // Skip known non-data files
            if name_lower.contains("macos")
                || name_lower.starts_with('.')
                || name_lower.ends_with(".json")
                || name_lower.ends_with(".xml")
                || name_lower.ends_with(".pdf")
                || name_lower.ends_with(".png")
            {
                continue;
            }

            let is_text_ext = name_lower.ends_with(".txt") || name_lower.ends_with(".csv");

            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).ok();
            if buf.is_empty() {
                continue;
            }

            // Quick heuristic: does the content look like a DNA file?
            let preview = String::from_utf8_lossy(&buf[..buf.len().min(2048)]);
            let has_rsid = preview.to_ascii_lowercase().contains("rsid")
                || preview.to_ascii_lowercase().contains("chromosome");

            let score = match (is_text_ext, has_rsid) {
                (true, true) => 3,
                (false, true) => 2,
                (true, false) => 1,
                (false, false) => 0,
            };

            if best.as_ref().map_or(true, |(s, _, _)| score > *s) {
                best = Some((score, name, buf));
            }
        }

        if let Some((_, inner_name, bytes)) = best {
            return Ok((inner_name, bytes));
        }

        anyhow::bail!("No se encontró archivo de ADN reconocible dentro del ZIP");
    }

    Ok((display, raw))
}

pub fn parse_dna_segments_payload(bytes: &[u8]) -> Result<(String, Vec<DnaSegmentInput>)> {
    let text = String::from_utf8_lossy(bytes);
    let Some((columns, rows)) = parse_table(&text) else {
        return Ok(("generic".to_string(), Vec::new()));
    };

    let (source, chr_col, start_col, end_col, cm_col, ancestry_col) =
        if column_has(&columns, "start_point") && column_has(&columns, "end_point") {
            (
                "23andme",
                find_col(&columns, &["chromosome", "chromosomeid"]),
                find_col(&columns, &["start_point"]),
                find_col(&columns, &["end_point"]),
                None,
                find_col(&columns, &["ancestry"]),
            )
        } else if column_has(&columns, "start pos") || column_has(&columns, "start_pos") {
            (
                "ancestrydna",
                find_col(&columns, &["chromosome"]),
                find_col(&columns, &["start pos", "start_pos"]),
                find_col(&columns, &["end pos", "end_pos"]),
                None,
                find_col_contains(&columns, "ethnicity"),
            )
        } else if column_has(&columns, "start location") || column_has(&columns, "centimorgans") {
            (
                "ftdna",
                find_col(&columns, &["chromosome"]),
                find_col(&columns, &["start location", "start_location"]),
                find_col(&columns, &["end location", "end_location"]),
                find_col_contains(&columns, "centimorgan"),
                None,
            )
        } else {
            (
                "generic",
                find_col(&columns, &["chr", "chromosome", "chrom"]),
                find_col(&columns, &["start", "start_pos", "startpos"]),
                find_col(&columns, &["end", "end_pos", "endpos"]),
                find_col(&columns, &["cm"]).or_else(|| find_col_contains(&columns, "centimorgan")),
                find_col(&columns, &["ancestry", "category", "label"]),
            )
        };

    let match_col = find_col(&columns, &["match_name", "match", "relative"]);
    let branch_side_col = find_col(&columns, &["branch_side", "side", "parent_side"]);
    let branch_label_col = find_col(&columns, &["branch_label", "branch", "ancestor"]);
    let ancestor_person_col = find_col(&columns, &["ancestor_person_id"]);
    let kind_col = find_col(&columns, &["segment_kind", "kind"]);

    let mut segments = Vec::<DnaSegmentInput>::new();
    for values in rows {
        let chromosome = value_at(&values, chr_col).unwrap_or_default();
        if chromosome.is_empty() {
            continue;
        }

        let start_pos = value_at(&values, start_col)
            .and_then(|value| parse_i64(&value))
            .unwrap_or(0);
        let end_pos = value_at(&values, end_col)
            .and_then(|value| parse_i64(&value))
            .unwrap_or(0);

        segments.push(DnaSegmentInput {
            chromosome,
            start_pos,
            end_pos,
            centimorgans: value_at(&values, cm_col).and_then(|value| parse_f64(&value)),
            ancestry: value_at(&values, ancestry_col),
            match_name: value_at(&values, match_col),
            branch_side: value_at(&values, branch_side_col),
            branch_label: value_at(&values, branch_label_col),
            ancestor_person_id: value_at(&values, ancestor_person_col),
            segment_kind: value_at(&values, kind_col),
        });
    }

    Ok((source.to_string(), segments))
}

/// Parses a raw SNP file from one of the four supported providers:
/// **MyHeritage**, **AncestryDNA**, **23andMe**, **FamilyTreeDNA**.
///
/// The format is detected automatically (comment headers + column headers).
/// An unsupported file returns an error — the caller should surface this to the
/// user without exposing internal details.
pub fn parse_dna_raw_snps_payload(text: &str) -> Result<Vec<DnaRawSnpInput>> {
    // JSON export (format-agnostic, already in our internal schema)
    if let Some(payload) = parse_json_payload(text) {
        let rows = json_rows(&payload);
        if !rows.is_empty() {
            return Ok(parse_raw_snps_json_rows(rows));
        }
    }

    // Empty or comment-only files → nothing to import, not an error
    let has_data = text.lines().any(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('#')
    });
    if !has_data {
        return Ok(Vec::new());
    }

    // Detect provider from comment headers + column header
    let format = detect_raw_format(text);
    if format == DnaFormat::Unknown {
        return Err(anyhow!(
            "Formato de ADN no reconocido. \
             Formatos válidos: MyHeritage, AncestryDNA, 23andMe, FamilyTreeDNA."
        ));
    }

    let Some((columns, rows)) = parse_table(text) else {
        return Ok(Vec::new());
    };

    let rsid_col = find_col(&columns, &["rsid"]);
    let chr_col = find_col(&columns, &["chromosome", "chrom"]);
    let pos_col = find_col(&columns, &["position", "pos"]);
    // 23andMe uses "genotype"; MyHeritage/FTDNA raw use "result"; Ancestry uses "allele1"+"allele2"
    let genotype_col = find_col(&columns, &["genotype", "result"]);
    let allele1_col = find_col(&columns, &["allele1"]);
    let allele2_col = find_col(&columns, &["allele2"]);

    let mut snps = Vec::<DnaRawSnpInput>::new();

    for row in rows {
        let rsid = value_at(&row, rsid_col).unwrap_or_default();
        let chromosome = value_at(&row, chr_col).unwrap_or_default();
        let position = value_at(&row, pos_col).and_then(|v| parse_i64(&v));

        if rsid.is_empty() || chromosome.is_empty() {
            continue;
        }
        let Some(position) = position else { continue };

        // Normalize genotype: prefer combined column, then allele1+allele2 (AncestryDNA)
        let genotype = if let Some(gt) = value_at(&row, genotype_col) {
            gt.to_ascii_uppercase()
        } else {
            let a1 = value_at(&row, allele1_col).unwrap_or_default();
            let a2 = value_at(&row, allele2_col).unwrap_or_default();
            format!("{}{}", a1.trim(), a2.trim()).to_ascii_uppercase()
        };

        if genotype.is_empty() {
            continue;
        }

        snps.push(DnaRawSnpInput {
            rsid,
            chromosome,
            position,
            genotype,
        });
    }

    Ok(snps)
}

pub fn parse_dna_ethnicity_payload(text: &str) -> Result<Vec<DnaEthnicityInput>> {
    if let Some(payload) = parse_json_payload(text) {
        let rows = json_rows(&payload);
        if !rows.is_empty() {
            return Ok(rows
                .into_iter()
                .filter_map(|item| {
                    let region = json_get_string_any(item, &["region"])?;
                    let percentage = json_get_f64_any(item, &["percentage"])?;
                    Some(DnaEthnicityInput {
                        region,
                        percentage,
                        reference_panel: json_get_string_any(item, &["reference_panel"]),
                        generation_estimate: json_get_string_any(
                            item,
                            &["generation_estimate", "generation"],
                        ),
                        side: json_get_string_any(item, &["side"]),
                        color_hint: json_get_string_any(item, &["color_hint", "color"]),
                    })
                })
                .collect());
        }
    }

    let Some((columns, rows)) = parse_table(text) else {
        return Ok(Vec::new());
    };

    let region_col = find_col(&columns, &["region", "population"]);
    let pct_col = find_col(&columns, &["percentage", "percent"]);
    let ref_col = find_col(&columns, &["reference_panel", "panel"]);
    let gen_col = find_col(&columns, &["generation_estimate", "generation"]);
    let side_col = find_col(&columns, &["side"]);
    let color_col = find_col(&columns, &["color_hint", "color"]);

    let mut items = Vec::<DnaEthnicityInput>::new();
    for row in rows {
        let region = value_at(&row, region_col).unwrap_or_default();
        let percentage = value_at(&row, pct_col).and_then(|value| parse_f64(&value));
        if let Some(percentage) = percentage
            && !region.is_empty()
        {
            items.push(DnaEthnicityInput {
                region,
                percentage,
                reference_panel: value_at(&row, ref_col),
                generation_estimate: value_at(&row, gen_col),
                side: value_at(&row, side_col),
                color_hint: value_at(&row, color_col),
            });
        }
    }

    Ok(items)
}

pub fn parse_dna_haplogroups_payload(text: &str) -> Result<DnaHaplogroupsInput> {
    if let Some(Value::Object(map)) = parse_json_payload(text) {
        let y_timeline = map
            .get("y_timeline")
            .cloned()
            .filter(|value| value.is_array());
        let mt_timeline = map
            .get("mt_timeline")
            .cloned()
            .filter(|value| value.is_array());
        let notes = map.get("notes").cloned().filter(|value| value.is_object());

        return Ok(DnaHaplogroupsInput {
            y_haplogroup: json_get_string_any(&map, &["y_haplogroup", "y"]),
            mt_haplogroup: json_get_string_any(&map, &["mt_haplogroup", "mt", "mtdna"]),
            y_timeline,
            mt_timeline,
            notes,
        });
    }

    if let Some((columns, rows)) = parse_table(text)
        && let Some(first) = rows.first()
    {
        let y_haplogroup = value_at(first, find_col(&columns, &["y_haplogroup", "y"]));
        let mt_haplogroup = value_at(first, find_col(&columns, &["mt_haplogroup", "mt", "mtdna"]));

        if y_haplogroup.is_some() || mt_haplogroup.is_some() {
            return Ok(DnaHaplogroupsInput {
                y_haplogroup,
                mt_haplogroup,
                y_timeline: None,
                mt_timeline: None,
                notes: None,
            });
        }
    }

    let mut parsed = DnaHaplogroupsInput::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };

        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if value.is_empty() {
            continue;
        }

        if matches!(key.as_str(), "y_haplogroup" | "y") {
            parsed.y_haplogroup = Some(value.to_string());
        } else if matches!(key.as_str(), "mt_haplogroup" | "mt" | "mtdna") {
            parsed.mt_haplogroup = Some(value.to_string());
        }
    }

    Ok(parsed)
}

pub fn parse_dna_matches_payload(text: &str) -> Result<Vec<DnaMatchInput>> {
    if let Some(payload) = parse_json_payload(text) {
        let rows = json_rows(&payload);
        if !rows.is_empty() {
            return Ok(parse_matches_json_rows(rows));
        }
    }

    let Some((columns, rows)) = parse_table(text) else {
        return Ok(Vec::new());
    };

    let Some(match_col) = find_col(&columns, &["match_name", "match", "relative"]) else {
        return Ok(Vec::new());
    };

    let total_col = find_col(&columns, &["total_cm", "shared_cm"]);
    let count_col = find_col(&columns, &["segments_count"]);
    let rel_col = find_col(&columns, &["predicted_relationship", "relationship"]);
    let side_col = find_col(&columns, &["side"]);
    let chr_col = find_col(&columns, &["chromosome", "chr"]);
    let start_col = find_col(&columns, &["start", "start_pos"]);
    let end_col = find_col(&columns, &["end", "end_pos"]);
    let cm_col = find_col(&columns, &["centimorgans", "cm"]);
    let ancestry_col = find_col(&columns, &["ancestry"]);

    let mut grouped: BTreeMap<String, DnaMatchInput> = BTreeMap::new();

    for row in rows {
        let match_name = value_at(&row, Some(match_col)).unwrap_or_default();
        if match_name.is_empty() {
            continue;
        }

        let entry = grouped
            .entry(match_name.clone())
            .or_insert_with(|| DnaMatchInput {
                match_name: match_name.clone(),
                total_cm: value_at(&row, total_col).and_then(|value| parse_f64(&value)),
                segments_count: value_at(&row, count_col).and_then(|value| parse_i64(&value)),
                predicted_relationship: value_at(&row, rel_col),
                side: value_at(&row, side_col),
                notes: Value::Object(Map::new()),
                segments: Vec::new(),
            });

        if entry.total_cm.is_none() {
            entry.total_cm = value_at(&row, total_col).and_then(|value| parse_f64(&value));
        }
        if entry.segments_count.is_none() {
            entry.segments_count = value_at(&row, count_col).and_then(|value| parse_i64(&value));
        }
        if entry.predicted_relationship.is_none() {
            entry.predicted_relationship = value_at(&row, rel_col);
        }
        if entry.side.is_none() {
            entry.side = value_at(&row, side_col);
        }

        if let (Some(chr_col), Some(start_col), Some(end_col)) = (chr_col, start_col, end_col) {
            let chromosome = value_at(&row, Some(chr_col)).unwrap_or_default();
            let start_pos = value_at(&row, Some(start_col)).and_then(|value| parse_i64(&value));
            let end_pos = value_at(&row, Some(end_col)).and_then(|value| parse_i64(&value));
            if let (Some(start_pos), Some(end_pos)) = (start_pos, end_pos)
                && !chromosome.is_empty()
            {
                entry.segments.push(DnaMatchSegmentInput {
                    source: None,
                    chromosome,
                    start_pos,
                    end_pos,
                    centimorgans: value_at(&row, cm_col).and_then(|value| parse_f64(&value)),
                    ancestry: value_at(&row, ancestry_col),
                    branch_side: None,
                    branch_label: None,
                    ancestor_person_id: None,
                });
            }
        }
    }

    Ok(grouped.into_values().collect())
}

fn parse_matches_json_rows(rows: Vec<&Map<String, Value>>) -> Vec<DnaMatchInput> {
    rows.into_iter()
        .filter_map(|item| {
            let match_name = json_get_string_any(item, &["match_name"])?;
            let notes = item
                .get("notes")
                .cloned()
                .filter(|value| value.is_object())
                .unwrap_or_else(|| Value::Object(Map::new()));
            let segments = item
                .get("segments")
                .and_then(Value::as_array)
                .map(|segments| {
                    segments
                        .iter()
                        .filter_map(Value::as_object)
                        .filter_map(|segment| {
                            let chromosome = json_get_string_any(segment, &["chromosome", "chr"])?;
                            let start_pos = json_get_i64_any(segment, &["start_pos", "start"])?;
                            let end_pos = json_get_i64_any(segment, &["end_pos", "end"])?;
                            Some(DnaMatchSegmentInput {
                                source: json_get_string_any(segment, &["source"]),
                                chromosome,
                                start_pos,
                                end_pos,
                                centimorgans: json_get_f64_any(segment, &["centimorgans", "cm"]),
                                ancestry: json_get_string_any(segment, &["ancestry"]),
                                branch_side: json_get_string_any(segment, &["branch_side", "side"]),
                                branch_label: json_get_string_any(
                                    segment,
                                    &["branch_label", "branch"],
                                ),
                                ancestor_person_id: json_get_string_any(
                                    segment,
                                    &["ancestor_person_id"],
                                ),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            Some(DnaMatchInput {
                match_name,
                total_cm: json_get_f64_any(item, &["total_cm", "shared_cm"]),
                segments_count: json_get_i64_any(item, &["segments_count"]),
                predicted_relationship: json_get_string_any(
                    item,
                    &["predicted_relationship", "relationship"],
                ),
                side: json_get_string_any(item, &["side"]),
                notes,
                segments,
            })
        })
        .collect()
}

fn parse_raw_snps_json_rows(rows: Vec<&Map<String, Value>>) -> Vec<DnaRawSnpInput> {
    rows.into_iter()
        .filter_map(|item| {
            let rsid = json_get_string_any(item, &["rsid"])?;
            let chromosome = json_get_string_any(item, &["chromosome", "chrom"])?;
            let position = json_get_i64_any(item, &["position", "pos"])?;
            let genotype = json_get_string_any(item, &["genotype"])
                .map(|value| value.to_ascii_uppercase())
                .unwrap_or_default();

            if genotype.is_empty() {
                return None;
            }

            Some(DnaRawSnpInput {
                rsid,
                chromosome,
                position,
                genotype,
            })
        })
        .collect()
}

fn parse_json_payload(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(text).ok()
}

fn json_rows(payload: &Value) -> Vec<&Map<String, Value>> {
    match payload {
        Value::Array(items) => items.iter().filter_map(Value::as_object).collect(),
        Value::Object(map) => map
            .get("items")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_object).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn json_get_string_any(map: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        map.get(*key).and_then(|value| match value {
            Value::String(content) => clean_optional(content),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(flag) => Some(flag.to_string()),
            _ => None,
        })
    })
}

fn json_get_i64_any(map: &Map<String, Value>, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|key| {
        map.get(*key).and_then(|value| match value {
            Value::Number(number) => number.as_i64().or_else(|| {
                number
                    .as_f64()
                    .and_then(|numeric| i64::try_from(numeric.round() as i128).ok())
            }),
            Value::String(content) => parse_i64(content),
            _ => None,
        })
    })
}

fn json_get_f64_any(map: &Map<String, Value>, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| {
        map.get(*key).and_then(|value| match value {
            Value::Number(number) => number.as_f64(),
            Value::String(content) => parse_f64(content),
            _ => None,
        })
    })
}

fn parse_table(text: &str) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    let lines = collect_data_lines(text);
    if lines.is_empty() {
        return None;
    }

    let header = lines.first()?.clone();
    let delimiter = if header.contains('\t') { '\t' } else { ',' };
    let columns = split_fields(&header, delimiter)
        .into_iter()
        .map(|value| value.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let rows = lines
        .into_iter()
        .skip(1)
        .map(|line| split_fields(&line, delimiter))
        .collect::<Vec<_>>();

    Some((columns, rows))
}

fn collect_data_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                None
            } else {
                Some(trimmed.trim_start_matches('\u{feff}').to_string())
            }
        })
        .collect()
}

fn column_has(columns: &[String], key: &str) -> bool {
    let needle = key.to_ascii_lowercase();
    columns.iter().any(|column| column == &needle)
}

fn find_col(columns: &[String], keys: &[&str]) -> Option<usize> {
    keys.iter().find_map(|key| {
        let needle = key.to_ascii_lowercase();
        columns.iter().position(|column| column == &needle)
    })
}

fn find_col_contains(columns: &[String], needle: &str) -> Option<usize> {
    let needle = needle.to_ascii_lowercase();
    columns.iter().position(|column| column.contains(&needle))
}

fn value_at(values: &[String], idx: Option<usize>) -> Option<String> {
    idx.and_then(|position| values.get(position))
        .map(|value| value.trim().trim_matches('"').to_string())
        .and_then(clean_optional)
}

fn normalize_header(header: &str) -> String {
    header
        .trim_start_matches('\u{feff}')
        .to_ascii_lowercase()
        .replace('\t', ",")
}

fn split_fields(line: &str, delimiter: char) -> Vec<String> {
    line.split(delimiter)
        .map(|part| part.trim().trim_matches('"').to_string())
        .collect()
}

fn value_for(columns: &[String], values: &[String], key: &str) -> Option<String> {
    let idx = columns
        .iter()
        .position(|column| column.eq_ignore_ascii_case(key))?;
    values.get(idx).cloned()
}

fn clean_optional(value: impl AsRef<str>) -> Option<String> {
    let trimmed = value.as_ref().trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_i64(value: &str) -> Option<i64> {
    let trimmed = value.trim().replace(',', "");
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(parsed) = trimmed.parse::<i64>() {
        return Some(parsed);
    }

    trimmed
        .parse::<f64>()
        .with_context(|| format!("parse integer from {trimmed}"))
        .ok()
        .and_then(|numeric| {
            if !numeric.is_finite() {
                return None;
            }
            #[allow(clippy::cast_possible_truncation)]
            let rounded = numeric.round() as i64;
            Some(rounded)
        })
}

fn parse_f64(value: &str) -> Option<f64> {
    let trimmed = value.trim().replace(',', "");
    if trimmed.is_empty() {
        return None;
    }
    trimmed
        .parse::<f64>()
        .with_context(|| format!("parse float from {trimmed}"))
        .ok()
}
