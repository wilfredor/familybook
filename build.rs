#[cfg(target_os = "windows")]
fn main() {
    if let Err(err) = configure_windows_icon() {
        panic!("failed to configure Windows icon resource: {err}");
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {}

#[cfg(target_os = "windows")]
fn configure_windows_icon() -> Result<(), Box<dyn std::error::Error>> {
    use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
    use image::imageops::FilterType;
    use std::fs::File;
    use std::path::PathBuf;

    println!("cargo:rerun-if-changed=assets/icon_512x512@2x.png");

    let png_bytes = std::fs::read("assets/icon_512x512@2x.png")?;
    let base = image::load_from_memory(&png_bytes)?.to_rgba8();

    let mut icon_dir = IconDir::new(ResourceType::Icon);
    for size in [16u32, 24, 32, 48, 64, 128, 256] {
        let resized = image::imageops::resize(&base, size, size, FilterType::Lanczos3);
        let image = IconImage::from_rgba_data(size, size, resized.into_raw());
        icon_dir.add_entry(IconDirEntry::encode(&image)?);
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    let icon_path = out_dir.join("familybook.ico");
    let mut icon_file = File::create(&icon_path)?;
    icon_dir.write(&mut icon_file)?;

    let mut resource = winres::WindowsResource::new();
    resource.set_icon(icon_path.to_str().ok_or("invalid icon path")?);
    resource.compile()?;

    Ok(())
}
