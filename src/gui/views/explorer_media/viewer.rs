pub(super) fn is_image_blob(path: &str) -> bool {
    let lp = path.to_ascii_lowercase();
    lp.ends_with(".jpg")
        || lp.ends_with(".jpeg")
        || lp.ends_with(".png")
        || lp.ends_with(".gif")
        || lp.ends_with(".webp")
}

pub(super) fn is_audio_blob(path: &str) -> bool {
    let lp = path.to_ascii_lowercase();
    lp.ends_with(".mp3")
        || lp.ends_with(".wav")
        || lp.ends_with(".m4a")
        || lp.ends_with(".flac")
        || lp.ends_with(".aac")
}

pub(super) fn is_video_blob(path: &str) -> bool {
    let lp = path.to_ascii_lowercase();
    lp.ends_with(".mp4")
        || lp.ends_with(".webm")
        || lp.ends_with(".mov")
        || lp.ends_with(".avi")
        || lp.ends_with(".mkv")
}

#[allow(dead_code)]
pub(super) fn get_blob_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .to_string()
}
