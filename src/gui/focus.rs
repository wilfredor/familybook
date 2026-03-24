use gpui::{Context, FocusHandle};

#[derive(Debug, Clone)]
pub struct FocusModel {
    pub workspace: FocusHandle,
    pub sidebar: FocusHandle,
    pub content: FocusHandle,
    pub explorer_list: FocusHandle,
    pub bottom_panel: FocusHandle,
}

impl FocusModel {
    pub fn new<T: 'static>(cx: &mut Context<T>) -> Self {
        Self {
            workspace: cx.focus_handle().tab_index(0).tab_stop(true),
            sidebar: cx.focus_handle().tab_index(10).tab_stop(true),
            content: cx.focus_handle().tab_index(20).tab_stop(true),
            explorer_list: cx.focus_handle().tab_index(30).tab_stop(true),
            bottom_panel: cx.focus_handle().tab_index(40).tab_stop(true),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalSelection {
    pub index: usize,
}

impl LogicalSelection {
    pub fn new(index: usize) -> Self {
        Self { index }
    }

    pub fn move_prev(&mut self) {
        self.index = self.index.saturating_sub(1);
    }

    pub fn move_next(&mut self, len: usize) {
        if len == 0 {
            self.index = 0;
        } else {
            self.index = (self.index + 1).min(len - 1);
        }
    }

    pub fn clamp(&mut self, len: usize) {
        if len == 0 {
            self.index = 0;
        } else {
            self.index = self.index.min(len - 1);
        }
    }
}
