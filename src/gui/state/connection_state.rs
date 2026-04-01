use std::sync::Arc;

use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

/// Sub-struct holding connections-view state.
#[derive(Debug)]
pub(crate) struct ConnectionViewState {
    pub(crate) source_id: Option<String>,
    pub(crate) target_id: Option<String>,
    pub(crate) source_page: usize,
    pub(crate) target_page: usize,
    pub(crate) result: Option<Arc<familybook::db::connection::ConnectionView>>,
    pub(crate) loading: bool,
    pub(crate) source_input: Entity<GpuiTextInput>,
    pub(crate) target_input: Entity<GpuiTextInput>,
    pub(crate) hub_mode: bool,
    pub(crate) hub_id: Option<String>,
    pub(crate) hub_people: Vec<String>,
    pub(crate) hub_result: Option<Arc<Vec<familybook::db::connection::MultiConnectionEntry>>>,
    pub(crate) hub_loading: bool,
    pub(crate) hub_person_page: usize,
    pub(crate) hub_add_page: usize,
    pub(crate) hub_person_input: Entity<GpuiTextInput>,
    pub(crate) hub_add_input: Entity<GpuiTextInput>,
}

impl ConnectionViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let source_input = cx.new(|cx| GpuiTextInput::new(cx, "Filtrar..."));
        let target_input = cx.new(|cx| GpuiTextInput::new(cx, "Filtrar..."));
        let hub_person_input =
            cx.new(|cx| GpuiTextInput::new(cx, "Search hub person..."));
        let hub_add_input =
            cx.new(|cx| GpuiTextInput::new(cx, "Search person to add..."));

        Self {
            source_id: None,
            target_id: None,
            source_page: 0,
            target_page: 0,
            result: None,
            loading: false,
            source_input,
            target_input,
            hub_mode: false,
            hub_id: None,
            hub_people: Vec::new(),
            hub_result: None,
            hub_loading: false,
            hub_person_page: 0,
            hub_add_page: 0,
            hub_person_input,
            hub_add_input,
        }
    }
}
