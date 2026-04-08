/// CRUD helpers for the `dna_traits` reference table.
///
/// The table stores allele–effect associations used to annotate a person's
/// raw SNPs.  Each row is uniquely keyed on (rsid, category, trait_name,
/// allele) so a single SNP can have multiple entries across categories.
use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

// ── Data type ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct DnaTraitEntry {
    pub rsid: String,
    pub category: String, // "health" | "physical" | "behavior"
    pub trait_name: String,
    pub allele: String,
    pub effect: String,
    pub confidence: Option<String>,
    pub source_url: Option<String>,
}

// ── Queries ───────────────────────────────────────────────────────────────────

/// Return a paginated, optionally filtered list of all trait definitions.
///
/// `filter` is matched case-insensitively against rsid, trait_name, and
/// effect.  Returns `(rows, total_count)`.
pub fn list_dna_traits(
    conn: &Connection,
    filter: &str,
    page: usize,
    page_size: usize,
) -> Result<(Vec<DnaTraitEntry>, usize)> {
    let offset = page * page_size;

    let pat = format!("%{filter}%");

    let total: usize = if filter.is_empty() {
        conn.query_row("SELECT COUNT(*) FROM dna_traits", [], |r| r.get::<_, i64>(0))
            .context("count dna_traits")? as usize
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM dna_traits \
             WHERE rsid LIKE ?1 OR trait_name LIKE ?1 OR effect LIKE ?1",
            [&pat],
            |r| r.get::<_, i64>(0),
        )
        .context("count dna_traits")? as usize
    };

    let map_row = |row: &rusqlite::Row<'_>| {
        Ok(DnaTraitEntry {
            rsid: row.get(0)?,
            category: row.get(1)?,
            trait_name: row.get(2)?,
            allele: row.get(3)?,
            effect: row.get(4)?,
            confidence: row.get(5)?,
            source_url: row.get(6)?,
        })
    };

    let rows = if filter.is_empty() {
        let sql = format!(
            "SELECT rsid, category, trait_name, allele, effect, confidence, source_url
             FROM dna_traits
             ORDER BY category, trait_name, rsid
             LIMIT {page_size} OFFSET {offset}"
        );
        let mut stmt = conn.prepare(&sql).context("prepare list_dna_traits")?;
        stmt.query_map([], map_row)
            .context("query list_dna_traits")?
            .collect::<rusqlite::Result<Vec<_>>>()
    } else {
        let sql = format!(
            "SELECT rsid, category, trait_name, allele, effect, confidence, source_url
             FROM dna_traits
             WHERE rsid LIKE ?1 OR trait_name LIKE ?1 OR effect LIKE ?1
             ORDER BY category, trait_name, rsid
             LIMIT {page_size} OFFSET {offset}"
        );
        let mut stmt = conn.prepare(&sql).context("prepare list_dna_traits")?;
        stmt.query_map([&pat], map_row)
            .context("query list_dna_traits")?
            .collect::<rusqlite::Result<Vec<_>>>()
    }
        .context("collect list_dna_traits")?;

    Ok((rows, total))
}

/// Insert or replace a trait entry (upsert on primary key).
pub fn upsert_dna_trait(conn: &Connection, entry: &DnaTraitEntry) -> Result<()> {
    conn.execute(
        "INSERT INTO dna_traits (rsid, category, trait_name, allele, effect, confidence, source_url)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(rsid, category, trait_name, allele) DO UPDATE SET
             effect      = excluded.effect,
             confidence  = excluded.confidence,
             source_url  = excluded.source_url",
        params![
            &entry.rsid,
            &entry.category,
            &entry.trait_name,
            &entry.allele,
            &entry.effect,
            &entry.confidence,
            &entry.source_url,
        ],
    )
    .context("upsert dna_trait")?;
    Ok(())
}

/// Delete a trait entry by its composite primary key.
pub fn delete_dna_trait(
    conn: &Connection,
    rsid: &str,
    category: &str,
    trait_name: &str,
    allele: &str,
) -> Result<()> {
    conn.execute(
        "DELETE FROM dna_traits WHERE rsid=?1 AND category=?2 AND trait_name=?3 AND allele=?4",
        params![rsid, category, trait_name, allele],
    )
    .context("delete dna_trait")?;
    Ok(())
}

/// Total count of trait definitions.
pub fn count_dna_traits(conn: &Connection) -> Result<usize> {
    Ok(conn
        .query_row("SELECT COUNT(*) FROM dna_traits", [], |r| {
            r.get::<_, i64>(0)
        })
        .context("count dna_traits")? as usize)
}

// ── CSV bulk import ───────────────────────────────────────────────────────────

/// Result of a bulk CSV import.
#[derive(Debug, Clone)]
pub struct TraitImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

/// Parse and bulk-import a CSV / TSV file into `dna_traits`.
///
/// Accepted column headers (case-insensitive, comma or tab separated):
///   rsid | category | trait_name / trait | allele | effect | confidence | source_url
///
/// Rows with missing required fields are counted as skipped.
/// The function wraps all inserts in a single transaction.
pub fn import_traits_from_csv(
    conn: &mut Connection,
    path: &std::path::Path,
) -> Result<TraitImportResult> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("read CSV {}", path.display()))?;

    let mut lines = content.lines();

    // Detect separator and parse header row.
    let header_line = match lines.next() {
        Some(l) => l,
        None => {
            return Ok(TraitImportResult {
                imported: 0,
                skipped: 0,
                errors: vec![],
            });
        }
    };
    let sep = if header_line.contains('\t') {
        '\t'
    } else {
        ','
    };

    let headers: Vec<String> = split_csv_line(header_line, sep)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let col = |name: &str| -> Option<usize> { headers.iter().position(|h| h == name) };
    let idx_rsid = col("rsid");
    let idx_category = col("category");
    let idx_trait_name = col("trait_name").or_else(|| col("trait"));
    let idx_allele = col("allele");
    let idx_effect = col("effect");
    let idx_confidence = col("confidence");
    let idx_source_url = col("source_url").or_else(|| col("url"));

    if idx_rsid.is_none()
        || idx_category.is_none()
        || idx_trait_name.is_none()
        || idx_allele.is_none()
        || idx_effect.is_none()
    {
        anyhow::bail!(
            "CSV is missing required columns. Expected: rsid, category, trait_name, allele, effect. \
             Found headers: {}",
            headers.join(", ")
        );
    }

    let (i_rsid, i_cat, i_tn, i_al, i_eff) = (
        idx_rsid.expect("idx_rsid is Some: None case bailed above"),
        idx_category.expect("idx_category is Some: None case bailed above"),
        idx_trait_name.expect("idx_trait_name is Some: None case bailed above"),
        idx_allele.expect("idx_allele is Some: None case bailed above"),
        idx_effect.expect("idx_effect is Some: None case bailed above"),
    );

    let tx = conn.transaction().context("begin trait CSV transaction")?;
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut errors: Vec<String> = Vec::new();

    for (line_no, line) in lines.enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let fields = split_csv_line(line, sep);

        let get = |idx: usize| {
            fields
                .get(idx)
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };

        let rsid = get(i_rsid);
        let category = get(i_cat);
        let trait_name = get(i_tn);
        let allele = get(i_al);
        let effect = get(i_eff);

        if rsid.is_empty()
            || category.is_empty()
            || trait_name.is_empty()
            || allele.is_empty()
            || effect.is_empty()
        {
            skipped += 1;
            continue;
        }

        let confidence = idx_confidence.map(get).filter(|s| !s.is_empty());
        let source_url = idx_source_url.map(get).filter(|s| !s.is_empty());

        let result = tx.execute(
            "INSERT INTO dna_traits (rsid, category, trait_name, allele, effect, confidence, source_url)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(rsid, category, trait_name, allele) DO UPDATE SET
                 effect     = excluded.effect,
                 confidence = excluded.confidence,
                 source_url = excluded.source_url",
            rusqlite::params![rsid, category, trait_name, allele, effect, confidence, source_url],
        );

        match result {
            Ok(_) => imported += 1,
            Err(e) => {
                if errors.len() < 20 {
                    errors.push(format!("línea {}: {e}", line_no + 2));
                }
                skipped += 1;
            }
        }
    }

    tx.commit().context("commit trait CSV transaction")?;
    Ok(TraitImportResult {
        imported,
        skipped,
        errors,
    })
}

/// Split a single CSV/TSV line respecting double-quoted fields.
fn split_csv_line(line: &str, sep: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;

    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                // Escaped quote inside quoted field
                chars.next();
                field.push('"');
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == sep && !in_quotes {
            fields.push(std::mem::take(&mut field));
        } else {
            field.push(c);
        }
    }
    fields.push(field);
    fields
}
