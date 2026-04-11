use gpui::Context;

use super::messages::{
    AppMessage, MediaMsg,
};
use super::GpuiRoot;

impl GpuiRoot {
    pub(crate) fn handle_media_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── Media ───────────────────────────────────────────────────────
            AppMessage::SetMediaFilter(filter) => {
                self.explorer.person_media_filter = filter;
                self.explorer.person_media_page = 0;
                cx.notify();
            }
            AppMessage::SetMediaPage(page) => {
                self.explorer.person_media_page = page;
                cx.notify();
            }
            AppMessage::SelectMedia(key) => {
                self.explorer.person_media_selected_key = key;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::ImportLocalMediaFile(person_id))
            | AppMessage::ImportLocalMediaFile(person_id) => {
                self.import_local_media_file(person_id, cx);
            }
            AppMessage::Media(MediaMsg::DeleteLocalMediaItem(person_id, media_key))
            | AppMessage::DeleteLocalMediaItem(person_id, media_key) => {
                self.delete_local_media_item(person_id, media_key, cx);
            }
            AppMessage::HoverMediaBlob(id) => {
                self.explorer.hovered_media_blob = id;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::ConfirmDeleteMediaBlob { person_id, blob_id })
            | AppMessage::ConfirmDeleteMediaBlob { person_id, blob_id } => {
                self.explorer.confirm_delete_media_blob = Some((person_id, blob_id));
                cx.notify();
            }
            AppMessage::Media(MediaMsg::DismissDeleteMediaBlobConfirm)
            | AppMessage::DismissDeleteMediaBlobConfirm => {
                self.explorer.confirm_delete_media_blob = None;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::OpenProfilePicker { .. }) => {
                self.explorer.profile_picker_open = true;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::CloseProfilePicker) => {
                self.explorer.profile_picker_open = false;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::ExecuteDeleteMediaBlob { person_id, blob_id })
            | AppMessage::ExecuteDeleteMediaBlob { person_id, blob_id } => {
                self.execute_delete_media_blob(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::SetProfileMedia { person_id, blob_id })
            | AppMessage::SetProfileMedia { person_id, blob_id } => {
                self.set_profile_media(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::ClearProfileMedia { person_id })
            | AppMessage::ClearProfileMedia { person_id } => {
                self.clear_profile_media(person_id, cx);
            }
            AppMessage::Media(MediaMsg::PromoteMediaToSource { person_id, blob_id })
            | AppMessage::PromoteMediaToSource { person_id, blob_id } => {
                self.promote_media_to_source(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::OpenMediaBlob { person_id, blob_id })
            | AppMessage::OpenMediaBlob { person_id, blob_id } => {
                self.open_media_blob(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::OpenEditBlobMeta { person_id, blob_id }) => {
                self.open_edit_blob_meta(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::SaveBlobMeta { person_id, blob_id, title, description, capture_date }) => {
                self.save_blob_meta(person_id, blob_id, title, description, capture_date, cx);
            }
            AppMessage::Media(MediaMsg::CloseEditBlobMeta) => {
                self.explorer.editing_blob_meta = None;
                cx.notify();
            }
            _ => {}
        }
    }
}
