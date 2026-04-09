use familybook::db;
use familybook::db::events::HistoricalEvent;
use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

pub(crate) const YEAR_SLIDER_MIN: i32 = 1700;
pub(crate) const YEAR_SLIDER_MAX: i32 = 2030;
pub(crate) const YEAR_SLIDER_WIDTH: f32 = 280.0;

/// Sub-struct holding historical-view state.
#[derive(Debug)]
pub(crate) struct HistoricalViewState {
    pub(crate) events: Vec<HistoricalEvent>,
    pub(crate) page: usize,
    pub(crate) total_count: usize,      // total matching rows in DB
    pub(crate) filter_lang: Option<String>, // None = show all langs
    pub(crate) available_langs: Vec<String>, // distinct langs in DB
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
    pub(crate) wiki_lang: String,
    // Range slider state
    pub(crate) year_from: i32,
    pub(crate) year_to: i32,
    pub(crate) year_slider_dragging: Option<u8>, // 0=from thumb, 1=to thumb
    pub(crate) year_slider_bar_left_x: f32,      // derived at mouse_down
}

impl HistoricalViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>, init_wiki_lang: &str) -> Self {
        let input_title = cx.new(|cx| GpuiTextInput::new(cx, "Event title..."));
        let input_start_year = cx.new(|cx| GpuiTextInput::new(cx, "Start year..."));
        let input_end_year = cx.new(|cx| GpuiTextInput::new(cx, "End year..."));
        let input_desc = cx.new(|cx| GpuiTextInput::new(cx, "Description..."));
        let input_source_url = cx.new(|cx| GpuiTextInput::new(cx, "Source URL..."));
        let input_match_terms = cx.new(|cx| GpuiTextInput::new(cx, "Terms (comma-separated)..."));
        let current_year: i32 = db::events::utc_now()[0..4].parse().unwrap_or(2024);
        let default_from = current_year - 50;
        let sync_input_year_from =
            cx.new(|cx| GpuiTextInput::new(cx, &default_from.to_string()));
        let sync_input_year_to = cx.new(|cx| GpuiTextInput::new(cx, &current_year.to_string()));
        let sync_input_country = cx.new(|cx| GpuiTextInput::new(cx, "Venezuela"));

        Self {
            events: Vec::new(),
            page: 0,
            total_count: 0,
            filter_lang: None,
            available_langs: Vec::new(),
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
            wiki_lang: if init_wiki_lang.trim().is_empty() { "en".to_string() } else { init_wiki_lang.to_string() },
            year_from: default_from,
            year_to: current_year,
            year_slider_dragging: None,
            year_slider_bar_left_x: 0.0,
        }
    }
}
