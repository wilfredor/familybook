//! SQLite persistence for the haplogroup determination feature.
//!
//! Two tables (created by migration v13):
//!
//! * `haplogroup_db` — flat pre-order mutation tree loaded from snipsa JSON files.
//! * `haplogroup_scores` — computed top-N scores cached per person.

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::dna::haplogroup::{HapMutation, HapScore};

// ─── Counts / status ──────────────────────────────────────────────────────────

/// Number of mutations stored in the database for each type.
#[derive(Debug, Clone, Default)]
pub struct HaplogroupDbStats {
    pub y_count: u64,
    pub mt_count: u64,
}

pub fn get_haplo_db_stats(conn: &Connection) -> Result<HaplogroupDbStats> {
    let y_count: u64 = conn
        .query_row(
            "SELECT COUNT(*) FROM haplogroup_db WHERE type='Y'",
            [],
            |r| r.get(0),
        )
        .optional()
        .context("count Y mutations")?
        .unwrap_or(0);
    let mt_count: u64 = conn
        .query_row(
            "SELECT COUNT(*) FROM haplogroup_db WHERE type='MT'",
            [],
            |r| r.get(0),
        )
        .optional()
        .context("count MT mutations")?
        .unwrap_or(0);
    Ok(HaplogroupDbStats { y_count, mt_count })
}

// ─── Import ───────────────────────────────────────────────────────────────────

/// Replace all Y-DNA mutations in the database with `mutations`.
///
/// Uses a single transaction for performance; a partial failure rolls back
/// completely so the table is never left half-populated.
pub fn replace_y_db(conn: &mut Connection, mutations: &[HapMutation]) -> Result<usize> {
    replace_db(conn, "Y", mutations)
}

/// Replace all mtDNA mutations in the database with `mutations`.
pub fn replace_mt_db(conn: &mut Connection, mutations: &[HapMutation]) -> Result<usize> {
    replace_db(conn, "MT", mutations)
}

fn replace_db(conn: &mut Connection, db_type: &str, mutations: &[HapMutation]) -> Result<usize> {
    let tx = conn
        .transaction()
        .context("open transaction for haplogroup_db import")?;

    tx.execute("DELETE FROM haplogroup_db WHERE type=?1", params![db_type])
        .context("delete old haplogroup_db rows")?;

    let mut stmt = tx.prepare(
        "INSERT INTO haplogroup_db
            (type, name, depth, raw_muts, derived, pos_b36, pos_b37, pos_b38,
             mt_pos, ancestral, back_mut)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
    )?;

    for m in mutations {
        stmt.execute(params![
            db_type,
            m.name,
            m.depth,
            m.raw,
            m.derived,
            m.pos_b36,
            m.pos_b37,
            m.pos_b38,
            m.mt_pos,
            m.ancestral,
            m.back_mutation,
        ])
        .context("insert haplogroup_db row")?;
    }

    let n = mutations.len();
    drop(stmt);
    tx.commit().context("commit haplogroup_db import")?;
    Ok(n)
}

// ─── Load ─────────────────────────────────────────────────────────────────────

/// Load all Y-DNA mutations in tree order.
pub fn load_y_db(conn: &Connection) -> Result<Vec<HapMutation>> {
    load_db(conn, "Y")
}

/// Load all mtDNA mutations in tree order.
pub fn load_mt_db(conn: &Connection) -> Result<Vec<HapMutation>> {
    load_db(conn, "MT")
}

fn load_db(conn: &Connection, db_type: &str) -> Result<Vec<HapMutation>> {
    let mut stmt = conn.prepare(
        "SELECT name, depth, raw_muts, derived, pos_b36, pos_b37, pos_b38,
                mt_pos, ancestral, back_mut
         FROM haplogroup_db
         WHERE type=?1
         ORDER BY id",
    )?;

    let rows = stmt
        .query_map(params![db_type], |r| {
            Ok(HapMutation {
                name: r.get(0)?,
                depth: r.get::<_, u32>(1)?,
                raw: r.get(2)?,
                derived: r.get(3)?,
                pos_b36: r.get(4)?,
                pos_b37: r.get(5)?,
                pos_b38: r.get(6)?,
                mt_pos: r.get(7)?,
                ancestral: r.get(8)?,
                back_mutation: r.get::<_, u8>(9)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()
        .context("load haplogroup_db rows")?;

    Ok(rows)
}

// ─── Scores ───────────────────────────────────────────────────────────────────

/// Persist computed haplogroup scores for a person, replacing any previous ones.
///
/// `scores` should be sorted best-first; `rank` is assigned 1-based.
pub fn save_haplo_scores(
    conn: &mut Connection,
    person_id: &str,
    haplo_type: &str, // "Y" or "MT"
    scores: &[HapScore],
) -> Result<()> {
    let tx = conn
        .transaction()
        .context("open transaction for haplogroup_scores")?;

    tx.execute(
        "DELETE FROM haplogroup_scores WHERE person_id=?1 AND type=?2",
        params![person_id, haplo_type],
    )
    .context("delete old haplogroup_scores")?;

    for (i, s) in scores.iter().enumerate() {
        let path_json = serde_json::to_string(&s.path).unwrap_or_else(|_| "[]".to_string());
        tx.execute(
            "INSERT INTO haplogroup_scores
                (person_id, type, rank, name, score, pos_count, neg_count,
                 tot_count, extras_count, path_json, computed_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,datetime('now'))",
            params![
                person_id,
                haplo_type,
                (i + 1) as i64,
                s.name,
                s.score,
                s.pos,
                s.neg,
                s.tot,
                s.extras,
                path_json,
            ],
        )
        .context("insert haplogroup_scores row")?;
    }

    tx.commit().context("commit haplogroup_scores")?;
    Ok(())
}

/// Load cached haplogroup scores for a person (sorted by rank).
pub fn load_haplo_scores(
    conn: &Connection,
    person_id: &str,
    haplo_type: &str,
) -> Result<Vec<HapScore>> {
    let mut stmt = conn.prepare(
        "SELECT name, score, pos_count, neg_count, tot_count, extras_count, path_json
         FROM haplogroup_scores
         WHERE person_id=?1 AND type=?2
         ORDER BY rank",
    )?;

    let rows = stmt
        .query_map(params![person_id, haplo_type], |r| {
            let name: String = r.get(0)?;
            let score: f64 = r.get(1)?;
            let pos: u32 = r.get(2)?;
            let neg: u32 = r.get(3)?;
            let tot: u32 = r.get(4)?;
            let extras: u32 = r.get(5)?;
            let path_json: String = r.get(6)?;
            Ok((name, score, pos, neg, tot, extras, path_json))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()
        .context("load haplogroup_scores")?;

    let mut out = Vec::with_capacity(rows.len());
    for (name, score, pos, neg, tot, extras, path_json) in rows {
        let path: Vec<String> = serde_json::from_str(&path_json).unwrap_or_default();
        out.push(HapScore {
            name,
            score,
            pos,
            neg,
            tot,
            extras,
            path,
        });
    }
    Ok(out)
}

/// Delete all computed scores for a person (called before re-running).
pub fn clear_haplo_scores(conn: &Connection, person_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM haplogroup_scores WHERE person_id=?1",
        params![person_id],
    )
    .context("clear haplogroup_scores")?;
    Ok(())
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::dna::haplogroup::{HapMutation, HapScore};

    fn open_test_db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        db::ensure_schema(&mut conn).unwrap();
        conn
    }

    fn make_mut(name: &str, depth: u32) -> HapMutation {
        HapMutation {
            name: name.to_string(),
            depth,
            raw: name.to_string(),
            derived: "G".to_string(),
            pos_b36: None,
            pos_b37: Some(1000 + depth as i64),
            pos_b38: None,
            mt_pos: None,
            ancestral: None,
            back_mutation: 0,
        }
    }

    #[test]
    fn replace_and_load_y_db() {
        let mut conn = open_test_db();
        let muts = vec![make_mut("A", 0), make_mut("B", 1), make_mut("C", 2)];
        let n = replace_y_db(&mut conn, &muts).unwrap();
        assert_eq!(n, 3);
        let loaded = load_y_db(&conn).unwrap();
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[1].name, "B");
    }

    #[test]
    fn replace_y_db_overwrites_previous() {
        let mut conn = open_test_db();
        replace_y_db(&mut conn, &[make_mut("old", 0)]).unwrap();
        replace_y_db(&mut conn, &[make_mut("new1", 0), make_mut("new2", 1)]).unwrap();
        let loaded = load_y_db(&conn).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].name, "new1");
    }

    #[test]
    fn save_and_load_scores() {
        let mut conn = open_test_db();

        // Need a real person in the DB to satisfy FK
        conn.execute(
            "INSERT INTO persons (person_id, name, gender, lifespan,
                birth_date, birth_place, death_date, death_place,
                raw_json, updated_at)
             VALUES ('p1','Test Person','M',NULL,NULL,NULL,NULL,NULL,'{}',datetime('now'))",
            [],
        )
        .unwrap();

        let scores = vec![
            HapScore {
                name: "R-M269".to_string(),
                score: 95.0,
                pos: 10,
                neg: 0,
                tot: 10,
                extras: 0,
                path: vec!["A".to_string(), "R".to_string(), "R-M269".to_string()],
            },
            HapScore {
                name: "R-L51".to_string(),
                score: 80.0,
                pos: 8,
                neg: 1,
                tot: 9,
                extras: 1,
                path: vec!["A".to_string(), "R".to_string()],
            },
        ];
        save_haplo_scores(&mut conn, "p1", "Y", &scores).unwrap();

        let loaded = load_haplo_scores(&conn, "p1", "Y").unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].name, "R-M269");
        assert!((loaded[0].score - 95.0).abs() < 0.01);
        assert_eq!(loaded[0].path.len(), 3);
    }

    #[test]
    fn stats_counts_by_type() {
        let mut conn = open_test_db();
        replace_y_db(&mut conn, &[make_mut("A", 0), make_mut("B", 1)]).unwrap();
        replace_mt_db(&mut conn, &[make_mut("H", 0)]).unwrap();
        let stats = get_haplo_db_stats(&conn).unwrap();
        assert_eq!(stats.y_count, 2);
        assert_eq!(stats.mt_count, 1);
    }

    #[test]
    fn clear_scores_removes_person_entries() {
        let mut conn = open_test_db();
        conn.execute(
            "INSERT INTO persons (person_id, name, gender, lifespan,
                birth_date, birth_place, death_date, death_place,
                raw_json, updated_at)
             VALUES ('p2','Test Person 2','F',NULL,NULL,NULL,NULL,NULL,'{}',datetime('now'))",
            [],
        )
        .unwrap();
        let scores = vec![HapScore {
            name: "H1".to_string(),
            score: 90.0,
            pos: 5,
            neg: 0,
            tot: 5,
            extras: 0,
            path: vec![],
        }];
        save_haplo_scores(&mut conn, "p2", "MT", &scores).unwrap();
        clear_haplo_scores(&conn, "p2").unwrap();
        let loaded = load_haplo_scores(&conn, "p2", "MT").unwrap();
        assert!(loaded.is_empty());
    }
}
