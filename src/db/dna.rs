use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Serialize)]
pub struct DnaSummary {
    pub has_segments: bool,
    pub has_raw_snps: bool,
    pub has_ethnicity: bool,
    pub has_haplogroups: bool,
    pub has_matches: bool,
    pub source: Option<String>,
}

pub fn get_dna_summary(conn: &Connection, person_id: &str) -> Result<DnaSummary> {
    let segments: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_segments WHERE person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .context("query dna_segments count")?;

    let raw_snps: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_raw_snps WHERE person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .context("query dna_raw_snps count")?;

    let ethnicity: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_ethnicity WHERE person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .context("query dna_ethnicity count")?;

    let haplogroups: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_haplogroups WHERE person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .context("query dna_haplogroups count")?;

    let matches: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_matches WHERE person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .context("query dna_matches count")?;

    let source: Option<String> = conn
        .query_row(
            "SELECT source FROM dna_segments WHERE person_id = ?1 LIMIT 1",
            params![person_id],
            |r| r.get(0),
        )
        .optional()
        .context("query dna_segments source")?
        .flatten();

    Ok(DnaSummary {
        has_segments: segments > 0,
        has_raw_snps: raw_snps > 0,
        has_ethnicity: ethnicity > 0,
        has_haplogroups: haplogroups > 0,
        has_matches: matches > 0,
        source,
    })
}

// ---------------------------------------------------------------------------
// DNA Traits
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct DnaTraitItem {
    pub rsid: String,
    pub chromosome: String,
    pub position: i64,
    pub genotype: String,
    pub trait_name: String,
    pub allele: String,
    pub effect: String,
    pub confidence: Option<String>,
    pub source_url: Option<String>,
    pub copies: i64,
}

#[derive(Debug, Serialize)]
pub struct DnaTraitCategories {
    pub health: Vec<DnaTraitItem>,
    pub physical: Vec<DnaTraitItem>,
    pub behavior: Vec<DnaTraitItem>,
}

#[derive(Debug, Serialize)]
pub struct DnaTraitSummary {
    pub health: usize,
    pub physical: usize,
    pub behavior: usize,
}

#[derive(Debug, Serialize)]
pub struct DnaTraitDisclaimers {
    pub health: String,
    pub behavior: String,
}

#[derive(Debug, Serialize)]
pub struct DnaTraitsResponse {
    pub categories: DnaTraitCategories,
    pub summary: DnaTraitSummary,
    pub disclaimers: DnaTraitDisclaimers,
}

fn compute_copies(genotype: &str, allele: &str) -> i64 {
    if genotype.is_empty() || allele.is_empty() || genotype.contains('-') {
        return 0;
    }
    if allele.chars().count() == 1 {
        let Some(ch) = allele.chars().next() else {
            return 0;
        };
        #[allow(clippy::cast_possible_wrap)]
        return genotype.chars().filter(|&c| c == ch).count() as i64;
    }
    // Multi-char allele: sort both and compare
    let mut gt_sorted: Vec<char> = genotype.chars().collect();
    gt_sorted.sort_unstable();
    let mut al_sorted: Vec<char> = allele.chars().collect();
    al_sorted.sort_unstable();
    if gt_sorted == al_sorted { 2 } else { 0 }
}

pub fn get_dna_traits(conn: &Connection, person_id: &str) -> Result<DnaTraitsResponse> {
    let mut stmt = conn
        .prepare(
            "SELECT s.rsid, s.chromosome, s.position, s.genotype,
                    t.category, t.trait_name, t.allele, t.effect, t.confidence, t.source_url
             FROM dna_raw_snps s
             JOIN dna_traits t ON t.rsid = s.rsid
             WHERE s.person_id = ?1
             ORDER BY t.category, t.trait_name, s.position",
        )
        .context("prepare get_dna_traits")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
            ))
        })
        .context("query get_dna_traits")?;

    let mut health: Vec<DnaTraitItem> = Vec::new();
    let mut physical: Vec<DnaTraitItem> = Vec::new();
    let mut behavior: Vec<DnaTraitItem> = Vec::new();

    for row in rows {
        let (
            rsid,
            chromosome,
            position,
            genotype,
            category,
            trait_name,
            allele,
            effect,
            confidence,
            source_url,
        ) = row.context("decode dna_traits row")?;

        let copies = compute_copies(&genotype, &allele);
        let item = DnaTraitItem {
            rsid,
            chromosome,
            position,
            genotype,
            trait_name,
            allele,
            effect,
            confidence,
            source_url,
            copies,
        };

        match category.as_str() {
            "health" => health.push(item),
            "physical" => physical.push(item),
            "behavior" => behavior.push(item),
            _ => {} // ignore unknown categories
        }
    }

    let summary = DnaTraitSummary {
        health: health.len(),
        physical: physical.len(),
        behavior: behavior.len(),
    };

    Ok(DnaTraitsResponse {
        categories: DnaTraitCategories { health, physical, behavior },
        summary,
        disclaimers: DnaTraitDisclaimers {
            health: "Genetic trait information is for educational purposes only and does not constitute medical advice.".to_string(),
            behavior: "Behavioral trait associations are based on population studies and may not apply to individuals.".to_string(),
        },
    })
}

// ---------------------------------------------------------------------------
// DNA Ethnicity
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct DnaEthnicityItem {
    pub region: String,
    pub percentage: f64,
    pub reference_panel: Option<String>,
    pub generation_estimate: Option<String>,
    pub side: Option<String>,
    pub color_hint: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct GenerationBreakdown {
    pub generation: String,
    pub percentage: f64,
}

#[derive(Debug, Serialize)]
pub struct DnaEthnicityResponse {
    pub items: Vec<DnaEthnicityItem>,
    pub total_percentage: f64,
    pub generation_breakdown: Vec<GenerationBreakdown>,
}

pub fn get_dna_ethnicity(conn: &Connection, person_id: &str) -> Result<DnaEthnicityResponse> {
    let mut stmt = conn
        .prepare(
            "SELECT region, percentage, reference_panel, generation_estimate, side, color_hint, updated_at
             FROM dna_ethnicity
             WHERE person_id = ?1
             ORDER BY percentage DESC, region",
        )
        .context("prepare get_dna_ethnicity")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(DnaEthnicityItem {
                region: row.get(0)?,
                percentage: row.get(1)?,
                reference_panel: row.get(2)?,
                generation_estimate: row.get(3)?,
                side: row.get(4)?,
                color_hint: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })
        .context("query get_dna_ethnicity")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_dna_ethnicity")?;

    let total_percentage = {
        let sum: f64 = rows.iter().map(|r| r.percentage).sum();
        (sum * 100.0).round() / 100.0
    };

    // Group by generation_estimate
    let mut gen_map: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for item in &rows {
        let gen_key = item
            .generation_estimate
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        *gen_map.entry(gen_key).or_insert(0.0) += item.percentage;
    }
    let mut generation_breakdown: Vec<GenerationBreakdown> = gen_map
        .into_iter()
        .map(|(generation, pct)| GenerationBreakdown {
            generation,
            percentage: (pct * 100.0).round() / 100.0,
        })
        .collect();
    generation_breakdown.sort_by(|a, b| {
        b.percentage
            .partial_cmp(&a.percentage)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(DnaEthnicityResponse {
        items: rows,
        total_percentage,
        generation_breakdown,
    })
}

// ---------------------------------------------------------------------------
// DNA Haplogroups
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct DnaHaplogroupsResponse {
    pub person_id: String,
    pub y_haplogroup: Option<String>,
    pub mt_haplogroup: Option<String>,
    pub y_timeline: Value,
    pub mt_timeline: Value,
    pub notes: Value,
    pub updated_at: Option<String>,
}

pub fn get_dna_haplogroups(conn: &Connection, person_id: &str) -> Result<DnaHaplogroupsResponse> {
    let row = conn
        .query_row(
            "SELECT person_id, y_haplogroup, mt_haplogroup, y_timeline_json, mt_timeline_json, notes_json, updated_at
             FROM dna_haplogroups WHERE person_id = ?1",
            params![person_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()
        .context("query get_dna_haplogroups")?;

    match row {
        None => Ok(DnaHaplogroupsResponse {
            person_id: person_id.to_string(),
            y_haplogroup: None,
            mt_haplogroup: None,
            y_timeline: Value::Array(vec![]),
            mt_timeline: Value::Array(vec![]),
            notes: Value::Object(serde_json::Map::new()),
            updated_at: None,
        }),
        Some((pid, y_hap, mt_hap, y_tl_json, mt_tl_json, notes_json, updated_at)) => {
            let y_timeline = serde_json::from_str::<Value>(&y_tl_json).unwrap_or_else(|e| {
                eprintln!("warn: malformed y_timeline JSON for person {pid}: {e}");
                Value::Array(vec![])
            });
            let mt_timeline = serde_json::from_str::<Value>(&mt_tl_json).unwrap_or_else(|e| {
                eprintln!("warn: malformed mt_timeline JSON for person {pid}: {e}");
                Value::Array(vec![])
            });
            let notes = serde_json::from_str::<Value>(&notes_json).unwrap_or_else(|e| {
                eprintln!("warn: malformed notes JSON for person {pid}: {e}");
                Value::Object(serde_json::Map::new())
            });
            Ok(DnaHaplogroupsResponse {
                person_id: pid,
                y_haplogroup: y_hap,
                mt_haplogroup: mt_hap,
                y_timeline,
                mt_timeline,
                notes,
                updated_at: Some(updated_at),
            })
        }
    }
}

// ---------------------------------------------------------------------------
// DNA Matches
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct DnaMatchSegment {
    pub match_name: String,
    pub chromosome: String,
    pub start_pos: i64,
    pub end_pos: i64,
    pub centimorgans: Option<f64>,
    pub ancestry: Option<String>,
    pub branch_side: Option<String>,
    pub branch_label: Option<String>,
    pub uploaded_at: String,
}

#[derive(Debug, Serialize)]
pub struct DnaMatchItem {
    pub match_name: String,
    pub total_cm: Option<f64>,
    pub segments_count: Option<i64>,
    pub predicted_relationship: Option<String>,
    pub side: Option<String>,
    pub notes: Value,
    pub updated_at: String,
    pub segments: Vec<DnaMatchSegment>,
}

#[derive(Debug, Serialize)]
pub struct DnaMatchesResponse {
    pub items: Vec<DnaMatchItem>,
}

pub fn get_dna_matches(conn: &Connection, person_id: &str) -> Result<DnaMatchesResponse> {
    // Load matches
    let mut match_stmt = conn
        .prepare(
            "SELECT match_name, total_cm, segments_count, predicted_relationship, side, notes_json, updated_at
             FROM dna_matches
             WHERE person_id = ?1
             ORDER BY COALESCE(total_cm, 0) DESC, match_name",
        )
        .context("prepare get_dna_matches")?;

    let match_rows = match_stmt
        .query_map(params![person_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<f64>>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })
        .context("query dna_matches")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect dna_matches")?;

    // Load segments for this person (kind = 'match')
    let mut seg_stmt = conn
        .prepare(
            "SELECT match_name, chromosome, start_pos, end_pos, centimorgans, ancestry, branch_side, branch_label, uploaded_at
             FROM dna_segments
             WHERE person_id = ?1 AND segment_kind = 'match'
             ORDER BY match_name, chromosome, start_pos",
        )
        .context("prepare get_dna_matches segments")?;

    let seg_rows = seg_stmt
        .query_map(params![person_id], |row| {
            Ok(DnaMatchSegment {
                match_name: row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                chromosome: row.get(1)?,
                start_pos: row.get(2)?,
                end_pos: row.get(3)?,
                centimorgans: row.get(4)?,
                ancestry: row.get(5)?,
                branch_side: row.get(6)?,
                branch_label: row.get(7)?,
                uploaded_at: row.get(8)?,
            })
        })
        .context("query dna_match segments")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect dna_match segments")?;

    // Group segments by match_name
    let mut seg_map: std::collections::HashMap<String, Vec<DnaMatchSegment>> =
        std::collections::HashMap::new();
    for seg in seg_rows {
        seg_map.entry(seg.match_name.clone()).or_default().push(seg);
    }

    let items: Vec<DnaMatchItem> = match_rows
        .into_iter()
        .map(
            |(
                match_name,
                total_cm,
                segments_count,
                predicted_relationship,
                side,
                notes_json,
                updated_at,
            )| {
                let notes = serde_json::from_str::<Value>(&notes_json)
                    .unwrap_or_else(|_| Value::Object(serde_json::Map::new()));
                let segments = seg_map.remove(&match_name).unwrap_or_default();
                DnaMatchItem {
                    match_name,
                    total_cm,
                    segments_count,
                    predicted_relationship,
                    side,
                    notes,
                    updated_at,
                    segments,
                }
            },
        )
        .collect();

    Ok(DnaMatchesResponse { items })
}

// ---------------------------------------------------------------------------
// DNA Painter
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct DnaPainterSegment {
    pub source: String,
    pub chromosome: String,
    pub start_pos: i64,
    pub end_pos: i64,
    pub centimorgans: Option<f64>,
    pub ancestry: Option<String>,
    pub match_name: Option<String>,
    pub branch_side: Option<String>,
    pub branch_label: Option<String>,
    pub ancestor_person_id: Option<String>,
    pub segment_kind: String,
    pub uploaded_at: String,
    pub genomic_range: String,
    pub branch_key: String,
    pub inferred_branch_label: String,
    pub inferred_branch_side: Option<String>,
    pub probable_ancestor: Option<String>,
    pub traits: Vec<DnaTraitItem>,
    pub trait_count: i64,
}

#[derive(Debug, Serialize)]
pub struct DnaPainterLegendEntry {
    pub branch_key: String,
    pub label: String,
    pub side: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DnaPainterSummary {
    pub segments: usize,
    pub sources: Vec<String>,
    pub phased: bool,
}

#[derive(Debug, Serialize)]
pub struct DnaPainterResponse {
    pub person_id: String,
    pub segments: Vec<DnaPainterSegment>,
    pub legend: Vec<DnaPainterLegendEntry>,
    pub summary: DnaPainterSummary,
}

#[allow(clippy::too_many_lines)]
pub fn get_dna_painter(conn: &Connection, person_id: &str) -> Result<DnaPainterResponse> {
    let mut stmt = conn
        .prepare(
            "SELECT source, chromosome, start_pos, end_pos, centimorgans, ancestry,
                    match_name, branch_side, branch_label, ancestor_person_id, segment_kind, uploaded_at
             FROM dna_segments
             WHERE person_id = ?1 AND segment_kind != 'match'
             ORDER BY chromosome, start_pos",
        )
        .context("prepare get_dna_painter")?;

    #[allow(clippy::items_after_statements)]
    #[derive(Debug)]
    struct RawSeg {
        source: String,
        chromosome: String,
        start_pos: i64,
        end_pos: i64,
        centimorgans: Option<f64>,
        ancestry: Option<String>,
        match_name: Option<String>,
        branch_side: Option<String>,
        branch_label: Option<String>,
        ancestor_person_id: Option<String>,
        segment_kind: String,
        uploaded_at: String,
    }

    let raw_segs: Vec<RawSeg> = stmt
        .query_map(params![person_id], |row| {
            Ok(RawSeg {
                source: row.get(0)?,
                chromosome: row.get(1)?,
                start_pos: row.get(2)?,
                end_pos: row.get(3)?,
                centimorgans: row.get(4)?,
                ancestry: row.get(5)?,
                match_name: row.get(6)?,
                branch_side: row.get(7)?,
                branch_label: row.get(8)?,
                ancestor_person_id: row.get(9)?,
                segment_kind: row.get(10)?,
                uploaded_at: row.get(11)?,
            })
        })
        .context("query get_dna_painter segments")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_dna_painter segments")?;

    // Load all traits for this person to filter by position range
    let mut trait_stmt = conn
        .prepare(
            "SELECT s.rsid, s.chromosome, s.position, s.genotype,
                    t.category, t.trait_name, t.allele, t.effect, t.confidence, t.source_url
             FROM dna_raw_snps s
             JOIN dna_traits t ON t.rsid = s.rsid
             WHERE s.person_id = ?1
             ORDER BY s.chromosome, s.position",
        )
        .context("prepare get_dna_painter traits")?;

    #[derive(Debug, Clone)]
    struct TraitRec {
        rsid: String,
        chromosome: String,
        position: i64,
        genotype: String,
        _category: String,
        trait_name: String,
        allele: String,
        effect: String,
        confidence: Option<String>,
        source_url: Option<String>,
    }

    let all_traits: Vec<TraitRec> = trait_stmt
        .query_map(params![person_id], |row| {
            Ok(TraitRec {
                rsid: row.get(0)?,
                chromosome: row.get(1)?,
                position: row.get(2)?,
                genotype: row.get(3)?,
                _category: row.get(4)?,
                trait_name: row.get(5)?,
                allele: row.get(6)?,
                effect: row.get(7)?,
                confidence: row.get(8)?,
                source_url: row.get(9)?,
            })
        })
        .context("query painter traits")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect painter traits")?;

    let mut legend_map: std::collections::HashMap<String, DnaPainterLegendEntry> =
        std::collections::HashMap::new();
    let mut sources_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut phased = false;

    let mut segments: Vec<DnaPainterSegment> = Vec::new();

    for seg in raw_segs {
        let genomic_range = format!("{}:{}-{}", seg.chromosome, seg.start_pos, seg.end_pos);

        // Infer branch
        let branch_key = seg
            .branch_label
            .clone()
            .or_else(|| seg.ancestry.clone())
            .or_else(|| seg.branch_side.clone())
            .unwrap_or_else(|| "unknown".to_string());

        let inferred_branch_label = seg
            .branch_label
            .clone()
            .unwrap_or_else(|| branch_key.clone());
        let inferred_branch_side = seg.branch_side.clone();
        let probable_ancestor = seg.ancestor_person_id.clone();

        if seg.branch_side.is_some() {
            phased = true;
        }

        sources_set.insert(seg.source.clone());

        legend_map
            .entry(branch_key.clone())
            .or_insert_with(|| DnaPainterLegendEntry {
                branch_key: branch_key.clone(),
                label: inferred_branch_label.clone(),
                side: inferred_branch_side.clone(),
            });

        // Filter traits for this segment (chromosome + position range), limit 6
        let seg_chr = &seg.chromosome;
        let seg_start = seg.start_pos;
        let seg_end = seg.end_pos;

        let matching_traits: Vec<&TraitRec> = all_traits
            .iter()
            .filter(|t| {
                &t.chromosome == seg_chr && t.position >= seg_start && t.position <= seg_end
            })
            .collect();

        #[allow(clippy::cast_possible_wrap)]
        let trait_count = matching_traits.len() as i64;
        let traits: Vec<DnaTraitItem> = matching_traits
            .into_iter()
            .take(6)
            .map(|t| {
                let copies = compute_copies(&t.genotype, &t.allele);
                DnaTraitItem {
                    rsid: t.rsid.clone(),
                    chromosome: t.chromosome.clone(),
                    position: t.position,
                    genotype: t.genotype.clone(),
                    trait_name: t.trait_name.clone(),
                    allele: t.allele.clone(),
                    effect: t.effect.clone(),
                    confidence: t.confidence.clone(),
                    source_url: t.source_url.clone(),
                    copies,
                }
            })
            .collect();

        segments.push(DnaPainterSegment {
            source: seg.source,
            chromosome: seg.chromosome,
            start_pos: seg.start_pos,
            end_pos: seg.end_pos,
            centimorgans: seg.centimorgans,
            ancestry: seg.ancestry,
            match_name: seg.match_name,
            branch_side: seg.branch_side,
            branch_label: seg.branch_label,
            ancestor_person_id: seg.ancestor_person_id,
            segment_kind: seg.segment_kind,
            uploaded_at: seg.uploaded_at,
            genomic_range,
            branch_key,
            inferred_branch_label,
            inferred_branch_side,
            probable_ancestor,
            traits,
            trait_count,
        });
    }

    let mut legend: Vec<DnaPainterLegendEntry> = legend_map.into_values().collect();
    legend.sort_by(|a, b| a.branch_key.cmp(&b.branch_key));

    let sources: Vec<String> = sources_set.into_iter().collect();
    let seg_count = segments.len();

    Ok(DnaPainterResponse {
        person_id: person_id.to_string(),
        segments,
        legend,
        summary: DnaPainterSummary {
            segments: seg_count,
            sources,
            phased,
        },
    })
}

#[derive(Debug, Clone)]
pub struct DnaSegmentInput {
    pub chromosome: String,
    pub start_pos: i64,
    pub end_pos: i64,
    pub centimorgans: Option<f64>,
    pub ancestry: Option<String>,
    pub match_name: Option<String>,
    pub branch_side: Option<String>,
    pub branch_label: Option<String>,
    pub ancestor_person_id: Option<String>,
    pub segment_kind: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DnaRawSnpInput {
    pub rsid: String,
    pub chromosome: String,
    pub position: i64,
    pub genotype: String,
}

#[derive(Debug, Clone)]
pub struct DnaEthnicityInput {
    pub region: String,
    pub percentage: f64,
    pub reference_panel: Option<String>,
    pub generation_estimate: Option<String>,
    pub side: Option<String>,
    pub color_hint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DnaMatchSegmentInput {
    pub source: Option<String>,
    pub chromosome: String,
    pub start_pos: i64,
    pub end_pos: i64,
    pub centimorgans: Option<f64>,
    pub ancestry: Option<String>,
    pub branch_side: Option<String>,
    pub branch_label: Option<String>,
    pub ancestor_person_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DnaMatchInput {
    pub match_name: String,
    pub total_cm: Option<f64>,
    pub segments_count: Option<i64>,
    pub predicted_relationship: Option<String>,
    pub side: Option<String>,
    pub notes: Value,
    pub segments: Vec<DnaMatchSegmentInput>,
}

fn clean_optional_string(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(std::borrow::ToOwned::to_owned)
}

pub fn upsert_dna_segments(
    conn: &Connection,
    person_id: &str,
    source: &str,
    segments: &[DnaSegmentInput],
) -> Result<usize> {
    let source_norm = source.trim();
    anyhow::ensure!(!source_norm.is_empty(), "dna source is empty");

    let now = crate::db::events::utc_now();
    conn.execute(
        "DELETE FROM dna_segments WHERE person_id = ?1 AND source = ?2",
        params![person_id, source_norm],
    )
    .context("delete previous dna_segments by source")?;

    let mut stmt = conn
        .prepare(
            "INSERT INTO dna_segments(
                person_id, source, chromosome, start_pos, end_pos, centimorgans, ancestry,
                match_name, branch_side, branch_label, ancestor_person_id, segment_kind, uploaded_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        )
        .context("prepare insert dna_segments")?;

    let mut stored = 0usize;
    for seg in segments {
        let chromosome = seg.chromosome.trim();
        if chromosome.is_empty() {
            continue;
        }

        let start_pos = seg.start_pos.max(0);
        let end_pos = if seg.end_pos <= 0 {
            start_pos
        } else {
            seg.end_pos
        };
        let segment_kind = seg
            .segment_kind
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("painter");

        stmt.execute(params![
            person_id,
            source_norm,
            chromosome,
            start_pos,
            end_pos,
            seg.centimorgans,
            clean_optional_string(seg.ancestry.as_deref()),
            clean_optional_string(seg.match_name.as_deref()),
            clean_optional_string(seg.branch_side.as_deref()),
            clean_optional_string(seg.branch_label.as_deref()),
            clean_optional_string(seg.ancestor_person_id.as_deref()),
            segment_kind,
            now,
        ])
        .context("insert dna_segment row")?;
        stored = stored.saturating_add(1);
    }

    Ok(stored)
}

pub fn replace_dna_raw_snps(
    conn: &Connection,
    person_id: &str,
    snps: &[DnaRawSnpInput],
) -> Result<usize> {
    let now = crate::db::events::utc_now();

    conn.execute(
        "DELETE FROM dna_raw_snps WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete previous dna_raw_snps")?;

    let mut stmt = conn
        .prepare(
            "INSERT INTO dna_raw_snps(person_id, rsid, chromosome, position, genotype, uploaded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .context("prepare insert dna_raw_snps")?;

    let mut stored = 0usize;
    for snp in snps {
        let rsid = snp.rsid.trim();
        let chromosome = snp.chromosome.trim();
        let genotype = snp.genotype.trim().to_uppercase();
        if rsid.is_empty() || chromosome.is_empty() || genotype.is_empty() {
            continue;
        }

        stmt.execute(params![
            person_id,
            rsid,
            chromosome,
            snp.position.max(0),
            genotype,
            now,
        ])
        .context("insert dna_raw_snp row")?;
        stored = stored.saturating_add(1);
    }

    Ok(stored)
}

pub fn replace_dna_ethnicity(
    conn: &Connection,
    person_id: &str,
    rows: &[DnaEthnicityInput],
) -> Result<usize> {
    let now = crate::db::events::utc_now();

    conn.execute(
        "DELETE FROM dna_ethnicity WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete previous dna_ethnicity")?;

    let mut stmt = conn
        .prepare(
            "INSERT INTO dna_ethnicity(
                person_id, region, percentage, reference_panel, generation_estimate, side, color_hint, updated_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .context("prepare insert dna_ethnicity")?;

    let mut stored = 0usize;
    for row in rows {
        let region = row.region.trim();
        if region.is_empty() {
            continue;
        }

        stmt.execute(params![
            person_id,
            region,
            row.percentage,
            clean_optional_string(row.reference_panel.as_deref()),
            clean_optional_string(row.generation_estimate.as_deref()),
            clean_optional_string(row.side.as_deref()),
            clean_optional_string(row.color_hint.as_deref()),
            now,
        ])
        .context("insert dna_ethnicity row")?;
        stored = stored.saturating_add(1);
    }

    Ok(stored)
}

pub fn upsert_dna_haplogroups(
    conn: &Connection,
    person_id: &str,
    y_haplogroup: Option<&str>,
    mt_haplogroup: Option<&str>,
    y_timeline: Option<&Value>,
    mt_timeline: Option<&Value>,
    notes: Option<&Value>,
) -> Result<DnaHaplogroupsResponse> {
    let now = crate::db::events::utc_now();
    let y_timeline_value = y_timeline
        .cloned()
        .filter(|v| v.is_array())
        .unwrap_or_else(|| Value::Array(vec![]));
    let mt_timeline_value = mt_timeline
        .cloned()
        .filter(|v| v.is_array())
        .unwrap_or_else(|| Value::Array(vec![]));
    let notes_value = notes
        .cloned()
        .filter(|v| v.is_object())
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));

    let y_timeline_json =
        serde_json::to_string(&y_timeline_value).context("serialize y_timeline")?;
    let mt_timeline_json =
        serde_json::to_string(&mt_timeline_value).context("serialize mt_timeline")?;
    let notes_json = serde_json::to_string(&notes_value).context("serialize notes")?;

    conn.execute(
        "INSERT INTO dna_haplogroups(
            person_id, y_haplogroup, mt_haplogroup, y_timeline_json, mt_timeline_json, notes_json, updated_at
         )
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(person_id) DO UPDATE SET
            y_haplogroup = excluded.y_haplogroup,
            mt_haplogroup = excluded.mt_haplogroup,
            y_timeline_json = excluded.y_timeline_json,
            mt_timeline_json = excluded.mt_timeline_json,
            notes_json = excluded.notes_json,
            updated_at = excluded.updated_at",
        params![
            person_id,
            clean_optional_string(y_haplogroup),
            clean_optional_string(mt_haplogroup),
            y_timeline_json,
            mt_timeline_json,
            notes_json,
            now,
        ],
    )
    .context("upsert dna_haplogroups")?;

    get_dna_haplogroups(conn, person_id)
}

pub fn replace_dna_matches(
    conn: &Connection,
    person_id: &str,
    matches: &[DnaMatchInput],
) -> Result<usize> {
    let now = crate::db::events::utc_now();

    conn.execute(
        "DELETE FROM dna_matches WHERE person_id = ?1",
        params![person_id],
    )
    .context("delete previous dna_matches")?;
    conn.execute(
        "DELETE FROM dna_segments WHERE person_id = ?1 AND segment_kind = 'match'",
        params![person_id],
    )
    .context("delete previous match dna_segments")?;

    let mut match_stmt = conn
        .prepare(
            "INSERT INTO dna_matches(
                person_id, match_name, total_cm, segments_count, predicted_relationship, side, notes_json, updated_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(person_id, match_name) DO UPDATE SET
                total_cm = excluded.total_cm,
                segments_count = excluded.segments_count,
                predicted_relationship = excluded.predicted_relationship,
                side = excluded.side,
                notes_json = excluded.notes_json,
                updated_at = excluded.updated_at",
        )
        .context("prepare insert dna_matches")?;

    let mut seg_stmt = conn
        .prepare(
            "INSERT INTO dna_segments(
                person_id, source, chromosome, start_pos, end_pos, centimorgans, ancestry,
                match_name, branch_side, branch_label, ancestor_person_id, segment_kind, uploaded_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'match', ?12)",
        )
        .context("prepare insert match dna_segments")?;

    let mut stored = 0usize;
    for item in matches {
        let match_name = item.match_name.trim();
        if match_name.is_empty() {
            continue;
        }

        let notes_json = serde_json::to_string(&item.notes).context("serialize match notes")?;
        let inferred_count = i64::try_from(item.segments.len()).unwrap_or(i64::MAX);
        let segments_count = item.segments_count.unwrap_or(inferred_count);

        match_stmt
            .execute(params![
                person_id,
                match_name,
                item.total_cm,
                segments_count,
                clean_optional_string(item.predicted_relationship.as_deref()),
                clean_optional_string(item.side.as_deref()),
                notes_json,
                now,
            ])
            .context("insert dna_match row")?;

        for seg in &item.segments {
            let chromosome = seg.chromosome.trim();
            if chromosome.is_empty() {
                continue;
            }

            seg_stmt
                .execute(params![
                    person_id,
                    clean_optional_string(seg.source.as_deref())
                        .unwrap_or_else(|| "matches".to_string()),
                    chromosome,
                    seg.start_pos.max(0),
                    if seg.end_pos <= 0 {
                        seg.start_pos.max(0)
                    } else {
                        seg.end_pos
                    },
                    seg.centimorgans,
                    clean_optional_string(seg.ancestry.as_deref()),
                    match_name,
                    clean_optional_string(seg.branch_side.as_deref())
                        .or_else(|| clean_optional_string(item.side.as_deref())),
                    clean_optional_string(seg.branch_label.as_deref()),
                    clean_optional_string(seg.ancestor_person_id.as_deref()),
                    now,
                ])
                .context("insert dna_match segment row")?;
        }

        stored = stored.saturating_add(1);
    }

    Ok(stored)
}
