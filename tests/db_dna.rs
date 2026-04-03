use anyhow::Result;
use serde_json::Value;
use tempfile::tempdir;

use familybook::db;
use familybook::db::dna::{
    DnaEthnicityInput, DnaMatchInput, DnaMatchSegmentInput, DnaRawSnpInput, DnaSegmentInput,
    DnaTraitEntry, count_dna_traits, delete_dna_trait, get_dna_ethnicity, get_dna_haplogroups,
    get_dna_matches, get_dna_summary, list_dna_traits, replace_dna_ethnicity, replace_dna_matches,
    replace_dna_raw_snps, upsert_dna_haplogroups, upsert_dna_segments, upsert_dna_trait,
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

#[test]
fn dna_summary_all_false_when_no_data() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(!summary.has_segments);
    assert!(!summary.has_raw_snps);
    assert!(!summary.has_ethnicity);
    assert!(!summary.has_haplogroups);
    assert!(!summary.has_matches);
    assert!(summary.source.is_none());
    Ok(())
}

#[test]
fn dna_summary_has_segments_and_source() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_segments(person_id, source, chromosome, start_pos, end_pos, uploaded_at)
         VALUES ('P-001', 'AncestryDNA', '1', 100, 200, '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_segments);
    assert_eq!(summary.source.as_deref(), Some("AncestryDNA"));
    assert!(!summary.has_raw_snps);
    Ok(())
}

#[test]
fn dna_summary_has_ethnicity() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_ethnicity(person_id, region, percentage, updated_at)
         VALUES ('P-001', 'Iberian Peninsula', 45.5, '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_ethnicity);
    assert!(!summary.has_segments);
    Ok(())
}

#[test]
fn dna_summary_has_matches() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_matches(person_id, match_name, updated_at)
         VALUES ('P-001', 'John Smith', '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_matches);
    assert!(!summary.has_segments);
    Ok(())
}

#[test]
fn dna_summary_has_haplogroups() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    conn.execute(
        "INSERT INTO dna_haplogroups(person_id, y_haplogroup, mt_haplogroup, updated_at)
         VALUES ('P-001', 'R1b', 'H', '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_haplogroups);
    Ok(())
}

#[test]
fn dna_summary_source_none_without_segments() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    // Only ethnicity, no segments
    conn.execute(
        "INSERT INTO dna_ethnicity(person_id, region, percentage, updated_at)
         VALUES ('P-001', 'Europe', 60.0, '2024-01-01T00:00:00')",
        [],
    )?;

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.source.is_none(), "source comes from dna_segments");
    Ok(())
}

// ── upsert_dna_segments ───────────────────────────────────────────────────────

#[test]
fn upsert_dna_segments_stores_and_counts() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let segs = vec![
        DnaSegmentInput {
            chromosome: "1".into(),
            start_pos: 100_000,
            end_pos: 500_000,
            centimorgans: Some(12.5),
            ancestry: Some("Iberian".into()),
            match_name: Some("Alice".into()),
            branch_side: None,
            branch_label: None,
            ancestor_person_id: None,
            segment_kind: Some("painter".into()),
        },
        DnaSegmentInput {
            chromosome: "2".into(),
            start_pos: 200_000,
            end_pos: 800_000,
            centimorgans: None,
            ancestry: None,
            match_name: None,
            branch_side: None,
            branch_label: None,
            ancestor_person_id: None,
            segment_kind: None,
        },
    ];

    let stored = upsert_dna_segments(&conn, "P-001", "ancestrydna", &segs)?;
    assert_eq!(stored, 2);

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_segments);
    assert_eq!(summary.source.as_deref(), Some("ancestrydna"));
    Ok(())
}

#[test]
fn upsert_dna_segments_replaces_same_source() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let seg = DnaSegmentInput {
        chromosome: "1".into(),
        start_pos: 100,
        end_pos: 500,
        centimorgans: None,
        ancestry: None,
        match_name: None,
        branch_side: None,
        branch_label: None,
        ancestor_person_id: None,
        segment_kind: None,
    };

    upsert_dna_segments(&conn, "P-001", "ftdna", &[seg.clone()])?;
    let stored = upsert_dna_segments(&conn, "P-001", "ftdna", &[seg.clone(), seg.clone()])?;
    assert_eq!(stored, 2);

    // Count in DB: old 1 deleted, 2 new inserted
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM dna_segments WHERE person_id='P-001'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(count, 2);
    Ok(())
}

#[test]
fn upsert_dna_segments_skips_empty_chromosome() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let seg_bad = DnaSegmentInput {
        chromosome: "  ".into(), // blank
        start_pos: 100,
        end_pos: 500,
        centimorgans: None,
        ancestry: None,
        match_name: None,
        branch_side: None,
        branch_label: None,
        ancestor_person_id: None,
        segment_kind: None,
    };

    let stored = upsert_dna_segments(&conn, "P-001", "test", &[seg_bad])?;
    assert_eq!(stored, 0);
    Ok(())
}

// ── replace_dna_raw_snps ──────────────────────────────────────────────────────

#[test]
fn replace_dna_raw_snps_stores_and_replaces() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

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
            genotype: "GG".into(),
        },
    ];
    let stored = replace_dna_raw_snps(&conn, "P-001", &snps)?;
    assert_eq!(stored, 2);

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_raw_snps);

    // Replace with 1 SNP — old 2 gone
    let stored2 = replace_dna_raw_snps(&conn, "P-001", &snps[..1])?;
    assert_eq!(stored2, 1);
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM dna_raw_snps WHERE person_id='P-001'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(count, 1);
    Ok(())
}

// ── replace_dna_ethnicity ─────────────────────────────────────────────────────

#[test]
fn replace_dna_ethnicity_stores_and_replaces() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let items = vec![
        DnaEthnicityInput {
            region: "Iberian".into(),
            percentage: 62.5,
            reference_panel: Some("Panel2023".into()),
            generation_estimate: None,
            side: Some("maternal".into()),
            color_hint: None,
        },
        DnaEthnicityInput {
            region: "British".into(),
            percentage: 37.5,
            reference_panel: None,
            generation_estimate: None,
            side: None,
            color_hint: None,
        },
    ];

    let stored = replace_dna_ethnicity(&conn, "P-001", &items)?;
    assert_eq!(stored, 2);

    let eth = get_dna_ethnicity(&conn, "P-001")?;
    assert_eq!(eth.items.len(), 2);
    assert_eq!(eth.items[0].region, "Iberian");
    assert!((eth.items[0].percentage - 62.5).abs() < 1e-9);
    assert_eq!(eth.items[0].side.as_deref(), Some("maternal"));

    // Replace empties old data
    replace_dna_ethnicity(&conn, "P-001", &[])?;
    let eth2 = get_dna_ethnicity(&conn, "P-001")?;
    assert!(eth2.items.is_empty());
    Ok(())
}

// ── upsert_dna_haplogroups ────────────────────────────────────────────────────

#[test]
fn upsert_dna_haplogroups_stores_and_retrieves() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    upsert_dna_haplogroups(
        &conn,
        "P-001",
        Some("R1b1a2"),
        Some("H1c"),
        None,
        None,
        None,
    )?;

    let haplo = get_dna_haplogroups(&conn, "P-001")?;
    assert_eq!(haplo.y_haplogroup.as_deref(), Some("R1b1a2"));
    assert_eq!(haplo.mt_haplogroup.as_deref(), Some("H1c"));

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_haplogroups);
    Ok(())
}

#[test]
fn upsert_dna_haplogroups_updates_on_second_call() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    upsert_dna_haplogroups(&conn, "P-001", Some("R1b"), Some("H"), None, None, None)?;
    upsert_dna_haplogroups(&conn, "P-001", Some("R1b1a"), Some("H1"), None, None, None)?;

    let haplo = get_dna_haplogroups(&conn, "P-001")?;
    assert_eq!(haplo.y_haplogroup.as_deref(), Some("R1b1a"));
    assert_eq!(haplo.mt_haplogroup.as_deref(), Some("H1"));
    Ok(())
}

// ── replace_dna_matches ───────────────────────────────────────────────────────

#[test]
fn replace_dna_matches_stores_with_segments() -> Result<()> {
    let (_tmp, conn) = setup_db()?;
    insert_person(&conn, "P-001")?;

    let matches = vec![DnaMatchInput {
        match_name: "Bob".into(),
        total_cm: Some(120.0),
        segments_count: Some(2),
        predicted_relationship: Some("2C".into()),
        side: Some("paternal".into()),
        notes: Value::Null,
        segments: vec![DnaMatchSegmentInput {
            source: None,
            chromosome: "3".into(),
            start_pos: 1000,
            end_pos: 5000,
            centimorgans: Some(45.0),
            ancestry: None,
            branch_side: None,
            branch_label: None,
            ancestor_person_id: None,
        }],
    }];

    let stored = replace_dna_matches(&conn, "P-001", &matches)?;
    assert_eq!(stored, 1);

    let resp = get_dna_matches(&conn, "P-001")?;
    assert_eq!(resp.items.len(), 1);
    assert_eq!(resp.items[0].match_name, "Bob");
    assert!((resp.items[0].total_cm.unwrap() - 120.0).abs() < 1e-9);
    assert_eq!(resp.items[0].segments.len(), 1);
    assert_eq!(resp.items[0].segments[0].chromosome, "3");

    let summary = get_dna_summary(&conn, "P-001")?;
    assert!(summary.has_matches);
    Ok(())
}

// ── dna_traits CRUD ───────────────────────────────────────────────────────────

fn make_trait(rsid: &str, name: &str) -> DnaTraitEntry {
    DnaTraitEntry {
        rsid: rsid.into(),
        category: "health".into(),
        trait_name: name.into(),
        allele: "A".into(),
        effect: "increased risk".into(),
        confidence: Some("high".into()),
        source_url: None,
    }
}

#[test]
fn dna_traits_upsert_list_count_delete() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    assert_eq!(count_dna_traits(&conn)?, 0);

    upsert_dna_trait(&conn, &make_trait("rs1234567", "Hemochromatosis"))?;
    upsert_dna_trait(&conn, &make_trait("rs7903146", "Type 2 Diabetes"))?;

    assert_eq!(count_dna_traits(&conn)?, 2);

    let (rows, total) = list_dna_traits(&conn, "", 0, 10)?;
    assert_eq!(total, 2);
    assert_eq!(rows.len(), 2);

    delete_dna_trait(&conn, "rs1234567", "health", "Hemochromatosis", "A")?;
    assert_eq!(count_dna_traits(&conn)?, 1);
    Ok(())
}

#[test]
fn dna_traits_upsert_updates_existing() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    upsert_dna_trait(&conn, &make_trait("rs1234567", "TestTrait"))?;

    let updated = DnaTraitEntry {
        rsid: "rs1234567".into(),
        category: "health".into(),
        trait_name: "TestTrait".into(),
        allele: "A".into(),
        effect: "decreased risk".into(), // changed
        confidence: Some("moderate".into()),
        source_url: Some("https://example.com".into()),
    };
    upsert_dna_trait(&conn, &updated)?;

    assert_eq!(count_dna_traits(&conn)?, 1); // still 1, not 2
    let (rows, _) = list_dna_traits(&conn, "", 0, 10)?;
    assert_eq!(rows[0].effect, "decreased risk");
    assert_eq!(rows[0].source_url.as_deref(), Some("https://example.com"));
    Ok(())
}

#[test]
fn dna_traits_list_filter() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    upsert_dna_trait(&conn, &make_trait("rs111", "Hair Color"))?;
    upsert_dna_trait(&conn, &make_trait("rs222", "Eye Color"))?;
    upsert_dna_trait(&conn, &make_trait("rs333", "Height"))?;

    let (rows, total) = list_dna_traits(&conn, "Color", 0, 10)?;
    assert_eq!(total, 2);
    assert_eq!(rows.len(), 2);

    let (rows2, total2) = list_dna_traits(&conn, "Height", 0, 10)?;
    assert_eq!(total2, 1);
    assert_eq!(rows2[0].trait_name, "Height");

    let (rows3, total3) = list_dna_traits(&conn, "nonexistent", 0, 10)?;
    assert_eq!(total3, 0);
    assert!(rows3.is_empty());
    Ok(())
}

#[test]
fn dna_traits_list_pagination() -> Result<()> {
    let (_tmp, conn) = setup_db()?;

    for i in 0..5 {
        upsert_dna_trait(&conn, &make_trait(&format!("rs{i}"), &format!("Trait {i}")))?;
    }

    let (page0, total) = list_dna_traits(&conn, "", 0, 2)?;
    assert_eq!(total, 5);
    assert_eq!(page0.len(), 2);

    let (page1, _) = list_dna_traits(&conn, "", 1, 2)?;
    assert_eq!(page1.len(), 2);

    let (page2, _) = list_dna_traits(&conn, "", 2, 2)?;
    assert_eq!(page2.len(), 1);
    Ok(())
}
