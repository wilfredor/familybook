/// GPUI element rendering infrastructure for GpuiTextInput.
/// Handles the low-level prepaint/paint cycle: text shaping, cursor and
/// selection quads, and the deferred layout-cache update.
use gpui::{
    App, AppContext, Bounds, ElementId, ElementInputHandler, Entity, GlobalElementId,
    InspectorElementId, LayoutId, PaintQuad, Pixels, SharedString, Style, TextRun, UnderlineStyle,
    Window, fill, point, px, relative, size,
};

use super::input::GpuiTextInput;

pub(crate) struct GpuiInputElement {
    pub(crate) input: Entity<GpuiTextInput>,
}

pub(crate) struct InputPrepaintState {
    pub(crate) line: Option<gpui::ShapedLine>,
    pub(crate) cursor: Option<PaintQuad>,
    pub(crate) selection: Option<PaintQuad>,
}

impl gpui::IntoElement for GpuiInputElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl gpui::Element for GpuiInputElement {
    type RequestLayoutState = ();
    type PrepaintState = InputPrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> InputPrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor_pos = if input.selection_reversed {
            input.selected_range.start
        } else {
            input.selected_range.end
        };
        let is_focused = input.focus_handle.is_focused(window);
        let is_empty = content.is_empty();

        let tokens = cx.read_global::<crate::gui::theme::ThemeMode, _>(|mode, _| {
            crate::gui::theme::tokens::DesignTokens::new(*mode)
        });

        let (display_text, text_color): (SharedString, _) = if is_empty {
            (input.placeholder.clone(), tokens.colors.text.muted)
        } else {
            (content, tokens.colors.text.primary)
        };

        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let (selection, cursor_quad) = if !is_focused || is_empty {
            (None, None)
        } else if selected_range.is_empty() {
            let x = line.x_for_index(cursor_pos);
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + x, bounds.top()),
                        size(px(1.5), bounds.bottom() - bounds.top()),
                    ),
                    tokens.colors.accent.default,
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    tokens.colors.accent.subtle,
                )),
                None,
            )
        };

        InputPrepaintState {
            line: Some(line),
            cursor: cursor_quad,
            selection,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut InputPrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        if let Some(selection) = prepaint.selection.take() {
            window.paint_quad(selection);
        }

        if let Some(line) = prepaint.line.take() {
            line.paint(bounds.origin, window.line_height(), window, cx)
                .ok();
            // Defer update to avoid borrowing the entity while GPUI still holds a reference
            // to it during the draw cycle (would cause a RefCell double-borrow panic).
            let entity = self.input.clone();
            let line_for_defer = line.clone();
            cx.defer(move |cx| {
                entity.update(cx, |input, _| {
                    input.last_layout = Some(line_for_defer);
                    input.last_bounds = Some(bounds);
                });
            });
        }

        if focus_handle.is_focused(window) {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }
    }
}
