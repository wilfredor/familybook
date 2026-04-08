/// SNP annotation download service.
///
/// Fetches variant metadata from the Ensembl REST API for all RSIDs stored in
/// `dna_raw_snps` for a given person, and saves the results into the
/// `dna_snp_annotations` table.
///
/// API used: POST https://rest.ensembl.org/variation/homo_sapiens
///   - Free, no API key required (15 req/s limit).
///   - Batch up to 200 RSIDs per request.
///   - Returns gene, consequence, MAF, minor allele, clinical significance.
use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use reqwest::Client;
use crate::db::pool::create_pool;
use serde::Deserialize;
use tokio::sync::mpsc;

const ENSEMBL_BATCH_URL: &str = "https://rest.ensembl.org/variation/homo_sapiens";
/// RSIDs per HTTP request (Ensembl soft-recommends ≤ 200 for POST).
const BATCH_SIZE: usize = 200;
/// Milliseconds to sleep between batches to stay within the 15 req/s limit.
const BATCH_DELAY_MS: u64 = 400;

// ── Public data types ─────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct SnpAnnotation {
    pub rsid: String,
    pub gene: Option<String>,
    pub consequence: Option<String>,
    pub maf: Option<f64>,
    pub minor_allele: Option<String>,
    pub clinical_significance: Option<String>,
    pub source: String,
}

/// Progress message: (rsids processed so far, total rsids).
pub type ProgressSender = mpsc::Sender<(usize, usize)>;

// ── Ensembl JSON response types ────────────────────────────────────────────────

#[derive(Deserialize, Debug, Default)]
struct EnsemblVariant {
    #[serde(rename = "MAF")]
    maf: Option<f64>,
    minor_allele: Option<String>,
    most_severe_consequence: Option<String>,
    mappings: Option<Vec<EnsemblMapping>>,
    clinical_significance: Option<Vec<String>>,
}

#[derive(Deserialize, Debug)]
struct EnsemblMapping {
    transcript_consequences: Option<Vec<EnsemblTranscriptConsequence>>,
}

#[derive(Deserialize, Debug)]
struct EnsemblTranscriptConsequence {
    gene_symbol: Option<String>,
}

// ── HTTP fetch ────────────────────────────────────────────────────────────────

/// Fetch annotation for a batch of RSIDs from Ensembl.
/// Returns one `SnpAnnotation` per RSID that the API recognised.
pub async fn fetch_ensembl_batch(client: &Client, rsids: &[String]) -> Result<Vec<SnpAnnotation>> {
    let body = serde_json::json!({ "ids": rsids });

    let resp = client
        .post(ENSEMBL_BATCH_URL)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await
        .context("Ensembl HTTP request failed")?;

    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        anyhow::bail!("Ensembl returned {status}: {text}");
    }

    // Ensembl returns a JSON object keyed by RSID.
    let data: HashMap<String, Option<EnsemblVariant>> = resp
        .json()
        .await
        .context("failed to parse Ensembl JSON response")?;

    let mut out = Vec::with_capacity(data.len());
    for (rsid, maybe_variant) in data {
        let variant = match maybe_variant {
            Some(v) => v,
            None => continue,
        };

        // Extract gene symbol from the first transcript consequence that has one.
        let gene = variant
            .mappings
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .flat_map(|m| m.transcript_consequences.as_deref().unwrap_or(&[]).iter())
            .find_map(|tc| tc.gene_symbol.clone());

        let clinical_sig = variant
            .clinical_significance
            .as_ref()
            .filter(|v| !v.is_empty())
            .map(|v| v.join("; "));

        out.push(SnpAnnotation {
            rsid: rsid.to_ascii_lowercase(),
            gene,
            consequence: variant.most_severe_consequence,
            maf: variant.maf,
            minor_allele: variant.minor_allele,
            clinical_significance: clinical_sig,
            source: "ensembl".to_string(),
        });
    }
    Ok(out)
}

// ── Main entry point ──────────────────────────────────────────────────────────

/// Download and persist SNP annotations for all RSIDs belonging to `person_id`.
///
/// Opens its own DB connections (safe to call on the background executor).
/// Sends `(done, total)` progress updates on `progress_tx` after each batch.
///
/// Returns `(annotated, total_rsids)`.
pub async fn download_snp_annotations(
    db_path: PathBuf,
    person_id: String,
    progress_tx: ProgressSender,
) -> Result<(usize, usize)> {
    let pool = create_pool(&db_path)?;

    // ── 1. Load all distinct RSIDs for this person ────────────────────────────
    let person_id_clone = person_id.clone();
    let rsids: Vec<String> = pool
        .get()
        .await
        .context("pool: acquire connection for RSIDs")?
        .interact(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT DISTINCT rsid FROM dna_raw_snps
                 WHERE person_id = ?1
                   AND rsid IS NOT NULL
                   AND rsid != ''
                   AND rsid LIKE 'rs%'
                 ORDER BY rsid",
            )?;
            let rows: Result<Vec<String>, _> = stmt
                .query_map([&person_id_clone], |r| r.get::<_, String>(0))?
                .collect();
            rows.map_err(anyhow::Error::from)
        })
        .await
        .map_err(|e| anyhow::anyhow!("pool interact error: {e}"))??;

    let total = rsids.len();
    if total == 0 {
        return Ok((0, 0));
    }

    // ── 2. Build HTTP client ──────────────────────────────────────────────────
    let client = Client::builder()
        .user_agent("FamilyBook/1.0 (genetic-genealogy)")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .context("build HTTP client")?;

    // ── 3. Fetch + persist in batches ────────────────────────────────────────
    let mut done = 0usize;
    let mut annotated = 0usize;

    for chunk in rsids.chunks(BATCH_SIZE) {
        let chunk_vec: Vec<String> = chunk.to_vec();

        match fetch_ensembl_batch(&client, &chunk_vec).await {
            Ok(annotations) => {
                let count = annotations.len();
                if count > 0 {
                    pool.get()
                        .await
                        .context("pool: acquire connection for annotations")?
                        .interact(move |conn| {
                            crate::db::dna_snp_annotations::upsert_batch(conn, &annotations)
                                .context("upsert SNP annotations")
                        })
                        .await
                        .map_err(|e| anyhow::anyhow!("pool interact: {e}"))??;
                    annotated += count;
                }
            }
            Err(e) => {
                // Log and continue — a single batch failure should not abort the run.
                eprintln!("[snp_download] batch error: {e:#}");
            }
        }

        done += chunk.len();
        let _ = progress_tx.try_send((done, total));

        tokio::time::sleep(std::time::Duration::from_millis(BATCH_DELAY_MS)).await;
    }

    Ok((annotated, total))
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotation_struct_fields() {
        let a = SnpAnnotation {
            rsid: "rs1234567".to_string(),
            gene: Some("BRCA1".to_string()),
            consequence: Some("missense_variant".to_string()),
            maf: Some(0.123),
            minor_allele: Some("A".to_string()),
            clinical_significance: Some("likely_pathogenic".to_string()),
            source: "ensembl".to_string(),
        };
        assert_eq!(a.rsid, "rs1234567");
        assert_eq!(a.gene.as_deref(), Some("BRCA1"));
        assert!((a.maf.unwrap() - 0.123).abs() < 1e-9);
    }
}
