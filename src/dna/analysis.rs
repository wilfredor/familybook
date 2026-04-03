use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

// ---------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Serialize)]
pub struct DnaSummary {
    pub has_segments: bool,
    pub has_raw_snps: bool,
    pub has_ethnicity: bool,
    pub has_haplogroups: bool,
    pub has_matches: bool,
    pub source: Option<String>,
    /// Total number of IBD/painter segment rows for this person.
    pub segment_count: usize,
    /// Sum of centimorgans across all segments (0.0 if none).
    pub segment_total_cm: f64,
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

    let (segment_total_cm,): (f64,) = conn
        .query_row(
            "SELECT COALESCE(SUM(centimorgans), 0.0) FROM dna_segments WHERE person_id = ?1",
            params![person_id],
            |r| Ok((r.get::<_, f64>(0)?,)),
        )
        .context("query dna_segments total_cm")?;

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
        segment_count: segments as usize,
        segment_total_cm,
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

pub(crate) fn compute_copies(genotype: &str, allele: &str) -> i64 {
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

fn load_painter_segments(conn: &Connection, person_id: &str) -> Result<Vec<RawSeg>> {
    let mut stmt = conn
        .prepare(
            "SELECT source, chromosome, start_pos, end_pos, centimorgans, ancestry,
                    match_name, branch_side, branch_label, ancestor_person_id, segment_kind, uploaded_at
             FROM dna_segments
             WHERE person_id = ?1 AND segment_kind != 'match'
             ORDER BY chromosome, start_pos",
        )
        .context("prepare get_dna_painter")?;

    stmt.query_map(params![person_id], |row| {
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
    .context("collect get_dna_painter segments")
}

fn load_painter_traits(conn: &Connection, person_id: &str) -> Result<Vec<TraitRec>> {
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

    trait_stmt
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
        .context("collect painter traits")
}

fn build_painter_segment(
    seg: RawSeg,
    all_traits: &[TraitRec],
    legend_map: &mut std::collections::HashMap<String, DnaPainterLegendEntry>,
    sources_set: &mut std::collections::BTreeSet<String>,
    phased: &mut bool,
) -> DnaPainterSegment {
    let genomic_range = format!("{}:{}-{}", seg.chromosome, seg.start_pos, seg.end_pos);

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
        *phased = true;
    }

    sources_set.insert(seg.source.clone());

    legend_map
        .entry(branch_key.clone())
        .or_insert_with(|| DnaPainterLegendEntry {
            branch_key: branch_key.clone(),
            label: inferred_branch_label.clone(),
            side: inferred_branch_side.clone(),
        });

    let seg_chr = &seg.chromosome;
    let seg_start = seg.start_pos;
    let seg_end = seg.end_pos;

    let matching_traits: Vec<&TraitRec> = all_traits
        .iter()
        .filter(|t| &t.chromosome == seg_chr && t.position >= seg_start && t.position <= seg_end)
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

    DnaPainterSegment {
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
    }
}

// ---------------------------------------------------------------------------
// Raw SNP listing & chromosome counts (for Markers / SNP Encyclopedia tab)
// ---------------------------------------------------------------------------

/// One row in the SNP encyclopedia table.
#[derive(Debug, Clone, Serialize)]
pub struct DnaSnpRow {
    pub rsid: String,
    pub chromosome: String,
    pub position: i64,
    pub genotype: String,
    /// Trait name from `dna_traits`, if any SNP association exists.
    pub trait_name: Option<String>,
    pub effect: Option<String>,
    pub category: Option<String>,
    /// Gene symbol from `dna_snp_annotations` (downloaded from Ensembl).
    pub gene: Option<String>,
    /// Most severe variant consequence (e.g. "missense_variant").
    pub consequence: Option<String>,
    /// Global minor allele frequency.
    pub maf: Option<f64>,
    /// Minor allele nucleotide.
    pub minor_allele: Option<String>,
    /// Clinical significance string (e.g. "likely_pathogenic; benign").
    pub clinical_significance: Option<String>,
}

/// SNP count per chromosome (for the chromosome ideogram density overlay).
#[derive(Debug, Clone, Serialize)]
pub struct DnaChromosomeCount {
    pub chromosome: String,
    pub snp_count: i64,
}

/// Returns a paginated, optionally-filtered list of raw SNPs for a person,
/// along with the total matching count (for pagination).
///
/// `filter` is matched against rsid (case-insensitive LIKE) or chromosome
/// (exact). Pass `""` to return all SNPs.
pub fn get_raw_snps_filtered(
    conn: &Connection,
    person_id: &str,
    filter: &str,
    page: usize,
    page_size: usize,
) -> Result<(Vec<DnaSnpRow>, usize)> {
    let offset = (page * page_size) as i64;
    let limit = page_size as i64;

    if filter.is_empty() {
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM dna_raw_snps WHERE person_id = ?1",
                params![person_id],
                |r| r.get(0),
            )
            .context("count snps total")?;

        let mut stmt = conn
            .prepare(
                "SELECT s.rsid, s.chromosome, s.position, s.genotype,
                        t.trait_name, t.effect, t.category,
                        a.gene, a.consequence, a.maf, a.minor_allele, a.clinical_significance
                 FROM dna_raw_snps s
                 LEFT JOIN (
                     SELECT rsid, trait_name, effect, category
                     FROM dna_traits GROUP BY rsid
                 ) t ON t.rsid = s.rsid
                 LEFT JOIN dna_snp_annotations a ON a.rsid = s.rsid
                 WHERE s.person_id = ?1
                 ORDER BY CAST(s.chromosome AS INTEGER), s.position
                 LIMIT ?2 OFFSET ?3",
            )
            .context("prepare snps all")?;

        let rows = stmt
            .query_map(params![person_id, limit, offset], |row| {
                Ok(DnaSnpRow {
                    rsid: row.get(0)?,
                    chromosome: row.get(1)?,
                    position: row.get(2)?,
                    genotype: row.get(3)?,
                    trait_name: row.get(4)?,
                    effect: row.get(5)?,
                    category: row.get(6)?,
                    gene: row.get(7)?,
                    consequence: row.get(8)?,
                    maf: row.get(9)?,
                    minor_allele: row.get(10)?,
                    clinical_significance: row.get(11)?,
                })
            })
            .context("query snps all")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect snps all")?;

        Ok((rows, total as usize))
    } else {
        let filter_like = format!("%{}%", filter.to_lowercase());

        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM dna_raw_snps
                 WHERE person_id = ?1
                   AND (LOWER(rsid) LIKE ?2 OR chromosome = ?3)",
                params![person_id, &filter_like, filter],
                |r| r.get(0),
            )
            .context("count snps filtered")?;

        let mut stmt = conn
            .prepare(
                "SELECT s.rsid, s.chromosome, s.position, s.genotype,
                        t.trait_name, t.effect, t.category,
                        a.gene, a.consequence, a.maf, a.minor_allele, a.clinical_significance
                 FROM dna_raw_snps s
                 LEFT JOIN (
                     SELECT rsid, trait_name, effect, category
                     FROM dna_traits GROUP BY rsid
                 ) t ON t.rsid = s.rsid
                 LEFT JOIN dna_snp_annotations a ON a.rsid = s.rsid
                 WHERE s.person_id = ?1
                   AND (LOWER(s.rsid) LIKE ?2 OR s.chromosome = ?3)
                 ORDER BY CAST(s.chromosome AS INTEGER), s.position
                 LIMIT ?4 OFFSET ?5",
            )
            .context("prepare snps filtered")?;

        let rows = stmt
            .query_map(
                params![person_id, &filter_like, filter, limit, offset],
                |row| {
                    Ok(DnaSnpRow {
                        rsid: row.get(0)?,
                        chromosome: row.get(1)?,
                        position: row.get(2)?,
                        genotype: row.get(3)?,
                        trait_name: row.get(4)?,
                        effect: row.get(5)?,
                        category: row.get(6)?,
                        gene: row.get(7)?,
                        consequence: row.get(8)?,
                        maf: row.get(9)?,
                        minor_allele: row.get(10)?,
                        clinical_significance: row.get(11)?,
                    })
                },
            )
            .context("query snps filtered")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect snps filtered")?;

        Ok((rows, total as usize))
    }
}

/// One SNP record for the chromosome detail view (all SNPs on a single chromosome).
#[derive(Debug, Clone, Serialize)]
pub struct DnaChromosomeSnp {
    pub rsid: String,
    pub position: i64,
    pub genotype: String,
    /// True if heterozygous (two different alleles).
    pub heterozygous: bool,
    pub trait_name: Option<String>,
    pub effect: Option<String>,
}

/// Returns all SNPs for a specific chromosome, ordered by position.
/// Used to draw tick marks in the chromosome detail view.
pub fn get_snps_for_chromosome(
    conn: &Connection,
    person_id: &str,
    chromosome: &str,
) -> Result<Vec<DnaChromosomeSnp>> {
    let mut stmt = conn
        .prepare(
            "SELECT s.rsid, s.position, s.genotype,
                    t.trait_name, t.effect
             FROM dna_raw_snps s
             LEFT JOIN (SELECT rsid, trait_name, effect FROM dna_traits GROUP BY rsid) t
               ON t.rsid = s.rsid
             WHERE s.person_id = ?1 AND s.chromosome = ?2
             ORDER BY s.position",
        )
        .context("prepare get_snps_for_chromosome")?;

    let rows = stmt
        .query_map(params![person_id, chromosome], |row| {
            let genotype: String = row.get(2)?;
            let heterozygous = is_heterozygous(&genotype);
            Ok(DnaChromosomeSnp {
                rsid: row.get(0)?,
                position: row.get(1)?,
                genotype,
                heterozygous,
                trait_name: row.get(3)?,
                effect: row.get(4)?,
            })
        })
        .context("query get_snps_for_chromosome")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_snps_for_chromosome")?;

    Ok(rows)
}

/// Returns true when the genotype has two different alleles.
fn is_heterozygous(genotype: &str) -> bool {
    if genotype.len() != 2 || genotype.contains('-') {
        return false;
    }
    let mut chars = genotype.chars();
    let a = chars.next();
    let b = chars.next();
    a != b
}

/// Returns SNP counts per chromosome for the ideogram density overlay.
pub fn get_snp_chromosome_counts(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<DnaChromosomeCount>> {
    let mut stmt = conn
        .prepare(
            "SELECT chromosome, COUNT(*) AS cnt
             FROM dna_raw_snps
             WHERE person_id = ?1
             GROUP BY chromosome
             ORDER BY CAST(chromosome AS INTEGER), chromosome",
        )
        .context("prepare snp_chr_counts")?;

    let rows = stmt
        .query_map(params![person_id], |row| {
            Ok(DnaChromosomeCount {
                chromosome: row.get(0)?,
                snp_count: row.get(1)?,
            })
        })
        .context("query snp_chr_counts")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect snp_chr_counts")?;

    Ok(rows)
}

// ── Genome-wide SNP quality-control statistics ─────────────────────────────

/// Platform-level QC statistics for a person's raw SNP data.
#[derive(Debug, Clone, Serialize)]
pub struct SnpGenomeStats {
    /// Total SNPs loaded (all rows in dna_raw_snps for this person).
    pub total_snps: i64,
    /// SNPs with a valid non-missing call (genotype doesn't contain '-').
    pub called_snps: i64,
    /// SNPs that are missing/no-call.
    pub missing_snps: i64,
    /// called / total (0.0–1.0).
    pub typing_rate: f64,
    /// Heterozygous SNPs (two distinct alleles, e.g. "AT", "CG").
    pub het_snps: i64,
    /// Homozygous SNPs (identical alleles, e.g. "AA", "TT").
    pub hom_snps: i64,
    /// het / called (0.0–1.0).
    pub het_rate: f64,
    /// Number of distinct chromosomes with ≥1 SNP.
    pub chromosomes_with_data: i64,
    /// Total unique rsIDs with a trait annotation (joined to dna_traits).
    pub annotated_snps: i64,
}

pub fn get_snp_genome_stats(conn: &Connection, person_id: &str) -> Result<SnpGenomeStats> {
    // Single-pass aggregate query: count total, missing, het, hom, chromosomes.
    let (total, called, missing, het, hom, chrs): (i64, i64, i64, i64, i64, i64) = conn
        .query_row(
            "SELECT
                COUNT(*) AS total,
                COUNT(CASE WHEN genotype NOT LIKE '%-%' THEN 1 END) AS called,
                COUNT(CASE WHEN genotype LIKE '%-%' THEN 1 END) AS missing,
                COUNT(CASE WHEN LENGTH(genotype)=2
                              AND SUBSTR(genotype,1,1) != SUBSTR(genotype,2,1)
                              AND genotype NOT LIKE '%-%' THEN 1 END) AS het,
                COUNT(CASE WHEN LENGTH(genotype)=2
                              AND SUBSTR(genotype,1,1)  = SUBSTR(genotype,2,1)
                              AND genotype NOT LIKE '%-%' THEN 1 END) AS hom,
                COUNT(DISTINCT chromosome) AS chrs
             FROM dna_raw_snps
             WHERE person_id = ?1",
            params![person_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .context("query snp_genome_stats")?;

    // Count annotated SNPs (rsids present in dna_traits).
    let annotated: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT s.rsid)
             FROM dna_raw_snps s
             INNER JOIN dna_traits t ON t.rsid = s.rsid
             WHERE s.person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .context("query annotated snp count")?;

    let typing_rate = if total > 0 {
        called as f64 / total as f64
    } else {
        0.0
    };
    let het_rate = if called > 0 {
        het as f64 / called as f64
    } else {
        0.0
    };

    Ok(SnpGenomeStats {
        total_snps: total,
        called_snps: called,
        missing_snps: missing,
        typing_rate,
        het_snps: het,
        hom_snps: hom,
        het_rate,
        chromosomes_with_data: chrs,
        annotated_snps: annotated,
    })
}

pub fn get_dna_painter(conn: &Connection, person_id: &str) -> Result<DnaPainterResponse> {
    let raw_segs = load_painter_segments(conn, person_id)?;
    let all_traits = load_painter_traits(conn, person_id)?;

    let mut legend_map: std::collections::HashMap<String, DnaPainterLegendEntry> =
        std::collections::HashMap::new();
    let mut sources_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut phased = false;

    let segments: Vec<DnaPainterSegment> = raw_segs
        .into_iter()
        .map(|seg| {
            build_painter_segment(
                seg,
                &all_traits,
                &mut legend_map,
                &mut sources_set,
                &mut phased,
            )
        })
        .collect();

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

// ─── Haplogroup helper queries ────────────────────────────────────────────────

/// Returns `(position, genotype)` pairs for all SNPs on the given chromosome
/// (e.g. `"Y"`, `"MT"`, `"X"`) for a person.  Used by the haplogroup scoring
/// engine to build the position→genotype lookup map.
pub fn get_raw_snps_for_chrom(
    conn: &Connection,
    person_id: &str,
    chromosome: &str,
) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn
        .prepare(
            "SELECT position, genotype
             FROM dna_raw_snps
             WHERE person_id = ?1 AND chromosome = ?2
             ORDER BY position",
        )
        .context("prepare get_raw_snps_for_chrom")?;

    let rows = stmt
        .query_map(params![person_id, chromosome], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .context("query get_raw_snps_for_chrom")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect get_raw_snps_for_chrom")?;

    Ok(rows)
}

/// Returns `(rsid, position)` pairs for the fingerprint RSIDs used to detect
/// the genome build (b36 vs b37 vs b38).  Only the four known fingerprint RSIDs
/// are returned; missing ones are simply absent from the result.
pub fn get_build_fingerprint_snps(
    conn: &Connection,
    person_id: &str,
) -> Result<Vec<(String, i64)>> {
    // The four fingerprint RSIDs from snipsa's detect_file_format().
    const FINGERPRINTS: &[&str] = &["rs6681049", "rs3131972", "rs3934834", "rs11260549"];
    let mut result = Vec::with_capacity(4);
    for rsid in FINGERPRINTS {
        let row: Option<i64> = conn
            .query_row(
                "SELECT position FROM dna_raw_snps
                 WHERE person_id = ?1 AND rsid = ?2
                 LIMIT 1",
                params![person_id, rsid],
                |r| r.get(0),
            )
            .optional()
            .with_context(|| format!("fingerprint query for {rsid}"))?;
        if let Some(pos) = row {
            result.push((rsid.to_string(), pos));
        }
    }
    Ok(result)
}
