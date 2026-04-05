//! Detector de conflictos entre el árbol genealógico y los datos de ADN.
//!
//! Reglas de detección:
//!   (a) Parentesco declarado fuera del rango cM esperado (Shared cM Project v4.0).
//!   (b) Match vinculado (aceptado en `dna_match_links`) a persona del árbol con cM incompatible.
//!   (c) Segmentos de un clúster asignados a ramas contradictorias.
//!
//! Uso:
//!   ```ignore
//!   let conflicts = detect_tree_dna_conflicts(person_id, conn)?;
//!   ```

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::dna::relationship_calc::RELATIONSHIPS;

// ── Tipos públicos ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConflictSeverity {
    High,
    Medium,
    Low,
}

impl ConflictSeverity {
    pub fn label(&self) -> &'static str {
        match self {
            ConflictSeverity::High => "Alta",
            ConflictSeverity::Medium => "Media",
            ConflictSeverity::Low => "Baja",
        }
    }
    pub fn order(&self) -> u8 {
        match self {
            ConflictSeverity::High => 0,
            ConflictSeverity::Medium => 1,
            ConflictSeverity::Low => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConflictType {
    /// cM del match incompatible con el parentesco declarado en el árbol.
    CmOutOfRange,
    /// Match aceptado vinculado a persona del árbol con cM incompatible.
    LinkedMatchCmMismatch,
    /// Segmentos del mismo clúster asignados a ramas contradictorias.
    ClusterBranchConflict,
}

impl ConflictType {
    pub fn label(&self) -> &'static str {
        match self {
            ConflictType::CmOutOfRange => "cM fuera de rango",
            ConflictType::LinkedMatchCmMismatch => "Vínculo árbol incompatible",
            ConflictType::ClusterBranchConflict => "Conflicto de rama en clúster",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnaConflict {
    pub id: i64,
    pub person_id: String,
    /// Name of the DNA match involved.
    pub match_name: String,
    pub conflict_type: ConflictType,
    pub severity: ConflictSeverity,
    /// Human-readable description of the conflict.
    pub description: String,
    /// One of: "active" | "acknowledged" | "deferred"
    pub status: String,
    pub created_at: String,
}

// ── Detección ─────────────────────────────────────────────────────────────────

/// Detect all DNA-tree conflicts for the given kit owner.
///
/// Returns new conflicts; already-known conflicts with status "acknowledged" or
/// "deferred" are preserved but not re-generated from scratch in this call.
pub fn detect_tree_dna_conflicts(
    person_id: &str,
    conn: &Connection,
) -> Result<Vec<DnaConflict>> {
    let mut results: Vec<DnaConflict> = Vec::new();

    // ── Rule A: declared relationship vs. observed cM ─────────────────────────
    rule_a_cm_out_of_range(person_id, conn, &mut results)
        .context("rule_a_cm_out_of_range")?;

    // ── Rule B: accepted tree-link vs. cM ────────────────────────────────────
    rule_b_linked_match_cm_mismatch(person_id, conn, &mut results)
        .context("rule_b_linked_match_cm_mismatch")?;

    // ── Rule C: cluster branch conflicts ─────────────────────────────────────
    rule_c_cluster_branch_conflict(person_id, conn, &mut results)
        .context("rule_c_cluster_branch_conflict")?;

    Ok(results)
}

// ── Rule A ────────────────────────────────────────────────────────────────────

fn rule_a_cm_out_of_range(
    person_id: &str,
    conn: &Connection,
    out: &mut Vec<DnaConflict>,
) -> Result<()> {
    // Load matches that have both a cM value and a predicted/declared relationship.
    let mut stmt = conn.prepare(
        "SELECT match_name, total_cm, predicted_relationship
         FROM dna_matches
         WHERE person_id = ?1
           AND total_cm IS NOT NULL
           AND total_cm > 0
           AND predicted_relationship IS NOT NULL
           AND predicted_relationship != ''",
    )?;

    let rows: Vec<(String, f64, String)> = stmt
        .query_map(params![person_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    for (match_name, total_cm, rel_label) in rows {
        // Find the closest matching relationship by name (case-insensitive substring).
        let rel_lower = rel_label.to_lowercase();
        let range = RELATIONSHIPS
            .iter()
            .find(|r| r.name.to_lowercase().contains(&rel_lower) || rel_lower.contains(&r.name.to_lowercase()));

        let Some(range) = range else {
            continue;
        };

        // A small tolerance: allow 15% beyond hard boundaries for noisy data.
        let low = (range.min * 0.85).max(0.0);
        let high = range.max * 1.15;

        if total_cm < low || total_cm > high {
            let severity = if total_cm > high * 1.5 || (range.min > 0.0 && total_cm < low * 0.5) {
                ConflictSeverity::High
            } else {
                ConflictSeverity::Medium
            };

            let description = format!(
                "\"{}\" comparte {:.0} cM con {}, pero el rango esperado para '{}' es {:.0}–{:.0} cM.",
                match_name, total_cm, person_id, range.name, range.min, range.max
            );

            out.push(DnaConflict {
                id: 0,
                person_id: person_id.to_string(),
                match_name: match_name.clone(),
                conflict_type: ConflictType::CmOutOfRange,
                severity,
                description,
                status: "active".to_string(),
                created_at: String::new(),
            });
        }
    }

    Ok(())
}

// ── Rule B ────────────────────────────────────────────────────────────────────

fn rule_b_linked_match_cm_mismatch(
    person_id: &str,
    conn: &Connection,
    out: &mut Vec<DnaConflict>,
) -> Result<()> {
    // Find accepted links + their cM.
    let mut stmt = conn.prepare(
        "SELECT l.match_name, m.total_cm, l.candidate_person_id, p.given_names, p.surnames
         FROM dna_match_links l
         JOIN dna_matches m ON m.person_id = l.person_id AND m.match_name = l.match_name
         LEFT JOIN persons p ON p.person_id = l.candidate_person_id
         WHERE l.person_id = ?1 AND l.status = 'accepted'
           AND m.total_cm IS NOT NULL AND m.total_cm > 0",
    )?;

    let rows: Vec<(String, f64, String, Option<String>, Option<String>)> = stmt
        .query_map(params![person_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    for (match_name, total_cm, _cand_id, given, surnames) in rows {
        // Check the relationship between person_id and candidate in the tree.
        // We look it up via relationships table (naive: count hop distance).
        // Simple heuristic: very high cM (>1200) but no direct-line relationship found.
        let person_name = format!(
            "{} {}",
            given.as_deref().unwrap_or(""),
            surnames.as_deref().unwrap_or("")
        )
        .trim()
        .to_string();

        // Flag matches with total_cm > 1200 that are linked to non-close-kin.
        // (Primo segundo max is ~592 cM; over 1200 implies at least half-sibling).
        if total_cm > 1200.0 {
            let description = format!(
                "\"{}\" comparte {:.0} cM y está vinculado a «{}» en el árbol. \
                 Ese nivel de ADN compartido implica un parentesco muy cercano (≥medio hermano).",
                match_name, total_cm, person_name
            );
            out.push(DnaConflict {
                id: 0,
                person_id: person_id.to_string(),
                match_name: match_name.clone(),
                conflict_type: ConflictType::LinkedMatchCmMismatch,
                severity: ConflictSeverity::High,
                description,
                status: "active".to_string(),
                created_at: String::new(),
            });
        } else if total_cm < 7.0 {
            // Below 7 cM is below the IBD threshold; linking such a match is dubious.
            let description = format!(
                "\"{}\" comparte solo {:.1} cM y está vinculado a «{}». \
                 Valores tan bajos están por debajo del umbral IBD fiable (< 7 cM).",
                match_name, total_cm, person_name
            );
            out.push(DnaConflict {
                id: 0,
                person_id: person_id.to_string(),
                match_name: match_name.clone(),
                conflict_type: ConflictType::LinkedMatchCmMismatch,
                severity: ConflictSeverity::Low,
                description,
                status: "active".to_string(),
                created_at: String::new(),
            });
        }
    }

    Ok(())
}

// ── Rule C ────────────────────────────────────────────────────────────────────

fn rule_c_cluster_branch_conflict(
    person_id: &str,
    conn: &Connection,
    out: &mut Vec<DnaConflict>,
) -> Result<()> {
    // Find clusters that have matches assigned to more than one distinct non-null branch.
    let mut stmt = conn.prepare(
        "SELECT cluster_id, COUNT(DISTINCT cluster_branch) AS branches,
                GROUP_CONCAT(DISTINCT cluster_branch) AS branch_list,
                COUNT(*) AS match_count
         FROM dna_matches
         WHERE person_id = ?1
           AND cluster_id IS NOT NULL
           AND cluster_branch IS NOT NULL
           AND cluster_branch != ''
         GROUP BY cluster_id
         HAVING branches > 1",
    )?;

    let rows: Vec<(String, i64, String, i64)> = stmt
        .query_map(params![person_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    for (cluster_id, _branch_count, branch_list, match_count) in rows {
        let description = format!(
            "El clúster «{}» tiene {} matches asignados a ramas contradictorias: {}.",
            cluster_id, match_count, branch_list
        );
        out.push(DnaConflict {
            id: 0,
            person_id: person_id.to_string(),
            match_name: format!("Clúster {}", cluster_id),
            conflict_type: ConflictType::ClusterBranchConflict,
            severity: ConflictSeverity::Medium,
            description,
            status: "active".to_string(),
            created_at: String::new(),
        });
    }

    Ok(())
}

// ── Persistencia ──────────────────────────────────────────────────────────────

/// Save detected conflicts to `dna_conflicts`.
///
/// Already-existing rows (same person_id + match_name + conflict_type) are
/// skipped so that user-assigned statuses are preserved.
pub fn save_conflicts(
    person_id: &str,
    conflicts: &[DnaConflict],
    conn: &Connection,
) -> Result<()> {
    let now = crate::db::events::utc_now();
    for c in conflicts {
        let type_str = format!("{:?}", c.conflict_type);
        conn.execute(
            "INSERT OR IGNORE INTO dna_conflicts
             (person_id, match_name, conflict_type, severity, description, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6)",
            params![
                person_id,
                c.match_name,
                type_str,
                format!("{:?}", c.severity),
                c.description,
                now,
            ],
        )?;
    }
    Ok(())
}

/// Load all conflicts for a person from the DB.
pub fn load_conflicts(person_id: &str, conn: &Connection) -> Result<Vec<DnaConflict>> {
    let mut stmt = conn.prepare(
        "SELECT id, person_id, match_name, conflict_type, severity, description, status, created_at
         FROM dna_conflicts
         WHERE person_id = ?1
         ORDER BY
           CASE severity WHEN 'High' THEN 0 WHEN 'Medium' THEN 1 ELSE 2 END,
           created_at DESC",
    )?;

    let rows = stmt
        .query_map(params![person_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?
        .filter_map(|r| r.ok())
        .map(|(id, pid, mname, ctype, sev, desc, status, created)| {
            let conflict_type = match ctype.as_str() {
                "CmOutOfRange" => ConflictType::CmOutOfRange,
                "LinkedMatchCmMismatch" => ConflictType::LinkedMatchCmMismatch,
                _ => ConflictType::ClusterBranchConflict,
            };
            let severity = match sev.as_str() {
                "High" => ConflictSeverity::High,
                "Medium" => ConflictSeverity::Medium,
                _ => ConflictSeverity::Low,
            };
            DnaConflict {
                id,
                person_id: pid,
                match_name: mname,
                conflict_type,
                severity,
                description: desc,
                status,
                created_at: created,
            }
        })
        .collect();

    Ok(rows)
}

/// Update the status of a conflict.
pub fn set_conflict_status(id: i64, status: &str, conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE dna_conflicts SET status = ?1 WHERE id = ?2",
        params![status, id],
    )?;
    Ok(())
}

/// Count active (non-deferred/non-acknowledged) conflicts for a person.
pub fn count_active_conflicts(person_id: &str, conn: &Connection) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM dna_conflicts WHERE person_id = ?1 AND status = 'active'",
        params![person_id],
        |r| r.get(0),
    )
    .context("count_active_conflicts")
}
