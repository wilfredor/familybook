/// DB layer for `dna_snp_annotations` — variant metadata downloaded from
/// Ensembl (and potentially other sources in future).
///
/// The table is keyed by RSID and is *global* (not per-person): the same
/// annotation record is shared across all people who carry that SNP.
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::sync::snp_download::SnpAnnotation;

// ── Row type ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct SnpAnnotationRow {
    pub rsid:                  String,
    pub gene:                  Option<String>,
    pub consequence:           Option<String>,
    pub maf:                   Option<f64>,
    pub minor_allele:          Option<String>,
    pub clinical_significance: Option<String>,
    pub source:                Option<String>,
    pub fetched_at:            Option<String>,
    pub snpedia_summary:       Option<String>,
}

// ── Write ─────────────────────────────────────────────────────────────────────

/// Upsert a batch of annotations in a single transaction.
pub fn upsert_batch(conn: &mut Connection, items: &[SnpAnnotation]) -> Result<()> {
    let tx = conn.transaction().context("begin upsert_batch transaction")?;
    {
        let mut stmt = tx.prepare_cached(
            "INSERT INTO dna_snp_annotations
                 (rsid, gene, consequence, maf, minor_allele,
                  clinical_significance, source, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))
             ON CONFLICT(rsid) DO UPDATE SET
               gene                  = excluded.gene,
               consequence           = excluded.consequence,
               maf                   = excluded.maf,
               minor_allele          = excluded.minor_allele,
               clinical_significance = excluded.clinical_significance,
               source                = excluded.source,
               fetched_at            = excluded.fetched_at",
        )?;
        for item in items {
            stmt.execute(params![
                item.rsid,
                item.gene,
                item.consequence,
                item.maf,
                item.minor_allele,
                item.clinical_significance,
                item.source,
            ])
            .context("upsert annotation row")?;
        }
    }
    tx.commit().context("commit upsert_batch transaction")?;
    Ok(())
}

// ── Read ──────────────────────────────────────────────────────────────────────

pub fn get_annotation(conn: &Connection, rsid: &str) -> Result<Option<SnpAnnotationRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT rsid, gene, consequence, maf, minor_allele,
                clinical_significance, source, fetched_at, snpedia_summary
         FROM dna_snp_annotations WHERE rsid = ?1",
    )?;
    let row = stmt
        .query_row([rsid], |r| {
            Ok(SnpAnnotationRow {
                rsid:                  r.get(0)?,
                gene:                  r.get(1)?,
                consequence:           r.get(2)?,
                maf:                   r.get(3)?,
                minor_allele:          r.get(4)?,
                clinical_significance: r.get(5)?,
                source:                r.get(6)?,
                fetched_at:            r.get(7)?,
                snpedia_summary:       r.get(8)?,
            })
        })
        .optional()?;
    Ok(row)
}

/// Upsert only the `snpedia_summary` column for a single RSID.
/// If the row does not exist yet, inserts a minimal stub.
pub fn upsert_snpedia_summary(conn: &mut Connection, rsid: &str, summary: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO dna_snp_annotations (rsid, snpedia_summary)
         VALUES (?1, ?2)
         ON CONFLICT(rsid) DO UPDATE SET snpedia_summary = excluded.snpedia_summary",
        params![rsid, summary],
    )
    .context("upsert snpedia_summary")?;
    Ok(())
}

pub fn count_annotations(conn: &Connection) -> Result<usize> {
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM dna_snp_annotations", [], |r| {
            r.get(0)
        })
        .context("count dna_snp_annotations")?;
    Ok(n as usize)
}
