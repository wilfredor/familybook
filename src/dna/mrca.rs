//! Motor de Hipótesis de Ancestro Común (MRCA) — Fase 6.
//!
//! Genera hipótesis de Most Recent Common Ancestor rankeadas por fuerza de evidencia.
//!
//! ## Algoritmo
//! 1. Recupera todos los matches aceptados del caso (via `dna_match_links` + `case_matches`).
//! 2. Para cada match aceptado, obtiene la persona del árbol vinculada.
//! 3. Propaga hacia ancestros: para cada persona vinculada, sube N generaciones.
//! 4. Agrupa ancestros comunes que aparecen en múltiples matches convergentes.
//! 5. Puntúa cada candidato MRCA con un score compuesto.
//! 6. Devuelve los candidatos como `MrcaHypothesis` ordenados por score desc.

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::db::events::utc_now;

// ── Tipos públicos ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub label: String,
    pub kind: EvidenceKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EvidenceKind {
    /// Supports the hypothesis.
    For,
    /// Contradicts the hypothesis.
    Against,
    /// Missing data that would help confirm or refute.
    Missing,
}

/// A ranked hypothesis for the Most Recent Common Ancestor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MrcaHypothesis {
    pub id: i64,
    pub case_id: i64,
    /// Person from the tree proposed as MRCA.
    pub candidate_person_id: String,
    pub candidate_name: String,
    pub candidate_birth_year: Option<i32>,
    pub candidate_birth_place: Option<String>,
    /// Composite score 0–100 (higher = stronger).
    pub rank_score: f32,
    /// Number of matches that converge on this candidate.
    pub converging_matches: usize,
    pub evidence_for: Vec<EvidenceItem>,
    pub evidence_against: Vec<EvidenceItem>,
    pub evidence_missing: Vec<EvidenceItem>,
    /// "active" | "validated" | "discarded"
    pub status: String,
    pub created_at: String,
}

// ── Generación de hipótesis ───────────────────────────────────────────────────

/// Generate ranked MRCA hypotheses for the given case.
///
/// Reads accepted links (`dna_match_links` status='accepted') for all matches
/// that belong to `case_id`, walks the ancestry tree up to `max_generations`
/// generations, and groups candidates by convergence.
pub fn generate_hypotheses(
    case_id: i64,
    kit_person_id: &str,
    conn: &Connection,
) -> Result<Vec<MrcaHypothesis>> {
    const MAX_GENERATIONS: u8 = 5;

    // ── 1. Accepted links for case matches ────────────────────────────────────
    let linked: Vec<(String, String, f64)> = {
        let mut stmt = conn.prepare(
            "SELECT cm.match_name, l.candidate_person_id, COALESCE(m.total_cm, 0.0)
             FROM case_matches cm
             JOIN dna_match_links l
               ON l.person_id = ?1 AND l.match_name = cm.match_name AND l.status = 'accepted'
             JOIN dna_matches m
               ON m.person_id = ?1 AND m.match_name = cm.match_name
             WHERE cm.case_id = ?2",
        )?;
        stmt.query_map(params![kit_person_id, case_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .filter_map(|r| r.ok())
        .collect()
    };

    if linked.is_empty() {
        return Ok(Vec::new());
    }

    // ── 2. Walk ancestry for each linked person ───────────────────────────────
    // candidate_person_id → Vec<(match_name, total_cm, generations_up)>
    let mut candidate_evidence: HashMap<String, Vec<(String, f64, u8)>> = HashMap::new();

    for (match_name, linked_person_id, total_cm) in &linked {
        let ancestors = walk_ancestors(linked_person_id, MAX_GENERATIONS, conn).unwrap_or_default();
        // Include the person themselves at generation 0
        candidate_evidence
            .entry(linked_person_id.clone())
            .or_default()
            .push((match_name.clone(), *total_cm, 0));
        for (ancestor_id, depth) in ancestors {
            candidate_evidence.entry(ancestor_id).or_default().push((
                match_name.clone(),
                *total_cm,
                depth,
            ));
        }
    }

    // ── 3. Require convergence (≥ 2 distinct matches) ────────────────────────
    let candidates: Vec<(String, Vec<(String, f64, u8)>)> = candidate_evidence
        .into_iter()
        .filter(|(_, evidence)| {
            let distinct_matches: std::collections::HashSet<&str> =
                evidence.iter().map(|(m, _, _)| m.as_str()).collect();
            distinct_matches.len() >= 2
        })
        .collect();

    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    // ── 4. Load person metadata for each candidate ───────────────────────────
    let mut hypotheses: Vec<MrcaHypothesis> = Vec::new();

    for (candidate_id, evidence) in &candidates {
        let person_info: Option<(String, Option<i32>, Option<String>)> = conn
            .query_row(
                "SELECT COALESCE(given_names || ' ' || surnames, name, person_id),
                        CAST(substr(birth_date, 1, 4) AS INTEGER),
                        birth_place
                 FROM persons WHERE person_id = ?1",
                params![candidate_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok();

        let (candidate_name, birth_year, birth_place) = person_info
            .map(|(n, y, p)| (n, y, p))
            .unwrap_or_else(|| (candidate_id.clone(), None, None));

        let converging_matches: std::collections::HashSet<&str> =
            evidence.iter().map(|(m, _, _)| m.as_str()).collect();
        let n_matches = converging_matches.len();

        // ── 5. Score ──────────────────────────────────────────────────────────
        // Components:
        //   +30  per converging match (capped at 60)
        //   +10  if birth_year is plausible (> 1750)
        //   +10  if birth_place is non-empty
        //   -20  for each generation of distance above 2 (more distant = less likely)
        let avg_gen: f32 =
            evidence.iter().map(|(_, _, g)| *g as f32).sum::<f32>() / evidence.len() as f32;
        let gen_penalty = ((avg_gen - 2.0).max(0.0) * 20.0).min(40.0);
        let match_score = (n_matches as f32 * 30.0).min(60.0);
        let birth_bonus = if birth_year.map(|y| y > 1750).unwrap_or(false) {
            10.0
        } else {
            0.0
        };
        let place_bonus = if birth_place
            .as_deref()
            .map(|p| !p.is_empty())
            .unwrap_or(false)
        {
            10.0
        } else {
            0.0
        };
        let score = (match_score + birth_bonus + place_bonus - gen_penalty).clamp(0.0, 100.0);

        // ── 6. Evidence items ─────────────────────────────────────────────────
        let mut ev_for: Vec<EvidenceItem> = Vec::new();
        let mut ev_against: Vec<EvidenceItem> = Vec::new();
        let mut ev_missing: Vec<EvidenceItem> = Vec::new();

        ev_for.push(EvidenceItem {
            label: format!(
                "{} match{} convergen en este candidato",
                n_matches,
                if n_matches == 1 { "" } else { "es" }
            ),
            kind: EvidenceKind::For,
        });

        if let Some(y) = birth_year {
            if y > 1750 {
                ev_for.push(EvidenceItem {
                    label: format!("Año de nacimiento plausible: {y}"),
                    kind: EvidenceKind::For,
                });
            } else {
                ev_against.push(EvidenceItem {
                    label: format!("Año de nacimiento inusualmente antiguo: {y}"),
                    kind: EvidenceKind::Against,
                });
            }
        } else {
            ev_missing.push(EvidenceItem {
                label: "Fecha de nacimiento desconocida".to_string(),
                kind: EvidenceKind::Missing,
            });
        }

        if birth_place.as_deref().map(|p| p.is_empty()).unwrap_or(true) {
            ev_missing.push(EvidenceItem {
                label: "Lugar de nacimiento desconocido".to_string(),
                kind: EvidenceKind::Missing,
            });
        }

        if avg_gen > 4.0 {
            ev_against.push(EvidenceItem {
                label: format!(
                    "Distancia generacional promedio elevada: {:.1} generaciones",
                    avg_gen
                ),
                kind: EvidenceKind::Against,
            });
        }

        // Check if any match has a cluster with an assigned branch
        let cluster_branches: Vec<String> = {
            let match_names_list: Vec<&str> = converging_matches.iter().copied().collect();
            let placeholders: String = match_names_list
                .iter()
                .enumerate()
                .map(|(i, _)| format!("?{}", i + 2))
                .collect::<Vec<_>>()
                .join(", ");
            if !placeholders.is_empty() {
                let sql = format!(
                    "SELECT DISTINCT cluster_branch FROM dna_matches
                     WHERE person_id = ?1 AND match_name IN ({placeholders})
                       AND cluster_branch IS NOT NULL AND cluster_branch != ''"
                );
                let mut stmt = conn.prepare(&sql)?;
                let mut all_params: Vec<Box<dyn rusqlite::types::ToSql>> =
                    vec![Box::new(kit_person_id.to_string())];
                for name in &match_names_list {
                    all_params.push(Box::new(name.to_string()));
                }
                stmt.query_map(
                    rusqlite::params_from_iter(all_params.iter().map(|p| p.as_ref())),
                    |r| r.get(0),
                )?
                .filter_map(|r| r.ok())
                .collect()
            } else {
                Vec::new()
            }
        };

        if !cluster_branches.is_empty() {
            ev_for.push(EvidenceItem {
                label: format!("Clúster con rama asignada: {}", cluster_branches.join(", ")),
                kind: EvidenceKind::For,
            });
        } else {
            ev_missing.push(EvidenceItem {
                label: "Sin rama de clúster asignada".to_string(),
                kind: EvidenceKind::Missing,
            });
        }

        hypotheses.push(MrcaHypothesis {
            id: 0,
            case_id,
            candidate_person_id: candidate_id.clone(),
            candidate_name,
            candidate_birth_year: birth_year,
            candidate_birth_place: birth_place,
            rank_score: score,
            converging_matches: n_matches,
            evidence_for: ev_for,
            evidence_against: ev_against,
            evidence_missing: ev_missing,
            status: "active".to_string(),
            created_at: String::new(),
        });
    }

    hypotheses.sort_by(|a, b| b.rank_score.partial_cmp(&a.rank_score).unwrap());
    Ok(hypotheses)
}

// ── Navegación de árbol ───────────────────────────────────────────────────────

/// Returns (ancestor_person_id, generation) for up to `max_gen` generations.
fn walk_ancestors(person_id: &str, max_gen: u8, conn: &Connection) -> Result<Vec<(String, u8)>> {
    let mut result: Vec<(String, u8)> = Vec::new();
    let mut queue: Vec<(String, u8)> = vec![(person_id.to_string(), 0)];

    while let Some((pid, depth)) = queue.pop() {
        if depth >= max_gen {
            continue;
        }
        // Parents: relationships where this person is "child" (type = 'parent-child' or 'biological')
        let parents: Vec<String> = {
            let mut stmt = conn.prepare(
                "SELECT CASE WHEN person1_id = ?1 THEN person2_id ELSE person1_id END AS parent_id
                 FROM relationships
                 WHERE (person1_id = ?1 OR person2_id = ?1)
                   AND relationship_type IN ('parent', 'biological', 'parent-child')
                   AND (
                     (relationship_type = 'parent-child' AND person2_id = ?1)
                     OR relationship_type IN ('parent', 'biological')
                   )
                 LIMIT 2",
            )?;
            stmt.query_map(params![pid], |r| r.get(0))?
                .filter_map(|r| r.ok())
                .collect()
        };

        // Fallback: look for any parent-like relationship
        let parents = if parents.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT CASE WHEN person1_id = ?1 THEN person2_id ELSE person1_id END
                 FROM relationships
                 WHERE (person1_id = ?1 OR person2_id = ?1)
                   AND relationship_type LIKE '%parent%'
                 LIMIT 2",
            )?;
            stmt.query_map(params![pid], |r| r.get::<_, String>(0))?
                .filter_map(|r| r.ok())
                .collect::<Vec<_>>()
        } else {
            parents
        };

        for parent_id in parents {
            let next_depth = depth + 1;
            result.push((parent_id.clone(), next_depth));
            queue.push((parent_id, next_depth));
        }
    }

    Ok(result)
}

// ── Persistencia ─────────────────────────────────────────────────────────────

/// Persist hypotheses that don't already exist (INSERT OR IGNORE).
pub fn save_hypotheses(
    case_id: i64,
    hypotheses: &[MrcaHypothesis],
    conn: &Connection,
) -> Result<()> {
    let now = utc_now();
    for h in hypotheses {
        let ev_for = serde_json::to_string(&h.evidence_for).unwrap_or_default();
        let ev_against = serde_json::to_string(&h.evidence_against).unwrap_or_default();
        let ev_missing = serde_json::to_string(&h.evidence_missing).unwrap_or_default();
        conn.execute(
            "INSERT OR IGNORE INTO mrca_hypotheses
             (case_id, candidate_person_id, rank_score, converging_matches,
              evidence_for, evidence_against, evidence_missing, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'active', ?8)",
            params![
                case_id,
                h.candidate_person_id,
                h.rank_score,
                h.converging_matches as i64,
                ev_for,
                ev_against,
                ev_missing,
                now,
            ],
        )?;
    }
    Ok(())
}

/// Load all hypotheses for a case, merging DB metadata with live evidence.
pub fn load_hypotheses(case_id: i64, conn: &Connection) -> Result<Vec<MrcaHypothesis>> {
    let mut stmt = conn.prepare(
        "SELECT h.id, h.candidate_person_id,
                COALESCE(p.given_names || ' ' || p.surnames, p.name, h.candidate_person_id),
                CAST(substr(p.birth_date, 1, 4) AS INTEGER),
                p.birth_place,
                h.rank_score, h.converging_matches,
                h.evidence_for, h.evidence_against, h.evidence_missing,
                h.status, h.created_at
         FROM mrca_hypotheses h
         LEFT JOIN persons p ON p.person_id = h.candidate_person_id
         WHERE h.case_id = ?1
         ORDER BY h.rank_score DESC",
    )?;

    let rows = stmt
        .query_map(params![case_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i32>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, f32>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, String>(11)?,
            ))
        })?
        .filter_map(|r| r.ok())
        .map(
            |(
                id,
                cand_id,
                cand_name,
                birth_year,
                birth_place,
                score,
                n_matches,
                ev_for_s,
                ev_against_s,
                ev_missing_s,
                status,
                created,
            )| {
                let ev_for: Vec<EvidenceItem> = serde_json::from_str(&ev_for_s).unwrap_or_default();
                let ev_against: Vec<EvidenceItem> =
                    serde_json::from_str(&ev_against_s).unwrap_or_default();
                let ev_missing: Vec<EvidenceItem> =
                    serde_json::from_str(&ev_missing_s).unwrap_or_default();
                MrcaHypothesis {
                    id,
                    case_id,
                    candidate_person_id: cand_id,
                    candidate_name: cand_name,
                    candidate_birth_year: birth_year,
                    candidate_birth_place: birth_place,
                    rank_score: score,
                    converging_matches: n_matches as usize,
                    evidence_for: ev_for,
                    evidence_against: ev_against,
                    evidence_missing: ev_missing,
                    status,
                    created_at: created,
                }
            },
        )
        .collect();

    Ok(rows)
}

/// Update the status of a hypothesis.
pub fn set_hypothesis_status(id: i64, status: &str, conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE mrca_hypotheses SET status = ?1 WHERE id = ?2",
        params![status, id],
    )
    .context("set_hypothesis_status")?;
    Ok(())
}

/// Delete all hypotheses for a case (used before regenerating).
pub fn clear_hypotheses(case_id: i64, conn: &Connection) -> Result<()> {
    conn.execute(
        "DELETE FROM mrca_hypotheses WHERE case_id = ?1",
        params![case_id],
    )?;
    Ok(())
}
