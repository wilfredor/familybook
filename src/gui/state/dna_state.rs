use gpui::{Context, Entity, prelude::*};

use crate::gui::{GpuiRoot, GpuiTextInput};

/// Sub-struct holding DNA-view state.
#[derive(Debug)]
pub(crate) struct DnaViewState {
    pub(crate) person_id: Option<String>,
    pub(crate) person_picker_open: bool,
    pub(crate) person_search: Entity<GpuiTextInput>,
    pub(crate) summary: Option<familybook::db::dna::DnaSummary>,
    pub(crate) ethnicity: Option<familybook::db::dna::DnaEthnicityResponse>,
    pub(crate) matches: Option<familybook::db::dna::DnaMatchesResponse>,
    pub(crate) painter: Option<familybook::db::dna::DnaPainterResponse>,
    pub(crate) haplogroups: Option<familybook::db::dna::DnaHaplogroupsResponse>,
    pub(crate) traits: Option<familybook::db::dna::DnaTraitsResponse>,
    pub(crate) tab: u8,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
}

impl DnaViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let person_search =
            cx.new(|cx| GpuiTextInput::new(cx, "Search living person..."));
        Self {
            person_id: None,
            person_picker_open: false,
            person_search,
            summary: None,
            ethnicity: None,
            matches: None,
            painter: None,
            haplogroups: None,
            traits: None,
            tab: 0,
            loaded: false,
            loading: false,
        }
    }
}
