//! OS-level sub-windows for Settings and Person Form dialogs.
//!
//! Each dialog type is a thin GPUI View that holds a reference to the main
//! `Entity<GpuiRoot>` and delegates rendering to the existing render methods.
//! Using OS windows means:
//! - The OS handles dragging via the title bar
//! - Mouse capture is correct (no "stuck drag" bug)
//! - The dialog is a truly independent window that can be moved freely

use gpui::{
    App, Bounds, Context, Entity, Render, SharedString, TitlebarOptions, Window, WindowBounds,
    WindowOptions, prelude::*, px, size,
};

use crate::gui::GpuiRoot;

// ─── Settings Window ─────────────────────────────────────────────────────────

pub(crate) struct SettingsWin {
    pub root: Entity<GpuiRoot>,
}

impl Render for SettingsWin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = self.root.clone();
        self.root.read(&**cx).render_settings(&root, window, &**cx)
    }
}

// ─── Person Form Window ───────────────────────────────────────────────────────

pub(crate) struct PersonFormWin {
    pub root: Entity<GpuiRoot>,
}

impl Render for PersonFormWin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = self.root.clone();
        self.root.read(&**cx).render_person_form_modal(&root, window, &**cx)
    }
}

// ─── Window options helpers ───────────────────────────────────────────────────

/// Standard options for a dialog OS window (movable, no resize).
pub(crate) fn dialog_window_options(
    title: impl Into<SharedString>,
    w: f32,
    h: f32,
    cx: &App,
) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            // Move traffic lights off-screen (negative x) to hide them.
            // Our Win95 content renders its own titlebar with a close button.
            traffic_light_position: Some(gpui::Point { x: px(-100.0), y: px(8.0) }),
        }),
        focus: true,
        show: true,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}


