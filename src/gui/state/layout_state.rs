//! Pure UI/layout state — transient presentation values that do not represent
//! business data.
//!
//! Grouping these here keeps `GpuiRoot` focused on app-level coordination
//! rather than individual overlay / tooltip / panel toggle booleans.

use gpui::AnyWindowHandle;
use crate::gui::SettingsSection;
use crate::gui::views::tree_types::TreeLayoutCache;

/// Drag state for a single draggable modal window (kept for non-OS-window fallback).
#[derive(Debug, Default, Clone)]
pub(crate) struct ModalDragState {
    pub dragging: bool,
    pub pos: Option<(f32, f32)>,
    pub drag_offset: (f32, f32),
}

/// Holds UI-only overlay, tooltip, and panel-toggle state.
///
/// All fields default to their "hidden / inactive" values.
pub(crate) struct LayoutState {
    // ─── Global overlays ──────────────────────────────────────────────────────
    pub(crate) shortcuts_overlay_open: bool,
    pub(crate) global_search_open: bool,

    // ─── Theme / language pickers ─────────────────────────────────────────────
    pub(crate) theme_combo_open: bool,
    pub(crate) lang_combo_open: bool,

    // ─── Settings panel ───────────────────────────────────────────────────────
    pub(crate) settings_open: bool,
    pub(crate) settings_section: SettingsSection,
    pub(crate) settings_drag: ModalDragState,
    /// Handle to the settings OS window (if open as separate window).
    pub(crate) settings_window_handle: Option<AnyWindowHandle>,

    // ─── Person form modal drag ────────────────────────────────────────────────
    pub(crate) person_form_drag: ModalDragState,
    /// Handle to the person form OS window (if open as separate window).
    pub(crate) person_form_window_handle: Option<AnyWindowHandle>,

    // ─── Person-ID tooltip / overlay ──────────────────────────────────────────
    pub(crate) person_id_tooltip: Option<String>,
    pub(crate) person_id_tooltip_copied: Option<String>,
    pub(crate) person_id_overlay_pid: Option<String>,
    pub(crate) person_id_overlay_anchor: Option<(f32, f32)>,
    pub(crate) person_id_overlay_copied_pid: Option<String>,
    pub(crate) person_id_overlay_hovered: bool,
    pub(crate) person_id_overlay_trigger_hovered: bool,

    // ─── Info / Status section expanders ──────────────────────────────────────
    pub(crate) stats_geo_expanded: bool,
    pub(crate) stats_longevity_expanded: bool,
    pub(crate) stats_surnames_expanded: bool,

    // ─── In-app menu bar (Windows/Linux) ────────────────────────────────────────
    /// Which top-level menu is currently open (None = all closed).
    pub(crate) menu_bar_open: Option<u8>,

    // ─── Recent projects / wizard ─────────────────────────────────────────────
    pub(crate) wizard_import_menu_open: bool,
    pub(crate) showing_recent_fbooks: bool,
    pub(crate) confirm_close_project: bool,

    // ─── Tree layout cache ────────────────────────────────────────────────────
    /// Monotonically-increasing version counter. Bump with `invalidate_tree_layout()`.
    pub(crate) tree_version: u64,
    /// Cached graph layout; valid when `tree_layout_cache.version == tree_version`.
    pub(crate) tree_layout_cache: Option<TreeLayoutCache>,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            shortcuts_overlay_open: false,
            global_search_open: false,
            theme_combo_open: false,
            lang_combo_open: false,
            settings_open: false,
            settings_section: SettingsSection::default(),
            settings_drag: ModalDragState::default(),
            settings_window_handle: None,
            person_form_drag: ModalDragState::default(),
            person_form_window_handle: None,
            person_id_tooltip: None,
            person_id_tooltip_copied: None,
            person_id_overlay_pid: None,
            person_id_overlay_anchor: None,
            person_id_overlay_copied_pid: None,
            person_id_overlay_hovered: false,
            person_id_overlay_trigger_hovered: false,
            stats_geo_expanded: true,
            stats_longevity_expanded: true,
            stats_surnames_expanded: true,
            menu_bar_open: None,
            wizard_import_menu_open: false,
            showing_recent_fbooks: false,
            confirm_close_project: false,
            tree_version: 0,
            tree_layout_cache: None,
        }
    }
}
