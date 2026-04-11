use gpui::{Context, Window, prelude::*};

use crate::gui::GpuiRoot;
use crate::gui::dialog_windows::{SettingsWin, dialog_window_options};

impl GpuiRoot {
    /// Open settings as a real OS window (separate, draggable, not an in-app overlay).
    pub(crate) fn open_settings_window(&mut self, cx: &mut Context<Self>) {
        if self.layout.settings_window_handle.is_some() {
            return;
        }
        self.layout.settings_open = true;
        self.layout.settings_drag = Default::default();
        self.load_fs_settings_if_needed(cx);
        let root_entity = cx.entity();
        // Defer open_window until AFTER GpuiRoot's current update ends.
        // cx.open_window() triggers an immediate draw of the new window.
        // If called while GpuiRoot is still leased (inside update_entity), the
        // initial SettingsWin::render would call root.read() → panic.
        cx.defer(move |cx| {
            let opts = dialog_window_options("Settings", 900.0, 640.0, cx);
            if let Ok(handle) = cx.open_window(opts, |_window, cx| {
                cx.new(|_| SettingsWin { root: root_entity.clone() })
            }) {
                let _ = root_entity.update(cx, |root, _cx| {
                    root.layout.settings_window_handle = Some(handle.into());
                });
            }
        });
        cx.notify();
    }

    /// Close the settings OS window programmatically (called from close buttons / Escape).
    pub(crate) fn close_settings_window(&mut self, cx: &mut Context<Self>) {
        self.layout.settings_open = false;
        self.layout.settings_window_handle = None;  // cleared; window.remove_window() called by close handlers
        cx.notify();
    }

    pub(crate) fn dismiss_settings_popovers(&mut self, cx: &mut Context<Self>) -> bool {
        let had_open = self.layout.theme_combo_open || self.layout.lang_combo_open;
        self.layout.theme_combo_open = false;
        self.layout.lang_combo_open = false;
        if had_open {
            cx.notify();
        }
        had_open
    }

    pub(crate) fn on_settings_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_held {
            return;
        }

        let key = event.keystroke.key.to_ascii_lowercase();
        let mods = event.keystroke.modifiers;

        if key == "escape" || key == "esc" {
            if self.dismiss_settings_popovers(cx) {
                cx.stop_propagation();
                return;
            }

            let has_query = !self
                .settings_search_input
                .read(cx)
                .content()
                .trim()
                .is_empty();
            if has_query {
                self.settings_search_input
                    .update(cx, |input, _| input.clear());
                cx.notify();
                cx.stop_propagation();
                return;
            }

            // Nothing left to dismiss — close the settings window
            self.close_settings_window(cx);
            cx.stop_propagation();
            return;
        }

        if mods.secondary() && !mods.alt && !mods.function && key == "f" {
            let handle = self.settings_search_input.read(cx).focus_handle.clone();
            window.focus(&handle);
            cx.stop_propagation();
        }
    }
}
