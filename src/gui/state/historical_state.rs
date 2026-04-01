use familybook::db;
use familybook::db::events::HistoricalEvent;
use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

/// Sub-struct holding historical-view state.
#[derive(Debug)]
pub(crate) struct HistoricalViewState {
    pub(crate) events: Vec<HistoricalEvent>,
    pub(crate) page: usize,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
    pub(crate) form_show: bool,
    pub(crate) form_scope: String,
    pub(crate) input_title: Entity<GpuiTextInput>,
    pub(crate) input_start_year: Entity<GpuiTextInput>,
    pub(crate) input_end_year: Entity<GpuiTextInput>,
    pub(crate) input_desc: Entity<GpuiTextInput>,
    pub(crate) input_source_url: Entity<GpuiTextInput>,
    pub(crate) input_match_terms: Entity<GpuiTextInput>,
    pub(crate) sync_loading: bool,
    pub(crate) sync_progress: Option<(usize, usize)>,
    pub(crate) sync_input_year_from: Entity<GpuiTextInput>,
    pub(crate) sync_input_year_to: Entity<GpuiTextInput>,
    pub(crate) sync_input_country: Entity<GpuiTextInput>,
}

impl HistoricalViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let input_title = cx.new(|cx| GpuiTextInput::new(cx, "Event title..."));
        let input_start_year = cx.new(|cx| GpuiTextInput::new(cx, "Start year..."));
        let input_end_year = cx.new(|cx| GpuiTextInput::new(cx, "End year..."));
        let input_desc = cx.new(|cx| GpuiTextInput::new(cx, "Description..."));
        let input_source_url = cx.new(|cx| GpuiTextInput::new(cx, "Source URL..."));
        let input_match_terms =
            cx.new(|cx| GpuiTextInput::new(cx, "Terms (comma-separated)..."));
        let sync_input_year_from = cx.new(|cx| GpuiTextInput::new(cx, "1900"));
        let sync_input_year_to =
            cx.new(|cx| GpuiTextInput::new(cx, &db::events::utc_now()[0..4]));
        let sync_input_country = cx.new(|cx| GpuiTextInput::new(cx, "Venezuela"));

        Self {
            events: Vec::new(),
            page: 0,
            loaded: false,
            loading: false,
            form_show: false,
            form_scope: "global".to_string(),
            input_title,
            input_start_year,
            input_end_year,
            input_desc,
            input_source_url,
            input_match_terms,
            sync_loading: false,
            sync_progress: None,
            sync_input_year_from,
            sync_input_year_to,
            sync_input_country,
        }
    }
}
