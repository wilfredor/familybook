/// Minimal single-line text input widget for GPUI 0.13.
/// Extracted from mod.rs so the main state file stays focused on app logic.
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, InspectorElementId, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, PaintQuad, Pixels, Render, Style, TextRun,
    UTF16Selection, UnderlineStyle, Window, div, fill, point, prelude::*, px, relative, size,
};

pub(crate) struct GpuiTextInput {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) content: gpui::SharedString,
    pub(crate) placeholder: gpui::SharedString,
    pub(crate) selected_range: std::ops::Range<usize>,
    pub(crate) selection_reversed: bool,
    pub(crate) marked_range: Option<std::ops::Range<usize>>,
    pub(crate) last_layout: Option<gpui::ShapedLine>,
    pub(crate) last_bounds: Option<Bounds<Pixels>>,
    pub(crate) is_selecting: bool,
}

impl GpuiTextInput {
    pub(crate) fn new(cx: &mut Context<Self>, placeholder: impl Into<String>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: placeholder.into().into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
        }
    }

    pub(crate) fn index_for_mouse_position(&self, position: gpui::Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left())
    }

    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn clear(&mut self) {
        self.content = "".into();
        self.selected_range = 0..0;
        self.marked_range = None;
    }

    pub(crate) fn set_content(&mut self, value: impl Into<String>) {
        self.content = value.into().into();
        let len = self.content.len();
        self.selected_range = len..len;
        self.marked_range = None;
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &std::ops::Range<usize>) -> std::ops::Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &std::ops::Range<usize>) -> std::ops::Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }
}

impl EntityInputHandler for GpuiTextInput {
    fn text_for_range(
        &mut self,
        range_utf16: std::ops::Range<usize>,
        actual_range: &mut Option<std::ops::Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<std::ops::Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<std::ops::Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        // Clamp to actual content length to guard against stale IME ranges
        // (macOS can fire insert_text with an old range after the field was cleared).
        let len = self.content.len();
        let end = range.end.min(len);
        let start = range.start.min(end);

        self.content = (self.content[0..start].to_owned() + new_text + &self.content[end..]).into();
        self.selected_range = start + new_text.len()..start + new_text.len();
        self.marked_range = None;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<std::ops::Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<std::ops::Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let len = self.content.len();
        let end = range.end.min(len);
        let start = range.start.min(end);

        self.content = (self.content[0..start].to_owned() + new_text + &self.content[end..]).into();
        if !new_text.is_empty() {
            self.marked_range = Some(start..start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .map(|new_range| start + new_range.start..start + new_range.end)
            .unwrap_or_else(|| start + new_text.len()..start + new_text.len());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: std::ops::Range<usize>,
        _bounds: gpui::Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<Pixels>> {
        let bounds = self.last_bounds?;
        let line = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        Some(gpui::Bounds::from_corners(
            point(bounds.left() + line.x_for_index(range.start), bounds.top()),
            point(bounds.left() + line.x_for_index(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        p: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        let line = self.last_layout.as_ref()?;
        let _local = bounds.localize(&p)?;
        let utf8_index = line.index_for_x(p.x - bounds.left())?;
        Some(self.offset_to_utf16(utf8_index))
    }
}

// ---------------------------------------------------------------------------
// Inner element: shapes and paints text with cursor/selection quads.
// ---------------------------------------------------------------------------

struct GpuiInputElement {
    input: Entity<GpuiTextInput>,
}

struct InputPrepaintState {
    line: Option<gpui::ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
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

        let (display_text, text_color) = if is_empty {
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

impl Render for GpuiTextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);

        let tokens = cx.read_global::<crate::gui::theme::ThemeMode, _>(|mode, _| {
            crate::gui::theme::tokens::DesignTokens::new(*mode)
        });
        let colors = &tokens.colors;
        let ctrl_height = tokens.density.control_height.sm;
        let line_height = tokens.typography.line_height.tight;
        let vert_pad = ((ctrl_height - line_height) / 2.0).max(1.0);

        div()
            .key_context("TextInput")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .w_full()
            .max_w(px(360.0))
            .h(px(ctrl_height))
            .px_2()
            .py(px(vert_pad))
            .rounded(px(tokens.density.radius.sm))
            .font_family(tokens.typography.family.ui)
            .text_size(px(tokens.typography.size.sm))
            .line_height(px(line_height))
            .border_1()
            .border_color(if is_focused {
                colors.border.focus
            } else {
                colors.border.muted
            })
            .bg(colors.bg.surface)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus_handle);
                    let pos = this.index_for_mouse_position(ev.position);
                    this.selected_range = pos..pos;
                    this.is_selecting = true;
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.is_selecting = false;
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.is_selecting = false;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.is_selecting {
                    let pos = this.index_for_mouse_position(ev.position);
                    if this.selected_range.end != pos {
                        this.selected_range.end = pos;
                        cx.notify();
                    }
                }
            }))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                let key = event.keystroke.key.to_ascii_lowercase();

                if event.keystroke.modifiers.secondary() {
                    match key.as_str() {
                        "a" => {
                            let len = this.content.len();
                            this.selected_range = 0..len;
                            this.selection_reversed = false;
                            cx.notify();
                            return;
                        }
                        "c" => {
                            if !this.selected_range.is_empty() {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.content[this.selected_range.clone()].to_string(),
                                ));
                            }
                            return;
                        }
                        "x" => {
                            if !this.selected_range.is_empty() {
                                let s = this.selected_range.start;
                                let e = this.selected_range.end;
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.content[s..e].to_string(),
                                ));
                                this.content =
                                    (this.content[..s].to_owned() + &this.content[e..]).into();
                                this.selected_range = s..s;
                                this.marked_range = None;
                                cx.notify();
                            }
                            return;
                        }
                        "v" => {
                            if let Some(text) =
                                cx.read_from_clipboard().and_then(|item| item.text())
                            {
                                let inserted = text.replace("\n", " ");
                                let len = this.content.len();
                                let s = this.selected_range.start.min(len);
                                let e = this.selected_range.end.min(len);
                                this.content =
                                    (this.content[..s].to_owned() + &inserted + &this.content[e..])
                                        .into();
                                let new_pos = s + inserted.len();
                                this.selected_range = new_pos..new_pos;
                                this.marked_range = None;
                                cx.notify();
                            }
                            return;
                        }
                        _ => {}
                    }
                }

                match key.as_str() {
                    "backspace" => {
                        if this.selected_range.start < this.selected_range.end {
                            let s = this.selected_range.start;
                            let e = this.selected_range.end;
                            this.content =
                                (this.content[..s].to_owned() + &this.content[e..]).into();
                            this.selected_range = s..s;
                        } else if this.selected_range.start > 0 {
                            let end = this.selected_range.start;
                            let start = this.content[..end]
                                .char_indices()
                                .last()
                                .map(|(i, _)| i)
                                .unwrap_or(0);
                            this.content =
                                (this.content[..start].to_owned() + &this.content[end..]).into();
                            this.selected_range = start..start;
                        }
                        this.marked_range = None;
                        cx.notify();
                    }
                    "delete" => {
                        if this.selected_range.start < this.selected_range.end {
                            let s = this.selected_range.start;
                            let e = this.selected_range.end;
                            this.content =
                                (this.content[..s].to_owned() + &this.content[e..]).into();
                            this.selected_range = s..s;
                        } else if this.selected_range.end < this.content.len() {
                            let start = this.selected_range.end;
                            let next = this.content[start..]
                                .char_indices()
                                .nth(1)
                                .map(|(i, _)| start + i)
                                .unwrap_or(this.content.len());
                            this.content =
                                (this.content[..start].to_owned() + &this.content[next..]).into();
                        }
                        this.marked_range = None;
                        cx.notify();
                    }
                    "left" => {
                        if this.selected_range.start < this.selected_range.end {
                            let s = this.selected_range.start;
                            this.selected_range = s..s;
                        } else if this.selected_range.start > 0 {
                            let end = this.selected_range.start;
                            let new_pos = this.content[..end]
                                .char_indices()
                                .last()
                                .map(|(i, _)| i)
                                .unwrap_or(0);
                            this.selected_range = new_pos..new_pos;
                        }
                        cx.notify();
                    }
                    "right" => {
                        if this.selected_range.start < this.selected_range.end {
                            let e = this.selected_range.end;
                            this.selected_range = e..e;
                        } else if this.selected_range.end < this.content.len() {
                            let start = this.selected_range.end;
                            let new_pos = this.content[start..]
                                .char_indices()
                                .nth(1)
                                .map(|(i, _)| start + i)
                                .unwrap_or(this.content.len());
                            this.selected_range = new_pos..new_pos;
                        }
                        cx.notify();
                    }
                    "home" => {
                        this.selected_range = 0..0;
                        cx.notify();
                    }
                    "end" => {
                        let len = this.content.len();
                        this.selected_range = len..len;
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .child(GpuiInputElement { input: cx.entity() })
    }
}

impl Focusable for GpuiTextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
