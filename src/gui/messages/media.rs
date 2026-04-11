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
    OpenProfilePicker { person_id: String },
    CloseProfilePicker,
    /// Open the metadata editor for a blob.
    OpenEditBlobMeta { person_id: String, blob_id: i64 },
    /// Save title/description/date edits.
    SaveBlobMeta {
        person_id: String,
        blob_id: i64,
        title: String,
        description: String,
        capture_date: String,
    },
    /// Close metadata editor without saving.
    CloseEditBlobMeta,
}
