use std::sync::mpsc::Receiver as StdReceiver;

use familybook::sync::queue::SyncProgressEvent;
use gpui::{Context, Entity, prelude::*};
use tokio_util::sync::CancellationToken;

use crate::gui::{GpuiRoot, GpuiTextInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FsWorkerMode {
    Sync,
    ImportTree,
    StubSync,
}

#[derive(Debug, Clone)]
pub(crate) struct SyncLogEntry {
    pub(crate) id: u64,
    pub(crate) summary: String,
}

/// Sub-struct holding sync-view state.
#[derive(Debug)]
pub(crate) struct SyncViewState {
    pub(crate) runs: Vec<familybook::db::sync::SyncRun>,
    pub(crate) queue_count: usize,
    pub(crate) stub_count: i64,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
    pub(crate) running: bool,
    pub(crate) syncing_person_ids: std::collections::HashSet<String>,
    pub(crate) worker_mode: Option<FsWorkerMode>,
    pub(crate) progress_completed: u32,
    pub(crate) progress_total: u32,
    pub(crate) progress_detail: String,
    pub(crate) log: Vec<SyncLogEntry>,
    pub(crate) log_next_id: u64,
    pub(crate) log_autoscroll: bool,
    pub(crate) progress_rx: Option<StdReceiver<SyncProgressEvent>>,
    pub(crate) cancel_token: Option<CancellationToken>,
    pub(crate) poller_running: bool,
    pub(crate) input_root: Entity<GpuiTextInput>,
    pub(crate) input_ancestors: Entity<GpuiTextInput>,
    pub(crate) input_collateral: Entity<GpuiTextInput>,
    pub(crate) input_descendants: Entity<GpuiTextInput>,
}

impl SyncViewState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let input_root =
            cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (FamilySearch)"));
        let input_ancestors = cx.new(|cx| GpuiTextInput::new(cx, "4"));
        let input_collateral = cx.new(|cx| GpuiTextInput::new(cx, "2"));
        let input_descendants = cx.new(|cx| GpuiTextInput::new(cx, "3"));

        // Pre-fill the default numeric inputs so they render the right placeholder content.
        input_ancestors.update(cx, |input: &mut GpuiTextInput, _| input.set_content("4"));
        input_collateral.update(cx, |input: &mut GpuiTextInput, _| input.set_content("2"));
        input_descendants.update(cx, |input: &mut GpuiTextInput, _| input.set_content("3"));

        Self {
            runs: Vec::new(),
            queue_count: 0,
            stub_count: 0,
            loaded: false,
            loading: false,
            running: false,
            syncing_person_ids: std::collections::HashSet::new(),
            worker_mode: None,
            progress_completed: 0,
            progress_total: 0,
            progress_detail: String::new(),
            log: Vec::new(),
            log_next_id: 1,
            log_autoscroll: true,
            progress_rx: None,
            cancel_token: None,
            poller_running: false,
            input_root,
            input_ancestors,
            input_collateral,
            input_descendants,
        }
    }
}
