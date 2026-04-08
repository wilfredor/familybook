use gpui::{Context, Window};

use crate::gui::GpuiRoot;

impl GpuiRoot {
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

            // Nothing left to dismiss — close the overlay itself
            self.layout.settings_open = false;
            cx.notify();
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
