use anyhow::Result;
use serde_json::json;

use familybook::dna::{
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
