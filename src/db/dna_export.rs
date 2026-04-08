/// DNA data export to CSV files.
///
/// Three export targets, all written to the user-chosen directory:
///
///   matches_<person_id>.csv   — one row per match
///   segments_<person_id>.csv  — one row per segment (all matches)
///   clusters_<person_id>.csv  — one row per match, with cluster_id assigned
///
/// All files use UTF-8, comma separator, and RFC 4180 quoting.
use std::fmt::Write as FmtWrite;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::dna::clustering::MatchCluster;

// ── Helpers ──────────────────────────────────────────────────────────────────

/// Wrap a field value in double-quotes if it contains a comma, quote, or newline.
fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn opt_csv(v: &Option<String>) -> String {
    v.as_deref().map(csv_field).unwrap_or_default()
}

fn opt_f64(v: Option<f64>) -> String {
    v.map(|f| format!("{f:.4}")).unwrap_or_default()
}

fn opt_i64(v: Option<i64>) -> String {
    v.map(|n| n.to_string()).unwrap_or_default()
}

// ── Matches export ────────────────────────────────────────────────────────────

/// Write matches_<person_id>.csv.
/// Returns the number of rows written.
pub fn export_matches_csv(
    conn: &Connection,
    person_id: &str,
    out_dir: &Path,
) -> Result<(PathBuf, usize)> {
    let mut stmt = conn.prepare(
        "SELECT match_name, total_cm, segments_count, predicted_relationship, side, updated_at
         FROM dna_matches
         WHERE person_id = ?1
         ORDER BY total_cm DESC NULLS LAST",
    )?;

    let mut csv =
        String::from("match_name,total_cm,segments_count,predicted_relationship,side,updated_at\n");
    let mut count = 0usize;

    let rows = stmt.query_map([person_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<f64>>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;

    for row in rows {
        let (name, cm, segs, rel, side, upd) = row.context("read match row")?;
        writeln!(
            csv,
            "{},{},{},{},{},{}",
            csv_field(&name),
            opt_f64(cm),
            opt_i64(segs),
            opt_csv(&rel),
            opt_csv(&side),
            csv_field(&upd),
        )
        .expect("write to String is infallible");
        count += 1;
    }

    let filename = format!("matches_{}.csv", sanitize_id(person_id));
    let path = out_dir.join(&filename);
    std::fs::write(&path, csv.as_bytes()).with_context(|| format!("write {}", path.display()))?;

    Ok((path, count))
}

// ── Segments export ───────────────────────────────────────────────────────────

/// Write segments_<person_id>.csv.
pub fn export_segments_csv(
    conn: &Connection,
    person_id: &str,
    out_dir: &Path,
) -> Result<(PathBuf, usize)> {
    let mut stmt = conn.prepare(
        "SELECT match_name, chromosome, start_pos, end_pos,
                centimorgans, ancestry, branch_side, branch_label, segment_kind
         FROM dna_segments
         WHERE person_id = ?1
         ORDER BY chromosome, start_pos",
    )?;

    let mut csv = String::from(
        "match_name,chromosome,start_pos,end_pos,centimorgans,ancestry,branch_side,branch_label,segment_kind\n",
    );
    let mut count = 0usize;

    let rows = stmt.query_map([person_id], |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, Option<f64>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<String>>(8)?,
        ))
    })?;

    for row in rows {
        let (name, chr, start, end, cm, anc, side, label, kind) =
            row.context("read segment row")?;
        writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{}",
            opt_csv(&name),
            csv_field(&chr),
            start,
            end,
            opt_f64(cm),
            opt_csv(&anc),
            opt_csv(&side),
            opt_csv(&label),
            opt_csv(&kind),
        )
        .expect("write to String is infallible");
        count += 1;
    }

    let filename = format!("segments_{}.csv", sanitize_id(person_id));
    let path = out_dir.join(&filename);
    std::fs::write(&path, csv.as_bytes()).with_context(|| format!("write {}", path.display()))?;

    Ok((path, count))
}

// ── Clusters export ───────────────────────────────────────────────────────────

/// Write clusters_<person_id>.csv from in-memory clustering results.
/// One row per match, ordered by cluster_id then match_name.
pub fn export_clusters_csv(
    clusters: &[MatchCluster],
    person_id: &str,
    out_dir: &Path,
) -> Result<(PathBuf, usize)> {
    let mut csv = String::from("cluster_id,cluster_total_cm,cluster_chromosomes,match_name\n");
    let mut count = 0usize;

    for cluster in clusters {
        let chrs = cluster.chromosomes.join(";");
        for match_name in &cluster.match_names {
            writeln!(
                csv,
                "{},{:.4},{},{}",
                cluster.cluster_id + 1, // 1-based for readability
                cluster.total_cm,
                csv_field(&chrs),
                csv_field(match_name),
            )
            .expect("write to String is infallible");
            count += 1;
        }
    }

    let filename = format!("clusters_{}.csv", sanitize_id(person_id));
    let path = out_dir.join(&filename);
    std::fs::write(&path, csv.as_bytes()).with_context(|| format!("write {}", path.display()))?;

    Ok((path, count))
}

// ── Combined export ───────────────────────────────────────────────────────────

/// Export result summary.
#[derive(Debug, Clone)]
pub struct DnaExportResult {
    pub matches_path: PathBuf,
    pub matches_count: usize,
    pub segments_path: PathBuf,
    pub segments_count: usize,
    /// None if no clusters were computed yet.
    pub clusters: Option<(PathBuf, usize)>,
}

/// Export all three CSV files (or two if `clusters` is empty).
pub fn export_all(
    conn: &Connection,
    person_id: &str,
    clusters: &[MatchCluster],
    out_dir: &Path,
) -> Result<DnaExportResult> {
    std::fs::create_dir_all(out_dir)
        .with_context(|| format!("create export dir {}", out_dir.display()))?;

    let (mp, mc) = export_matches_csv(conn, person_id, out_dir)?;
    let (sp, sc) = export_segments_csv(conn, person_id, out_dir)?;
    let clusters_out = if !clusters.is_empty() {
        Some(export_clusters_csv(clusters, person_id, out_dir)?)
    } else {
        None
    };

    Ok(DnaExportResult {
        matches_path: mp,
        matches_count: mc,
        segments_path: sp,
        segments_count: sc,
        clusters: clusters_out,
    })
}

/// Write traits_<person_id>.csv from `dna_traits`.
/// Returns (path, row_count).
pub fn export_traits_csv(
    conn: &Connection,
    person_id: &str,
    out_dir: &Path,
) -> Result<(PathBuf, usize)> {
    std::fs::create_dir_all(out_dir)
        .with_context(|| format!("create export dir {}", out_dir.display()))?;

    let mut stmt = conn.prepare(
        "SELECT rsid, genotype, trait_name, effect, confidence, source, updated_at
         FROM dna_traits
         WHERE person_id = ?1
         ORDER BY trait_name, rsid",
    )?;

    let mut csv = String::from("rsid,genotype,trait_name,effect,confidence,source,updated_at\n");
    let mut count = 0usize;

    let mut rows = stmt.query(rusqlite::params![person_id])?;
    while let Some(row) = rows.next()? {
        let rsid: String = row.get(0).unwrap_or_default();
        let genotype: String = row.get(1).unwrap_or_default();
        let trait_name: String = row.get(2).unwrap_or_default();
        let effect: Option<String> = row.get(3).unwrap_or_default();
        let confidence: Option<f64> = row.get(4).unwrap_or_default();
        let source: Option<String> = row.get(5).unwrap_or_default();
        let updated_at: Option<String> = row.get(6).unwrap_or_default();
        csv.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            csv_field(&rsid),
            csv_field(&genotype),
            csv_field(&trait_name),
            opt_csv(&effect),
            opt_f64(confidence),
            opt_csv(&source),
            opt_csv(&updated_at),
        ));
        count += 1;
    }

    let file_name = format!("traits_{}.csv", sanitize_id(person_id));
    let path = out_dir.join(&file_name);
    std::fs::write(&path, csv.as_bytes()).with_context(|| format!("write {}", path.display()))?;
    Ok((path, count))
}

/// Write ethnicity_<person_id>.csv from `dna_ethnicity`.
/// Returns (path, row_count).
pub fn export_ethnicity_csv(
    conn: &Connection,
    person_id: &str,
    out_dir: &Path,
) -> Result<(PathBuf, usize)> {
    std::fs::create_dir_all(out_dir)
        .with_context(|| format!("create export dir {}", out_dir.display()))?;

    let mut stmt = conn.prepare(
        "SELECT region, percentage, confidence, category, updated_at
         FROM dna_ethnicity
         WHERE person_id = ?1
         ORDER BY percentage DESC NULLS LAST",
    )?;

    let mut csv = String::from("region,percentage,confidence,category,updated_at\n");
    let mut count = 0usize;

    let mut rows = stmt.query(rusqlite::params![person_id])?;
    while let Some(row) = rows.next()? {
        let region: String = row.get(0).unwrap_or_default();
        let percentage: Option<f64> = row.get(1).unwrap_or_default();
        let confidence: Option<f64> = row.get(2).unwrap_or_default();
        let category: Option<String> = row.get(3).unwrap_or_default();
        let updated_at: Option<String> = row.get(4).unwrap_or_default();
        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            csv_field(&region),
            opt_f64(percentage),
            opt_f64(confidence),
            opt_csv(&category),
            opt_csv(&updated_at),
        ));
        count += 1;
    }

    let file_name = format!("ethnicity_{}.csv", sanitize_id(person_id));
    let path = out_dir.join(&file_name);
    std::fs::write(&path, csv.as_bytes()).with_context(|| format!("write {}", path.display()))?;
    Ok((path, count))
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Strip any char that isn't alphanumeric/hyphen/underscore from an ID so it
/// can be used safely as part of a filename.
fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_field_plain() {
        assert_eq!(csv_field("hello"), "hello");
    }

    #[test]
    fn csv_field_with_comma() {
        assert_eq!(csv_field("hello, world"), "\"hello, world\"");
    }

    #[test]
    fn csv_field_with_quote() {
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn sanitize_special_chars() {
        assert_eq!(sanitize_id("abc/def:123"), "abc_def_123");
    }

    #[test]
    fn export_clusters_empty() {
        let dir = tempfile::tempdir().unwrap();
        let (path, count) = export_clusters_csv(&[], "person1", dir.path()).unwrap();
        assert_eq!(count, 0);
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.starts_with("cluster_id,"));
    }
}
