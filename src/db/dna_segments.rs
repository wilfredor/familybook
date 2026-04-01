use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Input types for writing DNA data
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

pub(crate) fn clean_optional_string(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(std::borrow::ToOwned::to_owned)
}

// ---------------------------------------------------------------------------
// CRUD operations
// ---------------------------------------------------------------------------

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
) -> Result<crate::dna::analysis::DnaHaplogroupsResponse> {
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

    crate::dna::analysis::get_dna_haplogroups(conn, person_id)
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
