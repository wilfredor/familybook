use anyhow::Result;
use tempfile::tempdir;

use familybook::db;
use familybook::db::dna::{
    DnaRawSnpInput, DnaSegmentInput, DnaTraitEntry, get_dna_painter, get_dna_traits,
    get_raw_snps_filtered, get_snp_chromosome_counts, get_snp_genome_stats,
    get_snps_for_chromosome, replace_dna_raw_snps, upsert_dna_segments, upsert_dna_trait,
};

fn setup_db() -> Result<(tempfile::TempDir, rusqlite::Connection)> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    Ok((temp, conn))
}

fn insert_person(conn: &rusqlite::Connection, person_id: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO persons(person_id, name, gender, lifespan, birth_date, birth_place,
                             death_date, death_place, raw_json, updated_at)
         VALUES (?1, ?1, NULL, NULL, NULL, NULL, NULL, NULL, '{}', '2024-01-01T00:00:00')",
        rusqlite::params![person_id],
    )?;
    Ok(())
}

fn seed_snps(conn: &rusqlite::Connection, person_id: &str) -> Result<()> {
    // chr1: AA (hom), AT (het), A- (missing); chr2: GG (hom), CT (het)
    let snps = vec![
        DnaRawSnpInput {
            rsid: "rs1".into(),
            chromosome: "1".into(),
            position: 100,
            genotype: "AA".into(),
        },
        DnaRawSnpInput {
            rsid: "rs2".into(),
            chromosome: "1".into(),
            position: 200,
            genotype: "AT".into(),
        },
        DnaRawSnpInput {
            rsid: "rs3".into(),
            chromosome: "1".into(),
            position: 300,
            genotype: "A-".into(),
        },
        DnaRawSnpInput {
            rsid: "rs4".into(),
            chromosome: "2".into(),
            position: 100,
            genotype: "GG".into(),
        },
        DnaRawSnpInput {
            rsid: "rs5".into(),
            chromosome: "2".into(),
            position: 200,
            genotype: "CT".into(),
        },
    ];
    replace_dna_raw_snps(conn, person_id, &snps)?;
    Ok(())
}

fn seed_trait(
    conn: &rusqlite::Connection,
    rsid: &str,
    category: &str,
    trait_name: &str,
    allele: &str,
) -> Result<()> {
    upsert_dna_trait(
        conn,
        &DnaTraitEntry {
            rsid: rsid.into(),
            category: category.into(),
            trait_name: trait_name.into(),
            allele: allele.into(),
            effect: "increased risk".into(),
            confidence: Some("high".into()),
            source_url: None,
        },
    )?;
    Ok(())
}

// ── get_dna_traits ────────────────────────────────────────────────────────────

#[test]
fn get_dna_traits_empty_when_no_snps() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let resp = get_dna_traits(&conn, "P-001")?;
    assert!(resp.categories.health.is_empty());
    assert!(resp.categories.physical.is_empty());
    assert!(resp.categories.behavior.is_empty());
    assert_eq!(resp.summary.health, 0);
    assert_eq!(resp.summary.physical, 0);
    assert_eq!(resp.summary.behavior, 0);
    Ok(())
}

#[test]
fn get_dna_traits_routes_to_correct_category() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    seed_snps(&conn, "P-001")?;
    seed_trait(&conn, "rs1", "health", "BRCA risk", "A")?;
    seed_trait(&conn, "rs2", "physical", "Eye color", "A")?;
    seed_trait(&conn, "rs4", "behavior", "Caffeine sensitivity", "G")?;

    let resp = get_dna_traits(&conn, "P-001")?;
    assert_eq!(resp.summary.health, 1);
    assert_eq!(resp.summary.physical, 1);
    assert_eq!(resp.summary.behavior, 1);
    assert_eq!(resp.categories.health[0].trait_name, "BRCA risk");
    assert_eq!(resp.categories.physical[0].trait_name, "Eye color");
    assert_eq!(
        resp.categories.behavior[0].trait_name,
        "Caffeine sensitivity"
    );
    Ok(())
}

#[test]
fn get_dna_traits_computes_copies() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    // rs1 genotype = "AA", allele = "A" → 2 copies
    // rs2 genotype = "AT", allele = "A" → 1 copy
    seed_snps(&conn, "P-001")?;
    seed_trait(&conn, "rs1", "health", "Trait homozygous", "A")?;
    seed_trait(&conn, "rs2", "health", "Trait heterozygous", "A")?;

    let resp = get_dna_traits(&conn, "P-001")?;
    let items = &resp.categories.health;
    assert_eq!(items.len(), 2);
    let hom = items
        .iter()
        .find(|i| i.trait_name == "Trait homozygous")
        .unwrap();
    let het = items
        .iter()
        .find(|i| i.trait_name == "Trait heterozygous")
        .unwrap();
    assert_eq!(hom.copies, 2);
    assert_eq!(het.copies, 1);
    Ok(())
}

#[test]
fn get_dna_traits_ignores_unknown_category() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    upsert_dna_trait(
        &conn,
        &DnaTraitEntry {
            rsid: "rs1".into(),
            category: "zodiac".into(), // unknown category
            trait_name: "Star sign".into(),
            allele: "A".into(),
            effect: "none".into(),
            confidence: None,
            source_url: None,
        },
    )?;

    let resp = get_dna_traits(&conn, "P-001")?;
    assert_eq!(
        resp.summary.health + resp.summary.physical + resp.summary.behavior,
        0
    );
    Ok(())
}

// ── get_raw_snps_filtered ─────────────────────────────────────────────────────

#[test]
fn get_raw_snps_filtered_returns_all_unfiltered() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let (rows, total) = get_raw_snps_filtered(&conn, "P-001", "", 0, 100)?;
    assert_eq!(total, 5);
    assert_eq!(rows.len(), 5);
    // ordered by chromosome (numeric), then position
    assert_eq!(rows[0].chromosome, "1");
    assert_eq!(rows[0].rsid, "rs1");
    assert_eq!(rows[3].chromosome, "2");
    Ok(())
}

#[test]
fn get_raw_snps_filtered_paginates() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let (page0, total) = get_raw_snps_filtered(&conn, "P-001", "", 0, 2)?;
    assert_eq!(total, 5);
    assert_eq!(page0.len(), 2);

    let (page2, _) = get_raw_snps_filtered(&conn, "P-001", "", 2, 2)?;
    assert_eq!(page2.len(), 1); // 5th row
    Ok(())
}

#[test]
fn get_raw_snps_filtered_by_rsid() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let (rows, total) = get_raw_snps_filtered(&conn, "P-001", "rs2", 0, 100)?;
    assert_eq!(total, 1);
    assert_eq!(rows[0].rsid, "rs2");
    Ok(())
}

#[test]
fn get_raw_snps_filtered_by_chromosome() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    // Use rsids that don't contain "X" so the filter is a pure chromosome match.
    let snps = vec![
        DnaRawSnpInput {
            rsid: "rs100".into(),
            chromosome: "1".into(),
            position: 100,
            genotype: "AA".into(),
        },
        DnaRawSnpInput {
            rsid: "rs200".into(),
            chromosome: "X".into(),
            position: 200,
            genotype: "GG".into(),
        },
        DnaRawSnpInput {
            rsid: "rs300".into(),
            chromosome: "X".into(),
            position: 300,
            genotype: "CT".into(),
        },
    ];
    replace_dna_raw_snps(&conn, "P-001", &snps)?;

    let (rows, total) = get_raw_snps_filtered(&conn, "P-001", "X", 0, 100)?;
    assert_eq!(total, 2);
    assert!(rows.iter().all(|r| r.chromosome == "X"));
    Ok(())
}

#[test]
fn get_raw_snps_filtered_joins_trait_annotation() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;
    seed_trait(&conn, "rs1", "health", "Test Trait", "A")?;

    let (rows, _) = get_raw_snps_filtered(&conn, "P-001", "", 0, 100)?;
    let rs1 = rows.iter().find(|r| r.rsid == "rs1").unwrap();
    assert_eq!(rs1.trait_name.as_deref(), Some("Test Trait"));
    assert_eq!(rs1.category.as_deref(), Some("health"));

    let rs4 = rows.iter().find(|r| r.rsid == "rs4").unwrap();
    assert!(rs4.trait_name.is_none());
    Ok(())
}

// ── get_snps_for_chromosome ───────────────────────────────────────────────────

#[test]
fn get_snps_for_chromosome_returns_correct_chr() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let rows = get_snps_for_chromosome(&conn, "P-001", "1")?;
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.position > 0));
    assert_eq!(rows[0].rsid, "rs1");
    assert_eq!(rows[1].rsid, "rs2");
    assert_eq!(rows[2].rsid, "rs3");
    Ok(())
}

#[test]
fn get_snps_for_chromosome_marks_heterozygous() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let rows = get_snps_for_chromosome(&conn, "P-001", "1")?;
    let rs1 = rows.iter().find(|r| r.rsid == "rs1").unwrap(); // AA → hom
    let rs2 = rows.iter().find(|r| r.rsid == "rs2").unwrap(); // AT → het
    let rs3 = rows.iter().find(|r| r.rsid == "rs3").unwrap(); // A- → not het (missing)
    assert!(!rs1.heterozygous);
    assert!(rs2.heterozygous);
    assert!(!rs3.heterozygous);
    Ok(())
}

#[test]
fn get_snps_for_chromosome_empty_for_unknown_chr() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let rows = get_snps_for_chromosome(&conn, "P-001", "99")?;
    assert!(rows.is_empty());
    Ok(())
}

// ── get_snp_chromosome_counts ─────────────────────────────────────────────────

#[test]
fn get_snp_chromosome_counts_groups_by_chr() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;

    let counts = get_snp_chromosome_counts(&conn, "P-001")?;
    assert_eq!(counts.len(), 2);
    let chr1 = counts.iter().find(|c| c.chromosome == "1").unwrap();
    let chr2 = counts.iter().find(|c| c.chromosome == "2").unwrap();
    assert_eq!(chr1.snp_count, 3);
    assert_eq!(chr2.snp_count, 2);
    Ok(())
}

#[test]
fn get_snp_chromosome_counts_empty_for_no_snps() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let counts = get_snp_chromosome_counts(&conn, "P-001")?;
    assert!(counts.is_empty());
    Ok(())
}

// ── get_snp_genome_stats ──────────────────────────────────────────────────────

#[test]
fn get_snp_genome_stats_zeros_for_empty() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let stats = get_snp_genome_stats(&conn, "P-001")?;
    assert_eq!(stats.total_snps, 0);
    assert_eq!(stats.called_snps, 0);
    assert_eq!(stats.missing_snps, 0);
    assert!((stats.typing_rate - 0.0).abs() < 1e-9);
    assert_eq!(stats.het_snps, 0);
    assert_eq!(stats.hom_snps, 0);
    assert!((stats.het_rate - 0.0).abs() < 1e-9);
    assert_eq!(stats.chromosomes_with_data, 0);
    assert_eq!(stats.annotated_snps, 0);
    Ok(())
}

#[test]
fn get_snp_genome_stats_correct_counts() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;
    // 5 total: rs1(AA hom), rs2(AT het), rs3(A- missing), rs4(GG hom), rs5(CT het)
    // called = 4, missing = 1, het = 2, hom = 2

    let stats = get_snp_genome_stats(&conn, "P-001")?;
    assert_eq!(stats.total_snps, 5);
    assert_eq!(stats.called_snps, 4);
    assert_eq!(stats.missing_snps, 1);
    assert_eq!(stats.het_snps, 2);
    assert_eq!(stats.hom_snps, 2);
    assert_eq!(stats.chromosomes_with_data, 2);
    assert!((stats.typing_rate - 0.8).abs() < 1e-9);
    assert!((stats.het_rate - 0.5).abs() < 1e-9);
    assert_eq!(stats.annotated_snps, 0); // no traits seeded yet
    Ok(())
}

#[test]
fn get_snp_genome_stats_counts_annotated_snps() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;
    seed_snps(&conn, "P-001")?;
    seed_trait(&conn, "rs1", "health", "Trait A", "A")?;
    seed_trait(&conn, "rs2", "physical", "Trait B", "A")?;

    let stats = get_snp_genome_stats(&conn, "P-001")?;
    assert_eq!(stats.annotated_snps, 2);
    Ok(())
}

// ── get_dna_painter ───────────────────────────────────────────────────────────

#[test]
fn get_dna_painter_empty_for_no_segments() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let resp = get_dna_painter(&conn, "P-001")?;
    assert_eq!(resp.person_id, "P-001");
    assert!(resp.segments.is_empty());
    assert!(resp.legend.is_empty());
    assert_eq!(resp.summary.segments, 0);
    Ok(())
}

#[test]
fn get_dna_painter_builds_segment_and_legend() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    upsert_dna_segments(
        &conn,
        "P-001",
        "ancestrydna",
        &[DnaSegmentInput {
            chromosome: "1".into(),
            start_pos: 1_000_000,
            end_pos: 5_000_000,
            centimorgans: Some(25.0),
            ancestry: Some("Iberian".into()),
            match_name: None,
            branch_side: Some("maternal".into()),
            branch_label: Some("Abuelos".into()),
            ancestor_person_id: None,
            segment_kind: Some("painter".into()),
        }],
    )?;

    let resp = get_dna_painter(&conn, "P-001")?;
    assert_eq!(resp.summary.segments, 1);
    assert_eq!(resp.summary.sources, vec!["ancestrydna"]);

    let seg = &resp.segments[0];
    assert_eq!(seg.chromosome, "1");
    assert_eq!(seg.start_pos, 1_000_000);
    assert_eq!(seg.end_pos, 5_000_000);
    assert_eq!(seg.genomic_range, "1:1000000-5000000");
    assert_eq!(seg.ancestry.as_deref(), Some("Iberian"));

    assert!(!resp.legend.is_empty());
    Ok(())
}

#[test]
fn get_dna_painter_excludes_match_kind_segments() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    // "match" kind segments should NOT appear in painter (they go in matches tab)
    upsert_dna_segments(
        &conn,
        "P-001",
        "ancestrydna",
        &[DnaSegmentInput {
            chromosome: "1".into(),
            start_pos: 100,
            end_pos: 500,
            centimorgans: Some(5.0),
            ancestry: None,
            match_name: Some("Bob".into()),
            branch_side: None,
            branch_label: None,
            ancestor_person_id: None,
            segment_kind: Some("match".into()),
        }],
    )?;

    let resp = get_dna_painter(&conn, "P-001")?;
    assert_eq!(
        resp.summary.segments, 0,
        "match-kind segments should be excluded from painter"
    );
    Ok(())
}
