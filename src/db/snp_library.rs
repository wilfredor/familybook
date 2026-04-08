/// Global SNP reference library: joins `dna_traits` with `dna_snp_annotations`
/// to provide a per-rsid summary with all associated traits and genomic metadata.
///
/// This module is *person-independent* — it reflects the reference database, not
/// any individual's genotype.
use anyhow::{Context, Result};
use rusqlite::Connection;
use serde::Serialize;

// ── Row type ──────────────────────────────────────────────────────────────────

/// One row in the SNP library list (one entry per distinct rsid).
#[derive(Debug, Clone, Serialize)]
pub struct SnpLibraryEntry {
    pub rsid: String,
    pub gene: Option<String>,
    pub consequence: Option<String>,
    pub maf: Option<f64>,
    pub minor_allele: Option<String>,
    pub clinical_significance: Option<String>,
    /// Number of distinct (category, trait_name, allele) rows for this rsid.
    pub trait_count: usize,
    /// Comma-separated distinct categories, e.g. "health,physical".
    pub categories: Option<String>,
    /// JSON array of trait objects: [{category, trait_name, allele, effect, confidence}].
    pub traits_json: String,
    /// Plain-text summary fetched from SNPedia, if available.
    pub snpedia_summary: Option<String>,
}

// ── Query ─────────────────────────────────────────────────────────────────────

/// Return a paginated, optionally filtered list of SNP library entries.
///
/// * `filter` — matched case-insensitively against rsid, gene, trait_name, effect.
/// * `category` — if non-empty, restricts to that category (e.g. "health").
/// * Returns `(rows, total_count)`.
pub fn query_snp_library(
    conn: &Connection,
    filter: &str,
    category: &str,
    page: usize,
    page_size: usize,
) -> Result<(Vec<SnpLibraryEntry>, usize)> {
    let offset = page * page_size;

    // Build WHERE conditions with parameterized placeholders
    let mut conditions: Vec<String> = Vec::new();
    let mut bind_params: Vec<String> = Vec::new();
    let mut arg_idx = 1usize;

    if !filter.is_empty() {
        let pat = format!("%{filter}%");
        conditions.push(format!(
            "(dt.rsid LIKE ?{arg_idx} OR COALESCE(a.gene,'') LIKE ?{arg_idx} \
              OR dt.trait_name LIKE ?{arg_idx} OR dt.effect LIKE ?{arg_idx})"
        ));
        bind_params.push(pat);
        arg_idx += 1;
    }
    if !category.is_empty() {
        conditions.push(format!("dt.category = ?{arg_idx}"));
        bind_params.push(category.to_string());
        // arg_idx += 1;  // would be needed if more params were added below
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };

    // Count query (over grouped rsids)
    let count_sql = format!(
        "SELECT COUNT(*) FROM (
            SELECT dt.rsid
            FROM dna_traits dt
            LEFT JOIN dna_snp_annotations a ON a.rsid = dt.rsid
            {where_clause}
            GROUP BY dt.rsid
         )"
    );

    let total: usize = conn
        .query_row(
            &count_sql,
            rusqlite::params_from_iter(bind_params.iter()),
            |r| r.get::<_, i64>(0),
        )
        .context("count snp_library")?
        .try_into()
        .unwrap_or(0);

    // Data query
    let rows_sql = format!(
        "SELECT
            dt.rsid,
            MAX(a.gene)                   AS gene,
            MAX(a.consequence)            AS consequence,
            MAX(a.maf)                    AS maf,
            MAX(a.minor_allele)           AS minor_allele,
            MAX(a.clinical_significance)  AS clinical_significance,
            COUNT(*)                      AS trait_count,
            GROUP_CONCAT(DISTINCT dt.category) AS categories,
            json_group_array(
                json_object(
                    'category',   dt.category,
                    'trait_name', dt.trait_name,
                    'allele',     dt.allele,
                    'effect',     dt.effect,
                    'confidence', COALESCE(dt.confidence, '')
                )
            ) AS traits_json,
            MAX(a.snpedia_summary)        AS snpedia_summary
         FROM dna_traits dt
         LEFT JOIN dna_snp_annotations a ON a.rsid = dt.rsid
         {where_clause}
         GROUP BY dt.rsid
         ORDER BY dt.rsid
         LIMIT {page_size} OFFSET {offset}"
    );

    let mut stmt = conn
        .prepare(&rows_sql)
        .context("prepare snp_library query")?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind_params.iter()), |r| {
            Ok(SnpLibraryEntry {
                rsid: r.get(0)?,
                gene: r.get(1)?,
                consequence: r.get(2)?,
                maf: r.get(3)?,
                minor_allele: r.get(4)?,
                clinical_significance: r.get(5)?,
                trait_count: r.get::<_, i64>(6).map(|v| v as usize)?,
                categories: r.get(7)?,
                traits_json: r
                    .get::<_, Option<String>>(8)?
                    .unwrap_or_else(|| "[]".into()),
                snpedia_summary: r.get(9)?,
            })
        })
        .context("query snp_library")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect snp_library")?;

    Ok((rows, total))
}
