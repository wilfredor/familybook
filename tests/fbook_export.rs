use anyhow::Result;
use tempfile::tempdir;

#[test]
fn export_fbook_writes_manifest_and_keeps_previous_backup() -> Result<()> {
    let dir = tempdir()?;
    let db_path = dir.path().join("familybook.sqlite");
    let assets_path = dir.path().join("assets");
    std::fs::create_dir_all(&assets_path)?;

    let mut conn = familybook::db::open_connection(&db_path)?;
    familybook::db::ensure_schema(&mut conn)?;

    let out_path = dir.path().join("sample.fbook");
    let manifest1 = familybook::fbook::export::export_fbook(&mut conn, &assets_path, &out_path)?;
    assert_eq!(manifest1.format, "fbook");
    assert!(manifest1.project_uuid.is_some());
    assert!(manifest1.project_title.is_some());
    assert!(manifest1.last_saved_at.is_some());
    assert!(out_path.exists());

    let file = std::fs::File::open(&out_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut manifest_entry = archive.by_name("manifest.json")?;
    let mut bytes = Vec::new();
    use std::io::Read as _;
    manifest_entry.read_to_end(&mut bytes)?;
    let manifest_json: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(manifest_json["format"], "fbook");

    let manifest2 = familybook::fbook::export::export_fbook(&mut conn, &assets_path, &out_path)?;
    assert_eq!(manifest2.format, "fbook");
    assert_eq!(manifest1.project_uuid, manifest2.project_uuid);
    assert!(out_path.exists());
    assert!(dir.path().join("sample.fbook.bak").exists());

    Ok(())
}

#[test]
fn import_manifest_accepts_old_files_without_identity_fields() -> Result<()> {
    let manifest_json = serde_json::json!({
        "format": "fbook",
        "format_version": 1,
        "app_version": "0.1.0",
        "created_at": "2026-01-01T00:00:00Z",
        "root_person_id": null,
        "root_person_name": null,
        "persons_count": 0,
        "media_count": 0,
        "includes_dna": false,
        "includes_media": false
    });

    let manifest: familybook::fbook::import::FbookManifest =
        serde_json::from_value(manifest_json)?;
    assert!(manifest.project_uuid.is_none());
    assert!(manifest.project_title.is_none());
    assert!(manifest.last_saved_at.is_none());

    Ok(())
}
