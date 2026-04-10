use gpui::{Context, Window};

use super::messages::UiMsg;
use super::{GpuiRoot, MenuGoSettings, NAV_VIEWS, View};

impl GpuiRoot {
    pub(crate) fn on_navigate_to(
        &mut self,
        view: View,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Settings opens as a popover overlay — it does not change active_view.
        // Allow it even when no project is loaded.
        if view == View::Settings {
            self.layout.settings_open = true;
            self.load_fs_settings_if_needed(cx);
            cx.notify();
            return;
        }
        if !self.workspace_active {
            return;
        }
        self.active_view = view;
        match view {
            View::Historical => self.load_historical_if_needed(cx),
            View::Dedupe => self.load_dedupe_if_needed(cx),
            View::Info => {
                self.load_db_status_if_needed(cx);
                self.load_extended_stats(cx);
            }
            View::Sync => self.load_sync_if_needed(cx),
            View::Book => self.load_book_if_needed(cx),
            View::Map => self.load_map_people_if_needed(cx),
            View::Dna => {
                if let Some(pid) = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                {
                    self.load_dna_for_person(pid, cx);
                }
            }
            _ => {}
        }
        let _ = window;
        cx.notify();
    }

    pub(crate) fn on_global_key_down(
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
            let mut handled = false;
            if self.layout.global_search_open {
                self.layout.global_search_open = false;
                self.global_search_input
                    .update(cx, |i, _| i.set_content(""));
                handled = true;
            }
            if self.notice.is_some() {
                self.notice = None;
                handled = true;
            }
            if self.rel_link.mode.is_some() {
                self.rel_link.mode = None;
                self.rel_link.input.update(cx, |i, _| i.clear());
                handled = true;
            }
            if self.explorer.rel_delete_confirm.is_some() {
                self.explorer.rel_delete_confirm = None;
                handled = true;
            }
            if self.explorer.person_delete_confirm.is_some() {
                self.explorer.person_delete_confirm = None;
                handled = true;
            }
            if self.layout.person_id_tooltip.take().is_some() {
                self.layout.person_id_tooltip_copied = None;
                handled = true;
            }
            if self.layout.person_id_overlay_pid.take().is_some()
                || self.layout.person_id_overlay_anchor.take().is_some()
                || self.layout.person_id_overlay_copied_pid.take().is_some()
            {
                self.layout.person_id_overlay_hovered = false;
                self.layout.person_id_overlay_trigger_hovered = false;
                handled = true;
            }
            if self.layout.wizard_import_menu_open {
                self.layout.wizard_import_menu_open = false;
                handled = true;
            }
            if self.layout.theme_combo_open {
                self.layout.theme_combo_open = false;
                handled = true;
            }
            if self.auto_backup_restore_confirm.is_some() {
                self.auto_backup_restore_confirm = None;
                handled = true;
            }
            if self.explorer.person_edit.mode {
                self.cancel_person_edit(cx);
                handled = true;
            }
            if self.historical.form_show {
                self.historical.form_show = false;
                handled = true;
            }
            if self.layout.shortcuts_overlay_open {
                self.layout.shortcuts_overlay_open = false;
                handled = true;
            }
            if handled {
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }

        // ? key (no modifier needed) — toggle keyboard shortcuts overlay
        if key == "?" && !mods.secondary() && !mods.alt && !mods.function {
            if self.workspace_active {
                self.handle_message(UiMsg::ToggleShortcutsOverlay, cx);
                cx.stop_propagation();
            }
            return;
        }

        if !mods.secondary() || mods.alt || mods.function {
            return;
        }

        if let Ok(idx_1_based) = key.parse::<usize>()
            && (1..=9).contains(&idx_1_based)
        {
            let idx = idx_1_based - 1;
            if let Some(view) = NAV_VIEWS.get(idx).copied() {
                self.on_navigate_to(view, window, cx);
                cx.stop_propagation();
            }
            return;
        }

        match key.as_str() {
            "l" if mods.shift => {
                self.cycle_theme_mode(cx);
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "f" => {
                if !self.workspace_active {
                    return;
                }
                self.on_navigate_to(View::Explorer, window, cx);
                let handle = self.search_input.read(cx).focus_handle.clone();
                window.focus(&handle);
                cx.stop_propagation();
            }
            "k" => {
                if !self.workspace_active {
                    return;
                }
                self.layout.global_search_open = !self.layout.global_search_open;
                if !self.layout.global_search_open {
                    self.global_search_input
                        .update(cx, |i, _| i.set_content(""));
                } else {
                    let handle = self.global_search_input.read(cx).focus_handle.clone();
                    window.focus(&handle);
                }
                cx.notify();
                cx.stop_propagation();
            }
            "=" | "+" => {
                if self.active_view == View::Tree {
                    self.apply_zoom(1.12, None);
                    if self.tree.layout.is_some() {
                        self.set_layout_animated(self.tree.layout.clone(), cx);
                    } else {
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }
            "-" => {
                if self.active_view == View::Tree {
                    self.apply_zoom(0.89, None);
                    if self.tree.layout.is_some() {
                        self.set_layout_animated(self.tree.layout.clone(), cx);
                    } else {
                        cx.notify();
                    }
                    cx.stop_propagation();
                } else {
                    cx.dispatch_action(&MenuGoSettings);
                    cx.stop_propagation();
                }
            }
            "0" => {
                if self.active_view == View::Tree {
                    self.tree.zoom = 1.0;
                    self.tree.pan_x = 0.0;
                    self.tree.pan_y = 0.0;
                    if self.tree.layout.is_some() {
                        self.set_layout_animated(self.tree.layout.clone(), cx);
                    } else {
                        cx.notify();
                    }
                    cx.stop_propagation();
                } else {
                    self.on_navigate_to(View::Info, window, cx);
                    cx.stop_propagation();
                }
            }
            "arrowup" | "arrowdown" | "arrowleft" | "arrowright" => {
                if self.active_view == View::Tree {
                    self.navigate_tree_node(key.as_str(), cx);
                    cx.stop_propagation();
                }
            }
            // Tab navigation: Cmd+Alt+[ / Cmd+Alt+] (macOS) or Ctrl+Alt+[ / Ctrl+Alt+]
            "[" if mods.alt && self.active_view == View::Explorer => {
                if !self.explorer.person_tabs.is_empty() {
                    self.prev_person_tab(cx);
                    cx.stop_propagation();
                }
            }
            "]" if mods.alt && self.active_view == View::Explorer => {
                if !self.explorer.person_tabs.is_empty() {
                    self.next_person_tab(cx);
                    cx.stop_propagation();
                }
            }
            "t" if mods.platform && mods.shift && self.active_view == View::Explorer => {
                if !self.explorer.closed_tabs.is_empty() {
                    self.reopen_closed_person_tab(cx);
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }
}
