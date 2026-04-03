use anyhow::Result;
use serde_json::json;

use familybook::dna::{
    DnaFormat, detect_format, detect_raw_format, load_dna_bytes, parse_dna_csv,
    parse_dna_ethnicity_payload, parse_dna_haplogroups_payload, parse_dna_matches_payload,
    parse_dna_raw_snps_payload, parse_dna_segments_payload,
};

#[test]
fn parse_segments_payload_detects_ancestry() -> Result<()> {
    let input = b"Chromosome,Start Pos,End Pos,Ethnicity,match_name,branch_side,branch_label,ancestor_person_id,segment_kind\n1,100,500,Iberian,Alice,maternal,Abuelos,P-001,painter\n";

    let (source, segments) = parse_dna_segments_payload(input)?;

    assert_eq!(source, "ancestrydna");
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].chromosome, "1");
    assert_eq!(segments[0].start_pos, 100);
    assert_eq!(segments[0].end_pos, 500);
    assert_eq!(segments[0].ancestry.as_deref(), Some("Iberian"));
    assert_eq!(segments[0].match_name.as_deref(), Some("Alice"));
    assert_eq!(segments[0].branch_side.as_deref(), Some("maternal"));
    assert_eq!(segments[0].branch_label.as_deref(), Some("Abuelos"));
    assert_eq!(segments[0].ancestor_person_id.as_deref(), Some("P-001"));
    assert_eq!(segments[0].segment_kind.as_deref(), Some("painter"));
    Ok(())
}

#[test]
fn parse_raw_snps_payload_supports_json_and_csv() -> Result<()> {
    let json_payload = json!({
        "items": [
            {"rsid": "rs1", "chromosome": "1", "position": 101, "genotype": "ag"}
        ]
    })
    .to_string();

    let snps = parse_dna_raw_snps_payload(&json_payload)?;
    assert_eq!(snps.len(), 1);
    assert_eq!(snps[0].rsid, "rs1");
    assert_eq!(snps[0].genotype, "AG");

    let csv_payload = "rsid,chromosome,position,genotype\nrs2,2,202,ct\n";
    let snps_csv = parse_dna_raw_snps_payload(csv_payload)?;
    assert_eq!(snps_csv.len(), 1);
    assert_eq!(snps_csv[0].rsid, "rs2");
    assert_eq!(snps_csv[0].chromosome, "2");
    assert_eq!(snps_csv[0].position, 202);
    assert_eq!(snps_csv[0].genotype, "CT");

    Ok(())
}

#[test]
fn parse_ethnicity_payload_supports_csv() -> Result<()> {
    let csv_payload = "region,percentage,reference_panel,generation,side,color\nIberian,45.2,PanelX,3,maternal,#00AAFF\n";

    let items = parse_dna_ethnicity_payload(csv_payload)?;

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].region, "Iberian");
    assert!((items[0].percentage - 45.2).abs() < 1e-9);
    assert_eq!(items[0].reference_panel.as_deref(), Some("PanelX"));
    assert_eq!(items[0].generation_estimate.as_deref(), Some("3"));
    assert_eq!(items[0].side.as_deref(), Some("maternal"));
    assert_eq!(items[0].color_hint.as_deref(), Some("#00AAFF"));
    Ok(())
}

#[test]
fn parse_haplogroups_payload_supports_key_value() -> Result<()> {
    let payload = "y_haplogroup: R1b\nmt_haplogroup: H1\n";

    let parsed = parse_dna_haplogroups_payload(payload)?;

    assert_eq!(parsed.y_haplogroup.as_deref(), Some("R1b"));
    assert_eq!(parsed.mt_haplogroup.as_deref(), Some("H1"));
    assert!(parsed.y_timeline.is_none());
    assert!(parsed.mt_timeline.is_none());
    assert!(parsed.notes.is_none());
    Ok(())
}

#[test]
fn parse_matches_payload_groups_csv_rows() -> Result<()> {
    let payload = "match_name,total_cm,segments_count,predicted_relationship,side,chromosome,start,end,cm\nAlice,120.0,2,2C,maternal,1,100,200,35\nAlice,120.0,2,2C,maternal,2,300,500,25\nBob,80.0,1,3C,paternal,1,700,900,20\n";

    let matches = parse_dna_matches_payload(payload)?;

    assert_eq!(matches.len(), 2);

    let alice = &matches[0];
    assert_eq!(alice.match_name, "Alice");
    assert_eq!(alice.segments_count, Some(2));
    assert_eq!(alice.predicted_relationship.as_deref(), Some("2C"));
    assert_eq!(alice.side.as_deref(), Some("maternal"));
    assert_eq!(alice.segments.len(), 2);
    assert_eq!(alice.segments[0].chromosome, "1");

    let bob = &matches[1];
    assert_eq!(bob.match_name, "Bob");
    assert_eq!(bob.segments_count, Some(1));
    assert_eq!(bob.segments.len(), 1);

    Ok(())
}

// ── detect_format ─────────────────────────────────────────────────────────────

#[test]
fn detect_format_recognizes_23andme() {
    assert_eq!(
        detect_format("rsid\tchromosome\tposition\tgenotype"),
        DnaFormat::TwentyThreeAndMe,
    );
}

#[test]
fn detect_format_recognizes_ancestrydna() {
    assert_eq!(
        detect_format("rsid,chromosome,position,allele1,allele2"),
        DnaFormat::AncestryDna,
    );
}

#[test]
fn detect_format_recognizes_ftdna() {
    assert_eq!(
        detect_format("CHROMOSOME,POSITION1,POSITION2,GENOTYPE"),
        DnaFormat::Ftdna,
    );
}

#[test]
fn detect_format_returns_unknown_for_garbage() {
    assert_eq!(detect_format("name,age,height"), DnaFormat::Unknown);
    assert_eq!(detect_format(""), DnaFormat::Unknown);
}

// ── parse_dna_csv ─────────────────────────────────────────────────────────────

#[test]
fn parse_dna_csv_23andme_tsv() -> Result<()> {
    // 23andMe uses tab-delimited, starts with comment lines
    let input = b"# This data file generated by 23andMe\n\
                  # Build 37\n\
                  rsid\tchromosome\tposition\tgenotype\n\
                  rs4477212\t1\t82154\tAA\n\
                  rs3094315\t1\t752566\tAA\n";

    let (fmt, segs) = parse_dna_csv(input)?;
    assert_eq!(fmt, DnaFormat::TwentyThreeAndMe);
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].rsid, "rs4477212");
    assert_eq!(segs[0].chromosome, "1");
    assert_eq!(segs[0].position, 82154);
    assert_eq!(segs[0].genotype, "AA");
    assert!(segs[0].end_position.is_none());
    Ok(())
}

#[test]
fn parse_dna_csv_23andme_strips_utf8_bom() -> Result<()> {
    // BOM prefix \u{FEFF} before rsid header
    let input = b"\xEF\xBB\xBFrsid\tchromosome\tposition\tgenotype\nrs1\t1\t100\tAG\n".to_vec();
    let _ = input; // silence unused warning if BOM test is in bytes
    let bom_input = "\u{FEFF}rsid\tchromosome\tposition\tgenotype\nrs1\t1\t100\tAG\n";
    let (fmt, segs) = parse_dna_csv(bom_input.as_bytes())?;
    assert_eq!(fmt, DnaFormat::TwentyThreeAndMe);
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].rsid, "rs1");
    Ok(())
}

#[test]
fn parse_dna_csv_ancestrydna_csv() -> Result<()> {
    let input = b"rsid,chromosome,position,allele1,allele2\n\
                  rs4477212,1,82154,A,A\n\
                  rs3094315,1,752566,A,G\n";

    let (fmt, segs) = parse_dna_csv(input)?;
    assert_eq!(fmt, DnaFormat::AncestryDna);
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].genotype, "AA");
    assert_eq!(segs[1].genotype, "AG");
    Ok(())
}

#[test]
fn parse_dna_csv_ftdna() -> Result<()> {
    let input = b"CHROMOSOME,POSITION1,POSITION2,GENOTYPE\n\
                  1,100000,100001,AA\n\
                  1,200000,200001,GG\n";

    let (fmt, segs) = parse_dna_csv(input)?;
    assert_eq!(fmt, DnaFormat::Ftdna);
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].chromosome, "1");
    assert_eq!(segs[0].position, 100000);
    assert_eq!(segs[0].end_position, Some(100001));
    // FTDNA rows get synthetic rsids
    assert!(segs[0].rsid.starts_with("FTDNA:"));
    Ok(())
}

#[test]
fn parse_dna_csv_unknown_returns_empty() -> Result<()> {
    let input = b"name,age\nAlice,30\n";
    let (fmt, segs) = parse_dna_csv(input)?;
    assert_eq!(fmt, DnaFormat::Unknown);
    assert!(segs.is_empty());
    Ok(())
}

#[test]
fn parse_dna_csv_skips_rows_with_missing_rsid_or_chr() -> Result<()> {
    let input = b"rsid\tchromosome\tposition\tgenotype\n\
                  \t1\t100\tAA\n\
                  rs1\t\t200\tGG\n\
                  rs2\t2\t300\tCC\n";

    let (fmt, segs) = parse_dna_csv(input)?;
    assert_eq!(fmt, DnaFormat::TwentyThreeAndMe);
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].rsid, "rs2");
    Ok(())
}

// ── MyHeritage / FamilyTreeDNA raw format ─────────────────────────────────────

#[test]
fn detect_format_recognizes_myheritage() {
    assert_eq!(
        detect_format("RSID,CHROMOSOME,POSITION,RESULT"),
        DnaFormat::MyHeritage,
    );
    assert_eq!(
        detect_format("rsid\tchromosome\tposition\tresult"),
        DnaFormat::MyHeritage,
    );
}

#[test]
fn detect_raw_format_uses_comment_header() {
    let mh = "# MyHeritage DNA raw data\nRSID,CHROMOSOME,POSITION,RESULT\nrs1,1,100,AA\n";
    assert_eq!(detect_raw_format(mh), DnaFormat::MyHeritage);

    let ftdna = "# Family Tree DNA\nRSID,CHROMOSOME,POSITION,RESULT\nrs1,1,100,AA\n";
    assert_eq!(detect_raw_format(ftdna), DnaFormat::Ftdna);

    let andme = "# This data file generated by 23andMe\nrsid\tchromosome\tposition\tgenotype\n";
    assert_eq!(detect_raw_format(andme), DnaFormat::TwentyThreeAndMe);
}

#[test]
fn parse_dna_csv_myheritage() -> Result<()> {
    let input = b"# MyHeritage DNA\nRSID,CHROMOSOME,POSITION,RESULT\nrs4477212,1,82154,AA\nrs3094315,1,752566,AG\n";
    let (fmt, segs) = parse_dna_csv(input)?;
    assert_eq!(fmt, DnaFormat::MyHeritage);
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].rsid, "rs4477212");
    assert_eq!(segs[0].chromosome, "1");
    assert_eq!(segs[0].position, 82154);
    assert_eq!(segs[0].genotype, "AA");
    assert_eq!(segs[1].genotype, "AG");
    Ok(())
}

#[test]
fn parse_raw_snps_myheritage_normalized() -> Result<()> {
    let input =
        "# MyHeritage DNA raw data\nRSID,CHROMOSOME,POSITION,RESULT\nrs1,1,100,aa\nrs2,2,200,ct\n";
    let snps = parse_dna_raw_snps_payload(input)?;
    assert_eq!(snps.len(), 2);
    assert_eq!(snps[0].genotype, "AA"); // uppercased
    assert_eq!(snps[1].genotype, "CT");
    Ok(())
}

#[test]
fn parse_raw_snps_rejects_unknown_format() {
    let bad = "name,age,height\nAlice,30,170\n";
    let result = parse_dna_raw_snps_payload(bad);
    assert!(result.is_err());
    let msg = result.unwrap_err().to_string();
    assert!(msg.contains("MyHeritage") || msg.contains("AncestryDNA") || msg.contains("23andMe"));
}

#[test]
fn parse_raw_snps_ancestry_normalized() -> Result<()> {
    let input = "rsid,chromosome,position,allele1,allele2\nrs1,1,100,A,G\nrs2,2,200,C,T\n";
    let snps = parse_dna_raw_snps_payload(input)?;
    assert_eq!(snps.len(), 2);
    assert_eq!(snps[0].genotype, "AG");
    assert_eq!(snps[1].genotype, "CT");
    Ok(())
}

// ── parse_dna_segments_payload ────────────────────────────────────────────────

#[test]
fn parse_segments_payload_detects_23andme_format() -> Result<()> {
    let input = b"chromosome,start_point,end_point,ancestry,match_name\n\
                  1,500000,1000000,European,Alice\n";

    let (source, segs) = parse_dna_segments_payload(input)?;
    assert_eq!(source, "23andme");
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].start_pos, 500000);
    assert_eq!(segs[0].end_pos, 1000000);
    assert_eq!(segs[0].match_name.as_deref(), Some("Alice"));
    Ok(())
}

#[test]
fn parse_segments_payload_detects_ftdna_format() -> Result<()> {
    let input = b"Chromosome,Start Location,End Location,Centimorgans,Matching Name\n\
                  1,100,500,12.5,Bob\n";

    let (source, segs) = parse_dna_segments_payload(input)?;
    assert_eq!(source, "ftdna");
    assert_eq!(segs.len(), 1);
    assert!((segs[0].centimorgans.unwrap() - 12.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn parse_segments_payload_empty_returns_empty() -> Result<()> {
    let (_, segs) = parse_dna_segments_payload(b"")?;
    assert!(segs.is_empty());
    Ok(())
}

// ── parse_dna_raw_snps edge cases ─────────────────────────────────────────────

#[test]
fn parse_raw_snps_skips_comment_lines() -> Result<()> {
    let payload = "# comment\nrsid,chromosome,position,genotype\n# another\nrs1,1,100,AG\n";
    let snps = parse_dna_raw_snps_payload(payload)?;
    assert_eq!(snps.len(), 1);
    Ok(())
}

#[test]
fn parse_raw_snps_empty_input_returns_empty() -> Result<()> {
    let snps = parse_dna_raw_snps_payload("")?;
    assert!(snps.is_empty());
    Ok(())
}

#[test]
fn parse_raw_snps_genotype_is_uppercased() -> Result<()> {
    let payload = "rsid,chromosome,position,genotype\nrs1,1,100,ag\n";
    let snps = parse_dna_raw_snps_payload(payload)?;
    assert_eq!(snps[0].genotype, "AG");
    Ok(())
}

// ── parse_dna_haplogroups JSON ────────────────────────────────────────────────

#[test]
fn parse_haplogroups_payload_supports_json() -> Result<()> {
    let payload = json!({
        "y_haplogroup": "R1b1a2",
        "mt_haplogroup": "H1c",
        "y_timeline": [{"period": "2000 BC"}],
        "notes": {"source": "23andMe"},
    })
    .to_string();

    let parsed = parse_dna_haplogroups_payload(&payload)?;
    assert_eq!(parsed.y_haplogroup.as_deref(), Some("R1b1a2"));
    assert_eq!(parsed.mt_haplogroup.as_deref(), Some("H1c"));
    assert!(parsed.y_timeline.is_some());
    assert!(parsed.notes.is_some());
    Ok(())
}

// ── parse_dna_matches JSON ────────────────────────────────────────────────────

#[test]
fn parse_matches_payload_supports_json_array() -> Result<()> {
    let payload = json!([
        {
            "match_name": "Carol",
            "total_cm": 230.5,
            "segments_count": 3,
            "predicted_relationship": "1C",
            "side": "paternal",
            "segments": [
                {"chromosome": "3", "start_pos": 1000, "end_pos": 5000, "centimorgans": 30.0}
            ]
        }
    ])
    .to_string();

    let matches = parse_dna_matches_payload(&payload)?;
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].match_name, "Carol");
    assert!((matches[0].total_cm.unwrap() - 230.5).abs() < 1e-9);
    assert_eq!(matches[0].segments.len(), 1);
    assert_eq!(matches[0].segments[0].chromosome, "3");
    assert_eq!(matches[0].segments[0].start_pos, 1000);
    Ok(())
}

#[test]
fn parse_matches_payload_empty_returns_empty() -> Result<()> {
    let matches = parse_dna_matches_payload("")?;
    assert!(matches.is_empty());
    Ok(())
}

// ── parse_dna_ethnicity JSON ──────────────────────────────────────────────────

#[test]
fn parse_ethnicity_payload_supports_json_array() -> Result<()> {
    let payload = json!([
        {"region": "Iberian", "percentage": 62.3, "side": "maternal"},
        {"region": "British", "percentage": 37.7},
    ])
    .to_string();

    let items = parse_dna_ethnicity_payload(&payload)?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].region, "Iberian");
    assert!((items[0].percentage - 62.3).abs() < 1e-9);
    assert_eq!(items[0].side.as_deref(), Some("maternal"));
    assert!(items[1].side.is_none());
    Ok(())
}

// ── load_dna_bytes: ZIP handling ──────────────────────────────────────────────

#[test]
fn load_dna_bytes_plain_text() -> Result<()> {
    let content = b"# 23andMe\nrsid\tchromosome\tposition\tgenotype\nrs1234\t1\t100\tAG\n";
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("genome.txt");
    std::fs::write(&path, content)?;

    let (_name, bytes) = load_dna_bytes(&path)?;
    assert_eq!(bytes, content);
    Ok(())
}

#[test]
fn load_dna_bytes_zip_extracts_inner_file() -> Result<()> {
    use std::io::Write;

    let dna_content =
        b"# AncestryDNA\nrsid\tchromosome\tposition\tallele1\tallele2\nrs999\t2\t200\tA\tT\n";

    // Build a minimal ZIP in memory
    let mut zip_buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut zip_buf);
        let mut zip = zip::ZipWriter::new(cursor);
        let opts =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.start_file("dna-data.txt", opts)?;
        zip.write_all(dna_content)?;
        zip.finish()?;
    }

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("ancestry_dna.zip");
    std::fs::write(&path, &zip_buf)?;

    let (name, bytes) = load_dna_bytes(&path)?;
    assert_eq!(name, "dna-data.txt");
    assert_eq!(bytes, dna_content);
    Ok(())
}

#[test]
fn load_dna_bytes_zip_with_multiple_files_picks_dna() -> Result<()> {
    use std::io::Write;

    let dna_content = b"rsid\tchromosome\tposition\tgenotype\nrs1\t1\t100\tAA\n";
    let readme = b"This is a readme file.";

    let mut zip_buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut zip_buf);
        let mut zip = zip::ZipWriter::new(cursor);
        let opts =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.start_file("README.txt", opts)?;
        zip.write_all(readme)?;
        zip.start_file("genome_full_v5_Full_20240101123456.txt", opts)?;
        zip.write_all(dna_content)?;
        zip.finish()?;
    }

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("23andme.zip");
    std::fs::write(&path, &zip_buf)?;

    let (_name, bytes) = load_dna_bytes(&path)?;
    // Should pick the genome file, not the README
    assert_eq!(bytes, dna_content);
    Ok(())
}
