use gpui::{IntoElement, SharedString, div, img, prelude::*, px};

use super::explorer_media_detail::{
    clean_media_title, render_media_audio_card, render_media_doc_card, render_media_image_card,
    render_media_video_card,
};
use crate::gui::messages::{AppMessage, MediaMsg};
use crate::gui::{GpuiRoot, i18n};

pub(super) mod gallery;
pub(super) mod uploader;
pub(super) mod viewer;
