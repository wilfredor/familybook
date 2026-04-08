#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) enum MediaMsg {
    ImportLocalMediaFile(String),
    DeleteLocalMediaItem(String, String),
    OpenMediaBlob { person_id: String, blob_id: i64 },
    ClearProfileMedia { person_id: String },
    SetProfileMedia { person_id: String, blob_id: i64 },
    PromoteMediaToSource { person_id: String, blob_id: i64 },
    ConfirmDeleteMediaBlob { person_id: String, blob_id: i64 },
    DismissDeleteMediaBlobConfirm,
    ExecuteDeleteMediaBlob { person_id: String, blob_id: i64 },
}
