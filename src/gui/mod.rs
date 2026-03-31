pub mod theme;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver as StdReceiver, TryRecvError};
use std::time::Duration;

use anyhow::{Context as AnyhowContext, Result, anyhow};
use familybook::db;
use familybook::db::dedupe::DupeCandidate;
use familybook::db::events::HistoricalEvent;
use familybook::db::people::PersonLookupRow;
use familybook::db::person_detail::PersonDetail;
use familybook::db::status::StatusPayload;
use familybook::db::tree::{FamilyTree, PedigreeTree};
use familybook::domain::relationship::{RelationshipDraft, RelationshipType};
use familybook::sync::familysearch::FamilySearchClient;
use familybook::sync::oauth::{OAuthCallback, PkceChallenge, parse_oauth_callback_input};
use familybook::sync::queue::SyncProgressEvent;
use familybook::sync::tree_import::TreeImportRequest;
use gpui::{
    App, Application, AssetSource, Bounds, ClipboardItem, Context, CursorStyle,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable,
    FontWeight, GlobalElementId, InspectorElementId, LayoutId, Menu, MenuItem, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Render, ScrollDelta,
    ScrollHandle, ScrollWheelEvent, SharedString, Style, SystemMenuType, TextRun, UTF16Selection,
    UnderlineStyle, UniformListScrollHandle, Window, WindowBounds, WindowOptions, actions, div,
    fill, point, prelude::*, px, relative, rgb, size, uniform_list,
};

/// Asset source that maps `/assets/<rel>` virtual paths to real files under `assets_path`.
/// Used by GPUI's `img()` to load local portrait and media images.
struct FamilybookAssets {
    base: PathBuf,
}

impl AssetSource for FamilybookAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        const APP_ICON_32: &[u8] = include_bytes!("../../assets/icon_32x32.png");
        const APP_ICON_64: &[u8] = include_bytes!("../../assets/icon_32x32@2x.png");

        // Strip leading slash and optional "assets/" prefix so that
        // "/assets/portraits/foo.jpg" resolves to `base/portraits/foo.jpg`.
        let relative = path
            .trim_start_matches('/')
            .strip_prefix("assets/")
            .unwrap_or_else(|| path.trim_start_matches('/'));

        // Built-in app brand icons, always available regardless of assets_path.
        match relative {
            "app/icon_32x32.png" => return Ok(Some(Cow::Borrowed(APP_ICON_32))),
            "app/icon_32x32@2x.png" => return Ok(Some(Cow::Borrowed(APP_ICON_64))),
            _ => {}
        }

        let full = self.base.join(relative);
        match std::fs::read(&full) {
            Ok(data) => Ok(Some(Cow::Owned(data))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
use tokio_util::sync::CancellationToken;

pub(crate) mod i18n;
pub(crate) mod ui;
pub(crate) mod views;

use views::data::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, import_sqlite_from_7z,
    import_sqlite_from_zip, restore_full_zip_archive,
};
use views::person_form::PersonFormState;
use views::settings::{
    FsConfigForm, FsRuntimeConfig, infer_fs_api_base_url_from_identity_urls,
    read_fs_runtime_config_blocking, write_fs_config_file,
};
use views::sync::parse_generation_input;
use views::tree::{GraphLayout, NodePoint, layout_from_sources, pick_save_path};

pub(crate) const NODE_RADIUS: f32 = 42.0;
pub(crate) const H_SPACING: f32 = 180.0;
pub(crate) const V_SPACING: f32 = 188.0;
pub(crate) const MIN_ZOOM: f32 = 0.35;
pub(crate) const MAX_ZOOM: f32 = 2.8;
pub(crate) const NAME_MAX_CHARS: usize = 36;
pub(crate) const NAME_LINE_CHARS: usize = 18;
pub(crate) const SIDEBAR_WIDTH: f32 = 0.0;
pub(crate) const ZED_UI_FONT: &str = "SF Pro Text";
pub(crate) const ZED_MONO_FONT: &str = "SF Mono";
pub(crate) const FS_CONFIG_FILENAME: &str = "env.familysearch.beta";
pub(crate) const FS_CONFIG_LEGACY_FILENAME: &str = ".env.familysearch.beta";
pub(crate) const FS_DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:53682/callback";
actions!(
    familybook_app_menu,
    [
        MenuQuit,
        MenuGoExplorer,
        MenuGoTree,
        MenuGoConnections,
        MenuGoHistorical,
        MenuGoDna,
        MenuGoBook,
        MenuGoSync,
        MenuGoData,
        MenuGoDedupe,
        MenuGoInfo,
        MenuGoSettings,
        MenuReportBug,
        MenuRequestFeature
    ]
);

fn navigate_active_window_to(view: View, cx: &mut App) {
    let target = cx
        .active_window()
        .or_else(|| cx.window_stack().and_then(|stack| stack.into_iter().next()))
        .or_else(|| cx.windows().into_iter().next());

    let Some(window_handle) = target else {
        return;
    };

    cx.defer(move |cx| {
        let _ = cx.update_window(window_handle, |root_view, window, cx| {
            if let Ok(root) = root_view.downcast::<GpuiRoot>() {
                root.update(cx, |root, cx| {
                    root.on_navigate_to(view, window, cx);
                });
            }
        });
    });
}

fn setup_native_app_menu(cx: &mut App) {
    cx.on_action(|_: &MenuQuit, cx| cx.quit());
    cx.on_action(|_: &MenuGoExplorer, cx| navigate_active_window_to(View::Explorer, cx));
    cx.on_action(|_: &MenuGoTree, cx| navigate_active_window_to(View::Tree, cx));
    cx.on_action(|_: &MenuGoConnections, cx| navigate_active_window_to(View::Connections, cx));
    cx.on_action(|_: &MenuGoHistorical, cx| navigate_active_window_to(View::Historical, cx));
    cx.on_action(|_: &MenuGoDna, cx| navigate_active_window_to(View::Dna, cx));
    cx.on_action(|_: &MenuGoBook, cx| navigate_active_window_to(View::Book, cx));
    cx.on_action(|_: &MenuGoSync, cx| navigate_active_window_to(View::Sync, cx));
    cx.on_action(|_: &MenuGoData, cx| navigate_active_window_to(View::Data, cx));
    cx.on_action(|_: &MenuGoDedupe, cx| navigate_active_window_to(View::Dedupe, cx));
    cx.on_action(|_: &MenuGoInfo, cx| navigate_active_window_to(View::Info, cx));
    cx.on_action(|_: &MenuGoSettings, cx| navigate_active_window_to(View::Settings, cx));
    cx.on_action(|_: &MenuReportBug, cx| {
        cx.open_url("https://github.com/wilfredor/familybook/issues/new/choose");
    });
    cx.on_action(|_: &MenuRequestFeature, cx| {
        cx.open_url("https://github.com/wilfredor/familybook/issues/new?labels=enhancement&title=Feature%3A+");
    });

    cx.set_menus(vec![
        Menu {
            name: "FamilyBook".into(),
            items: vec![
                MenuItem::action("Settings", MenuGoSettings),
                MenuItem::separator(),
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action("Quit FamilyBook", MenuQuit),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("Book", MenuGoBook),
                MenuItem::action("Data", MenuGoData),
            ],
        },
        Menu {
            name: "Go".into(),
            items: vec![
                MenuItem::action("People", MenuGoExplorer),
                MenuItem::action("Tree", MenuGoTree),
                MenuItem::action("Relationship", MenuGoConnections),
                MenuItem::action("Events", MenuGoHistorical),
                MenuItem::action("DNA", MenuGoDna),
            ],
        },
        Menu {
            name: "Tools".into(),
            items: vec![
                MenuItem::action("Sync", MenuGoSync),
                MenuItem::action("Duplicates", MenuGoDedupe),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![
                MenuItem::action("Report a bug", MenuReportBug),
                MenuItem::action("Request a feature", MenuRequestFeature),
                MenuItem::separator(),
                MenuItem::action("Information", MenuGoInfo),
            ],
        },
    ]);
}

fn shared_worker_runtime() -> Result<&'static tokio::runtime::Runtime> {
    static WORKER_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

    if let Some(runtime) = WORKER_RUNTIME.get() {
        return Ok(runtime);
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .thread_name("familybook-worker-runtime")
        .enable_all()
        .build()
        .context("create shared async runtime")?;

    let _ = WORKER_RUNTIME.set(runtime);
    WORKER_RUNTIME
        .get()
        .ok_or_else(|| anyhow!("runtime async compartido no disponible"))
}

pub fn run(db_path: PathBuf, assets_path: PathBuf) -> Result<()> {
    run_inner(db_path, assets_path, None)
}

pub fn run_with_error(db_path: PathBuf, assets_path: PathBuf, startup_error: String) -> Result<()> {
    run_inner(db_path, assets_path, Some(startup_error))
}

fn run_inner(db_path: PathBuf, assets_path: PathBuf, startup_error: Option<String>) -> Result<()> {
    Application::new()
        .with_assets(FamilybookAssets {
            base: assets_path.clone(),
        })
        .run(move |cx: &mut App| {
            setup_native_app_menu(cx);
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let db_for_window = db_path.clone();
            let assets_for_window = assets_path.clone();
            let startup_error = startup_error.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |_, cx| {
                    let db_path = db_for_window.clone();
                    let assets_path = assets_for_window.clone();
                    let startup_error = startup_error.clone();
                    cx.new(move |cx| GpuiRoot::new(db_path, assets_path, startup_error.clone(), cx))
                },
            )
            .map(|_| ())
            .unwrap_or_else(|err| {
                eprintln!("open gpui window failed: {err}");
            });
            // Quit the process when the last window is closed
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeLevel {
    Info,
    Error,
}

#[derive(Debug, Clone)]
pub(crate) struct Notice {
    pub(crate) level: NoticeLevel,
    pub(crate) message: String,
}

impl Notice {
    fn info(message: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Info,
            message: message.into(),
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Error,
            message: message.into(),
        }
    }
}

pub(crate) const ITEMS_PER_PAGE: usize = 30;

// ---------------------------------------------------------------------------
// Minimal TextInput widget for gpUI 0.2.2
// ---------------------------------------------------------------------------

pub(crate) struct GpuiTextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: std::ops::Range<usize>,
    selection_reversed: bool,
    marked_range: Option<std::ops::Range<usize>>,
    last_layout: Option<gpui::ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
}

impl GpuiTextInput {
    fn new(cx: &mut Context<Self>, placeholder: impl Into<String>) -> Self {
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

    fn index_for_mouse_position(&self, position: gpui::Point<Pixels>) -> usize {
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

    fn content(&self) -> &str {
        &self.content
    }

    fn clear(&mut self) {
        self.content = "".into();
        self.selected_range = 0..0;
        self.marked_range = None;
    }

    fn set_content(&mut self, value: impl Into<String>) {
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

        self.content =
            (self.content[0..start].to_owned() + new_text + &self.content[end..]).into();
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

        self.content =
            (self.content[0..start].to_owned() + new_text + &self.content[end..]).into();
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

/// Inner element that shapes and paints text with proper cursor/selection quads.
/// Follows the pattern from the official GPUI `examples/input.rs`.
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
    fn into_element(self) -> Self { self }
}

impl gpui::Element for GpuiInputElement {
    type RequestLayoutState = ();
    type PrepaintState = InputPrepaintState;

    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }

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
                TextRun { len: marked_range.start, ..run.clone() },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun { len: display_text.len() - marked_range.end, ..run },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let line = window.text_system().shape_line(display_text, font_size, &runs, None);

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
                        point(bounds.left() + line.x_for_index(selected_range.start), bounds.top()),
                        point(bounds.left() + line.x_for_index(selected_range.end), bounds.bottom()),
                    ),
                    tokens.colors.accent.subtle,
                )),
                None,
            )
        };

        InputPrepaintState { line: Some(line), cursor: cursor_quad, selection }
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
            line.paint(bounds.origin, window.line_height(), window, cx).ok();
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
        let ctrl_height = tokens.density.control_height.sm; // 24.0
        let line_height = tokens.typography.line_height.tight; // 14.0
        let vert_pad = (ctrl_height - line_height) / 2.0; // 5.0

        div()
            .key_context("TextInput")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .w_full()
            .h(px(ctrl_height))
            .px_2()
            .py(px(vert_pad))
            .rounded(px(tokens.density.radius.sm))
            .font_family(tokens.typography.family.ui)
            .text_size(px(tokens.typography.size.sm))
            .line_height(px(line_height))
            .border_1()
            .border_color(if is_focused { colors.border.focus } else { colors.border.default })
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
                                let s = this.selected_range.start;
                                let e = this.selected_range.end;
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

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Explorer,
    Tree,
    Connections,
    Dna,
    Historical,
    Dedupe,
    Sync,
    Data,
    Book,
    Info,
    Settings,
}

impl View {
    fn label(self) -> &'static str {
        match self {
            View::Explorer => "People",
            View::Tree => "Tree",
            View::Connections => "Relationship",
            View::Dna => "ADN",
            View::Historical => "Events",
            View::Dedupe => "Duplicates",
            View::Sync => "Sync",
            View::Data => "Data",
            View::Book => "Book",
            View::Info => "Information",
            View::Settings => "Settings",
        }
    }
}

/// Views in keyboard-shortcut order (cmd+1 … cmd+9)
pub(crate) const NAV_VIEWS: [View; 11] = [
    View::Explorer,    // cmd+1
    View::Tree,        // cmd+2
    View::Connections, // cmd+3
    View::Historical,  // cmd+4
    View::Dna,         // cmd+5
    View::Book,        // cmd+6
    View::Sync,        // cmd+7
    View::Data,        // cmd+8
    View::Dedupe,      // cmd+9
    View::Info,
    View::Settings,
];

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

#[derive(Debug, Clone)]
pub(crate) enum FsAuthEvent {
    Success { username: Option<String> },
    Failed(String),
}

#[derive(Debug, Clone)]
struct PeopleLookupSnapshot {
    people: Vec<PersonLookupRow>,
    root_person_id: Option<String>,
}

#[derive(Debug)]
struct TreeLoadSnapshot {
    root_person_id: String,
    family_tree: Option<Arc<FamilyTree>>,
    pedigree: Option<Arc<PedigreeTree>>,
}

#[derive(Debug)]
struct SyncSnapshot {
    runs: Vec<familybook::db::sync::SyncRun>,
    queue_count: usize,
    stub_count: i64,
    fs_connected: bool,
    fs_username: Option<String>,
}

#[derive(Debug)]
struct PersonDetailSnapshot {
    detail: Option<Arc<PersonDetail>>,
    media: Vec<familybook::db::media::MediaItemRow>,
    notes: Vec<familybook::db::media::PersonNoteRow>,
    sources: Vec<familybook::db::media::PersonSourceRow>,
    memories: Vec<familybook::db::media::PersonMemoryRow>,
    timeline: Vec<familybook::db::timeline::TimelineEntry>,
}

#[derive(Debug)]
struct FsSessionSnapshot {
    token: Option<String>,
    username: Option<String>,
}

impl FsSessionSnapshot {
    fn is_connected(&self) -> bool {
        self.token
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| !value.is_empty())
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PendingFsAuth {
    pub(crate) config: FsRuntimeConfig,
    pub(crate) pkce: PkceChallenge,
}

/// State for the "Link existing person" panel in the Relationship section.
#[derive(Debug, Clone)]
pub(crate) struct RelLinkMode {
    /// ID of the current person (the one receiving the new link).
    pub current_pid: String,
    /// Type of link to create: "parent", "spouse", "child".
    pub link_type: String,
    /// Etiqueta legible para el encabezado del panel.
    pub link_type_label: String,
}

/// Inline validation state for the person edit form.
#[derive(Debug, Clone, Default)]
pub(crate) struct PersonEditValidation {
    pub blocking: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct GpuiRoot {
    pub(crate) db_path: PathBuf,
    pub(crate) assets_path: PathBuf,
    pub(crate) person_lookup: Vec<PersonLookupRow>,
    pub(crate) root_person_id: String,
    pub(crate) selected_person_id: Option<String>,
    pub(crate) family_tree: Option<Arc<FamilyTree>>,
    pub(crate) pedigree: Option<Arc<PedigreeTree>>,
    pub(crate) layout: Option<GraphLayout>,

    pub(crate) zoom: f32,
    pub(crate) pan_x: f32,
    pub(crate) pan_y: f32,
    pub(crate) tree_w: f32,
    pub(crate) tree_h: f32,
    pub(crate) hand_tool_enabled: bool,
    pub(crate) dragging: bool,
    pub(crate) drag_moved: bool,
    pub(crate) drag_button: Option<MouseButton>,
    pub(crate) drag_start_cursor: Option<gpui::Point<Pixels>>,
    pub(crate) drag_start_pan_x: f32,
    pub(crate) drag_start_pan_y: f32,

    // Pan animation (smooth easing when tree reloads or siblings expand)
    pub(crate) pan_target_x: f32,
    pub(crate) pan_target_y: f32,
    pub(crate) pan_animating: bool,

    pub(crate) scroll_handle: ScrollHandle,
    pub(crate) sync_log_scroll_handle: UniformListScrollHandle,
    pub(crate) notice: Option<Notice>,

    pub(crate) active_view: View,
    pub(crate) people_lookup_loading: bool,
    pub(crate) tree_loading: bool,
    // Explorer
    pub(crate) person_detail: Option<Arc<PersonDetail>>,
    pub(crate) person_detail_loading: bool,
    pub(crate) person_nav_history: Vec<String>, // stack of previous person IDs for back navigation
    pub(crate) person_edit_mode: bool,
    pub(crate) person_edit_input_name: Entity<GpuiTextInput>,
    pub(crate) person_edit_gender: String,
    pub(crate) person_edit_input_birth_date: Entity<GpuiTextInput>,
    pub(crate) person_edit_input_birth_place: Entity<GpuiTextInput>,
    pub(crate) person_edit_input_death_date: Entity<GpuiTextInput>,
    pub(crate) person_edit_input_death_place: Entity<GpuiTextInput>,
    pub(crate) person_media: Vec<familybook::db::media::MediaItemRow>,
    pub(crate) person_notes: Vec<familybook::db::media::PersonNoteRow>,
    pub(crate) person_sources: Vec<familybook::db::media::PersonSourceRow>,
    pub(crate) person_memories: Vec<familybook::db::media::PersonMemoryRow>,
    pub(crate) person_timeline: Vec<familybook::db::timeline::TimelineEntry>,
    pub(crate) people_page: usize,
    pub(crate) person_media_page: usize,
    pub(crate) person_media_filter: u8, // 0=all, 1=image, 2=document, 3=audio, 4=video
    pub(crate) person_media_selected_key: Option<String>,
    pub(crate) people_last_filter: String,
    pub(crate) auto_edit_after_load: bool,
    // Historical
    pub(crate) historical_events: Vec<HistoricalEvent>,
    pub(crate) historical_page: usize,
    pub(crate) historical_loaded: bool,
    pub(crate) historical_loading: bool,
    pub(crate) historical_form_show: bool,
    pub(crate) historical_form_scope: String,
    pub(crate) historical_input_title: Entity<GpuiTextInput>,
    pub(crate) historical_input_start_year: Entity<GpuiTextInput>,
    pub(crate) historical_input_end_year: Entity<GpuiTextInput>,
    pub(crate) historical_input_desc: Entity<GpuiTextInput>,
    pub(crate) historical_input_source_url: Entity<GpuiTextInput>,
    pub(crate) historical_input_match_terms: Entity<GpuiTextInput>,
    pub(crate) historical_sync_loading: bool,
    pub(crate) historical_sync_progress: Option<(usize, usize)>, // (processed, total)
    pub(crate) historical_sync_input_year_from: Entity<GpuiTextInput>,
    pub(crate) historical_sync_input_year_to: Entity<GpuiTextInput>,
    pub(crate) historical_sync_input_country: Entity<GpuiTextInput>,
    // Dedupe
    pub(crate) dedupe_candidates: Vec<DupeCandidate>,
    pub(crate) dedupe_page: usize,
    pub(crate) dedupe_loaded: bool,
    pub(crate) dedupe_loading: bool,
    // Status (for Info view)
    pub(crate) db_status: Option<StatusPayload>,
    pub(crate) db_status_loading: bool,

    // Connections view
    pub(crate) conn_source_id: Option<String>,
    pub(crate) conn_target_id: Option<String>,
    pub(crate) conn_source_page: usize,
    pub(crate) conn_target_page: usize,
    pub(crate) conn_result: Option<Arc<familybook::db::connection::ConnectionView>>,
    pub(crate) conn_loading: bool,
    pub(crate) conn_source_input: Entity<GpuiTextInput>,
    pub(crate) conn_target_input: Entity<GpuiTextInput>,
    // Hub (multi-person) connections sub-mode
    pub(crate) conn_hub_mode: bool,
    pub(crate) conn_hub_id: Option<String>,
    pub(crate) conn_hub_people: Vec<String>,
    pub(crate) conn_hub_result: Option<Arc<Vec<familybook::db::connection::MultiConnectionEntry>>>,
    pub(crate) conn_hub_loading: bool,
    pub(crate) conn_hub_person_page: usize,
    pub(crate) conn_hub_add_page: usize,
    pub(crate) conn_hub_person_input: Entity<GpuiTextInput>,
    pub(crate) conn_hub_add_input: Entity<GpuiTextInput>,

    // Book view
    pub(crate) book_markdown: Option<String>,
    pub(crate) book_loaded: bool,
    pub(crate) book_loading: bool,

    // Sync view
    pub(crate) sync_runs: Vec<familybook::db::sync::SyncRun>,
    pub(crate) sync_queue_count: usize,
    pub(crate) sync_stub_count: i64,
    pub(crate) sync_loaded: bool,
    pub(crate) sync_loading: bool,
    pub(crate) sync_running: bool,
    pub(crate) syncing_person_ids: std::collections::HashSet<String>,
    pub(crate) sync_worker_mode: Option<FsWorkerMode>,
    pub(crate) sync_progress_completed: u32,
    pub(crate) sync_progress_total: u32,
    pub(crate) sync_progress_detail: String,
    pub(crate) sync_log: Vec<SyncLogEntry>,
    pub(crate) sync_log_next_id: u64,
    pub(crate) sync_log_autoscroll: bool,
    pub(crate) sync_progress_rx: Option<StdReceiver<SyncProgressEvent>>,
    pub(crate) sync_cancel_token: Option<CancellationToken>,
    pub(crate) sync_poller_running: bool,
    pub(crate) sync_input_root: Entity<GpuiTextInput>,
    pub(crate) sync_input_ancestors: Entity<GpuiTextInput>,
    pub(crate) sync_input_collateral: Entity<GpuiTextInput>,
    pub(crate) sync_input_descendants: Entity<GpuiTextInput>,

    // FamilySearch settings
    pub(crate) fs_config_loaded: bool,
    pub(crate) fs_connected: bool,
    pub(crate) fs_username: Option<String>,
    pub(crate) fs_config_path: PathBuf,
    pub(crate) fs_input_client_id: Entity<GpuiTextInput>,
    pub(crate) fs_input_authorization_url: Entity<GpuiTextInput>,
    pub(crate) fs_input_token_url: Entity<GpuiTextInput>,
    pub(crate) fs_input_redirect_uri: Entity<GpuiTextInput>,
    pub(crate) fs_input_callback_url: Entity<GpuiTextInput>,
    pub(crate) settings_root_input: Entity<GpuiTextInput>,
    pub(crate) fs_pending_auth: Option<PendingFsAuth>,
    pub(crate) fs_auth_in_progress: bool,
    pub(crate) fs_auth_rx: Option<StdReceiver<FsAuthEvent>>,
    pub(crate) fs_auth_poller_running: bool,
    pub(crate) fs_callback_rx:
        Option<StdReceiver<familybook::sync::oauth_server::OAuthCallbackResult>>,
    pub(crate) fs_auto_callback_received: bool,
    pub(crate) fs_pending_auth_started: Option<std::time::Instant>,

    // Tree view
    pub(crate) pedigree_depth: usize,

    // DNA view
    pub(crate) dna_person_id: Option<String>,
    pub(crate) dna_person_picker_open: bool,
    pub(crate) dna_person_search: Entity<GpuiTextInput>,
    pub(crate) dna_summary: Option<familybook::db::dna::DnaSummary>,
    pub(crate) dna_ethnicity: Option<familybook::db::dna::DnaEthnicityResponse>,
    pub(crate) dna_matches: Option<familybook::db::dna::DnaMatchesResponse>,
    pub(crate) dna_painter: Option<familybook::db::dna::DnaPainterResponse>,
    pub(crate) dna_haplogroups: Option<familybook::db::dna::DnaHaplogroupsResponse>,
    pub(crate) dna_traits: Option<familybook::db::dna::DnaTraitsResponse>,
    pub(crate) dna_tab: u8,
    pub(crate) dna_loaded: bool,
    pub(crate) dna_loading: bool,

    pub(crate) search_input: Entity<GpuiTextInput>,
    pub(crate) tree_search_input: Entity<GpuiTextInput>,

    // Person form modal (Etapa 5)
    pub(crate) person_form: Option<PersonFormState>,
    pub(crate) pf_given_name: Entity<GpuiTextInput>,
    pub(crate) pf_surname: Entity<GpuiTextInput>,
    pub(crate) pf_birth_date: Entity<GpuiTextInput>,
    pub(crate) pf_birth_place: Entity<GpuiTextInput>,
    pub(crate) pf_death_date: Entity<GpuiTextInput>,
    pub(crate) pf_death_place: Entity<GpuiTextInput>,

    // Confirmaciones de borrado
    /// person_id pending confirmation to delete the person
    pub(crate) person_delete_confirm: Option<String>,
    /// (person_id, relation_type, related_person_id) pending confirmation to delete a link
    pub(crate) rel_delete_confirm: Option<(String, String, String)>,
    /// automatic backup pending confirmation to restore
    pub(crate) auto_backup_restore_confirm: Option<PathBuf>,

    // Link existing person (autocomplete in Relationship)
    pub(crate) rel_link_mode: Option<RelLinkMode>,
    pub(crate) rel_link_input: Entity<GpuiTextInput>,

    // Inline validation for person edit form
    pub(crate) person_edit_validation: PersonEditValidation,

    // Tree node inline add menu
    pub(crate) node_add_menu_open: Option<String>,

    // Sibling expansion in tree
    pub(crate) expanded_siblings: std::collections::HashSet<String>,
    pub(crate) siblings_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,

    // Auto-enrich: tracks the root person for which we already triggered a background
    // stub-sync, so we don't re-trigger it on every subsequent tree reload.
    pub(crate) last_auto_enriched_root: Option<String>,

    // Theme (wired to Cmd+Shift+L / Ctrl+Shift+L toggle)
    pub(crate) theme: crate::gui::theme::AppTheme,
    pub(crate) theme_combo_open: bool,

    // Language
    pub(crate) lang: i18n::Lang,
    pub(crate) lang_combo_open: bool,
}

impl GpuiRoot {
    fn new(
        db_path: PathBuf,
        assets_path: PathBuf,
        startup_error: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        // Load persisted language preference from DB metadata.
        let initial_lang = db::open_connection(&db_path)
            .ok()
            .and_then(|conn| {
                conn.query_row(
                    "SELECT value FROM metadata WHERE key = 'ui_lang' LIMIT 1",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .ok()
            })
            .map(|code| i18n::Lang::from_code(&code))
            .unwrap_or_default();

        let search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search person..."));
        let dna_person_search = cx.new(|cx| GpuiTextInput::new(cx, "Search living person..."));
        let tree_search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search root by name or ID"));
        let pf_given_name = cx.new(|cx| GpuiTextInput::new(cx, "Given name(s)..."));
        let pf_surname = cx.new(|cx| GpuiTextInput::new(cx, "Surname(s)..."));
        let pf_birth_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · MAR 1935 · 1935 · ABT 1920"));
        let pf_birth_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let pf_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960 · BEF 1980"));
        let pf_death_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let conn_source_input = cx.new(|cx| GpuiTextInput::new(cx, "Filtrar..."));
        let conn_target_input = cx.new(|cx| GpuiTextInput::new(cx, "Filtrar..."));
        let conn_hub_person_input = cx.new(|cx| GpuiTextInput::new(cx, "Search hub person..."));
        let conn_hub_add_input = cx.new(|cx| GpuiTextInput::new(cx, "Search person to add..."));
        let historical_input_title = cx.new(|cx| GpuiTextInput::new(cx, "Event title..."));
        let historical_input_start_year = cx.new(|cx| GpuiTextInput::new(cx, "Start year..."));
        let historical_input_end_year = cx.new(|cx| GpuiTextInput::new(cx, "End year..."));
        let historical_input_desc = cx.new(|cx| GpuiTextInput::new(cx, "Description..."));
        let historical_input_source_url = cx.new(|cx| GpuiTextInput::new(cx, "Source URL..."));
        let historical_input_match_terms =
            cx.new(|cx| GpuiTextInput::new(cx, "Terms (comma-separated)..."));
        let historical_sync_input_year_from = cx.new(|cx| GpuiTextInput::new(cx, "1900"));
        let historical_sync_input_year_to =
            cx.new(|cx| GpuiTextInput::new(cx, &db::events::utc_now()[0..4]));
        let historical_sync_input_country = cx.new(|cx| GpuiTextInput::new(cx, "Venezuela"));
        let person_edit_input_name = cx.new(|cx| GpuiTextInput::new(cx, "Name"));
        let person_edit_input_birth_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1920"));
        let person_edit_input_birth_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let person_edit_input_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960"));
        let person_edit_input_death_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let fs_input_client_id = cx.new(|cx| GpuiTextInput::new(cx, "Client ID"));
        let fs_input_authorization_url = cx.new(|cx| GpuiTextInput::new(cx, "Authorization URL"));
        let fs_input_token_url = cx.new(|cx| GpuiTextInput::new(cx, "Token URL"));
        let fs_input_redirect_uri = cx.new(|cx| GpuiTextInput::new(cx, "Redirect URI"));
        let fs_input_callback_url =
            cx.new(|cx| GpuiTextInput::new(cx, "Paste the final URL or code=...&state=..."));
        let settings_root_input =
            cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (local, e.g. KW7S-BBQ)"));
        let sync_input_root = cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (FamilySearch)"));
        let sync_input_ancestors = cx.new(|cx| GpuiTextInput::new(cx, "4"));
        let sync_input_collateral = cx.new(|cx| GpuiTextInput::new(cx, "2"));
        let sync_input_descendants = cx.new(|cx| GpuiTextInput::new(cx, "3"));
        let mut this = Self {
            db_path,
            assets_path,
            person_lookup: Vec::new(),
            root_person_id: String::new(),
            selected_person_id: None,
            family_tree: None,
            pedigree: None,
            layout: None,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            tree_w: 0.0,
            tree_h: 0.0,
            hand_tool_enabled: false,
            dragging: false,
            drag_moved: false,
            drag_button: None,
            drag_start_cursor: None,
            drag_start_pan_x: 0.0,
            drag_start_pan_y: 0.0,
            pan_target_x: 0.0,
            pan_target_y: 0.0,
            pan_animating: false,
            scroll_handle: ScrollHandle::new(),
            sync_log_scroll_handle: UniformListScrollHandle::new(),
            notice: startup_error.map(Notice::error),
            active_view: View::Explorer,
            people_lookup_loading: false,
            tree_loading: false,
            person_detail: None,
            person_detail_loading: false,
            person_nav_history: Vec::new(),
            person_edit_mode: false,
            person_edit_input_name,
            person_edit_gender: "U".to_string(),
            person_edit_input_birth_date,
            person_edit_input_birth_place,
            person_edit_input_death_date,
            person_edit_input_death_place,
            person_media: Vec::new(),
            person_notes: Vec::new(),
            person_sources: Vec::new(),
            person_memories: Vec::new(),
            person_timeline: Vec::new(),
            people_page: 0,
            person_media_page: 0,
            person_media_filter: 0,
            person_media_selected_key: None,
            people_last_filter: String::new(),
            auto_edit_after_load: false,
            historical_events: Vec::new(),
            historical_page: 0,
            historical_loaded: false,
            historical_loading: false,
            historical_form_show: false,
            historical_form_scope: "global".to_string(),
            historical_input_title,
            historical_input_start_year,
            historical_input_end_year,
            historical_input_desc,
            historical_input_source_url,
            historical_input_match_terms,
            historical_sync_loading: false,
            historical_sync_progress: None,
            historical_sync_input_year_from,
            historical_sync_input_year_to,
            historical_sync_input_country,
            dedupe_candidates: Vec::new(),
            dedupe_page: 0,
            dedupe_loaded: false,
            dedupe_loading: false,
            db_status: None,
            db_status_loading: false,
            conn_source_id: None,
            conn_target_id: None,
            conn_source_page: 0,
            conn_target_page: 0,
            conn_result: None,
            conn_loading: false,
            conn_source_input,
            conn_target_input,
            conn_hub_mode: false,
            conn_hub_id: None,
            conn_hub_people: Vec::new(),
            conn_hub_result: None,
            conn_hub_loading: false,
            conn_hub_person_page: 0,
            conn_hub_add_page: 0,
            conn_hub_person_input,
            conn_hub_add_input,
            book_markdown: None,
            book_loaded: false,
            book_loading: false,
            sync_runs: Vec::new(),
            sync_queue_count: 0,
            sync_stub_count: 0,
            sync_loaded: false,
            sync_loading: false,
            sync_running: false,
            syncing_person_ids: std::collections::HashSet::new(),
            sync_worker_mode: None,
            sync_progress_completed: 0,
            sync_progress_total: 0,
            sync_progress_detail: String::new(),
            sync_log: Vec::new(),
            sync_log_next_id: 1,
            sync_log_autoscroll: true,
            sync_progress_rx: None,
            sync_cancel_token: None,
            sync_poller_running: false,
            sync_input_root,
            sync_input_ancestors,
            sync_input_collateral,
            sync_input_descendants,
            fs_config_loaded: false,
            fs_connected: false,
            fs_username: None,
            fs_config_path: PathBuf::from(FS_CONFIG_FILENAME),
            fs_input_client_id,
            fs_input_authorization_url,
            fs_input_token_url,
            fs_input_redirect_uri,
            fs_input_callback_url,
            settings_root_input,
            fs_pending_auth: None,
            fs_auth_in_progress: false,
            fs_auth_rx: None,
            fs_auth_poller_running: false,
            fs_callback_rx: None,
            fs_auto_callback_received: false,
            fs_pending_auth_started: None,
            pedigree_depth: 8,
            dna_person_id: None,
            dna_person_picker_open: false,
            dna_person_search,
            dna_summary: None,
            dna_ethnicity: None,
            dna_matches: None,
            dna_painter: None,
            dna_haplogroups: None,
            dna_traits: None,
            dna_tab: 0,
            dna_loaded: false,
            dna_loading: false,
            search_input,
            tree_search_input,
            person_form: None,
            pf_given_name,
            pf_surname,
            pf_birth_date,
            pf_birth_place,
            pf_death_date,
            pf_death_place,
            person_delete_confirm: None,
            rel_delete_confirm: None,
            auto_backup_restore_confirm: None,
            rel_link_mode: None,
            rel_link_input: cx.new(|cx| GpuiTextInput::new(cx, "Search by name...")),
            person_edit_validation: PersonEditValidation::default(),
            node_add_menu_open: None,
            expanded_siblings: std::collections::HashSet::new(),
            siblings_cache: std::collections::HashMap::new(),
            last_auto_enriched_root: None,
            theme: crate::gui::theme::AppTheme::new(crate::gui::theme::ThemeMode::Dark),
            theme_combo_open: false,
            lang: initial_lang,
            lang_combo_open: false,
        };

        cx.set_global(crate::gui::theme::ThemeMode::Dark);
        cx.set_global(this.theme.clone());

        if let Err(err) = ensure_assets_path(&this.assets_path) {
            this.notice = Some(Notice::error(format!("prepare assets: {err:#}")));
        }

        this.sync_input_ancestors.update(cx, |input, _| {
            input.set_content("4");
        });
        this.sync_input_collateral.update(cx, |input, _| {
            input.set_content("2");
        });
        this.sync_input_descendants.update(cx, |input, _| {
            input.set_content("3");
        });
        if !this.root_person_id.trim().is_empty() {
            let root = this.root_person_id.clone();
            this.sync_input_root.update(cx, |input, _| {
                input.set_content(root);
            });
        }
        this.load_people_lookup_async(true, cx);

        this
    }

    fn load_people_lookup(&mut self) -> Result<()> {
        let snapshot =
            Self::load_people_lookup_snapshot(&self.db_path, Some(self.root_person_id.as_str()))?;
        self.person_lookup = snapshot.people;
        if let Some(root) = snapshot.root_person_id {
            self.root_person_id = root.clone();
            self.selected_person_id = Some(root);
        }
        Ok(())
    }

    fn load_people_lookup_snapshot(
        db_path: &Path,
        preferred_root: Option<&str>,
    ) -> Result<PeopleLookupSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let people = db::people::list_people_lookup(&conn).context("list people lookup")?;
        let default_root: Option<String> = conn
            .query_row(
                "SELECT value FROM metadata WHERE key = 'default_root_person_id' LIMIT 1",
                [],
                |row| row.get(0),
            )
            .ok();

        let has_person =
            |person_id: &str| people.iter().any(|person| person.person_id == person_id);
        let preferred = preferred_root
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_uppercase())
            .filter(|value| has_person(value));
        let fallback = default_root
            .map(|value| value.trim().to_uppercase())
            .filter(|value| !value.is_empty())
            .filter(|value| has_person(value));
        let root_person_id = preferred
            .or(fallback)
            .or_else(|| people.first().map(|person| person.person_id.clone()));

        Ok(PeopleLookupSnapshot {
            people,
            root_person_id,
        })
    }

    fn load_people_lookup_async(&mut self, reload_tree_after: bool, cx: &mut Context<Self>) {
        if self.people_lookup_loading {
            return;
        }
        self.people_lookup_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        let current_root = self.root_person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            Self::load_people_lookup_snapshot(&db_path, Some(current_root.as_str()))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.people_lookup_loading = false;
                        match result {
                            Ok(snapshot) => {
                                let previous_root = this.root_person_id.clone();
                                this.person_lookup = snapshot.people;
                                if let Some(root) = snapshot.root_person_id {
                                    // Track whether this is the very first load (no selection yet
                                    // and nobody being viewed) so we can navigate to root once.
                                    let is_initial = this.selected_person_id.is_none()
                                        && this.person_detail.is_none()
                                        && !this.person_detail_loading;
                                    this.root_person_id = root.clone();
                                    if this.selected_person_id.is_none() {
                                        this.selected_person_id = Some(root.clone());
                                    }
                                    this.sync_input_root.update(cx, |input, _| {
                                        input.set_content(root.clone());
                                    });
                                    this.settings_root_input.update(cx, |input, _| {
                                        input.set_content(root.clone());
                                    });
                                    if reload_tree_after
                                        || this.layout.is_none()
                                        || previous_root != this.root_person_id
                                    {
                                        // Never navigate from within a background tree reload —
                                        // pass false so load_tree_for_root_async only updates the
                                        // layout without touching the explorer's current person.
                                        this.load_tree_for_root_async(root.clone(), false, cx);
                                    }
                                    // Navigate to root only on initial app load.
                                    if is_initial {
                                        this.load_person_detail_for_id(root, cx);
                                    }
                                }
                            }
                            Err(err) => this.set_error(format!("load people: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    fn load_tree_for_root(&mut self, root_id: String) -> Result<()> {
        let normalized_root = root_id.trim().to_uppercase();
        let snapshot =
            Self::load_tree_snapshot(&self.db_path, &normalized_root, self.pedigree_depth as u32)?;
        self.family_tree = snapshot.family_tree;
        self.pedigree = snapshot.pedigree;
        self.layout = layout_from_sources(
            self.pedigree.as_ref(),
            self.family_tree.as_ref(),
            &self.siblings_cache,
        );
        self.root_person_id = snapshot.root_person_id.clone();
        self.selected_person_id = Some(snapshot.root_person_id);
        Ok(())
    }

    fn load_tree_snapshot(db_path: &Path, root_id: &str, depth: u32) -> Result<TreeLoadSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let family_tree = db::tree::get_tree_family(&conn, root_id)
            .context("query family tree")?
            .map(Arc::new);
        let pedigree = db::tree::get_pedigree(&conn, root_id, depth)
            .context("query pedigree")?
            .map(Arc::new);

        Self::persist_default_root_person_id_value(db_path, root_id)?;
        Ok(TreeLoadSnapshot {
            root_person_id: root_id.to_string(),
            family_tree,
            pedigree,
        })
    }

    fn load_tree_for_root_async(
        &mut self,
        root_id: String,
        load_person_detail: bool,
        cx: &mut Context<Self>,
    ) {
        let normalized_root = root_id.trim().to_uppercase();
        if normalized_root.is_empty() {
            self.set_error("Invalid root ID: empty.");
            cx.notify();
            return;
        }

        self.tree_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        let depth = self.pedigree_depth as u32;
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let root_for_query = normalized_root.clone();
                    let result =
                        cx.background_executor()
                            .spawn(async move {
                                Self::load_tree_snapshot(&db_path, &root_for_query, depth)
                            })
                            .await;

                    this.update(&mut cx, |this, cx| {
                        this.tree_loading = false;
                        match result {
                            Ok(snapshot) => {
                                let root = snapshot.root_person_id.clone();
                                this.family_tree = snapshot.family_tree;
                                this.pedigree = snapshot.pedigree;
                                this.expanded_siblings.clear();
                                this.siblings_cache.clear();
                                this.layout = layout_from_sources(
                                    this.pedigree.as_ref(),
                                    this.family_tree.as_ref(),
                                    &this.siblings_cache,
                                );
                                this.root_person_id = root.clone();
                                this.animate_pan_to(0.0, 0.0, cx);
                                // Automatically enrich any stub nodes visible in this tree
                                // layout (parents, spouses, children, siblings) by syncing
                                // them from FamilySearch in the background.
                                let root_for_enrich = root.clone();
                                this.enqueue_and_auto_sync_layout_stubs(&root_for_enrich, cx);
                                this.sync_input_root.update(cx, |input, _| {
                                    input.set_content(root.clone());
                                });
                                this.settings_root_input.update(cx, |input, _| {
                                    input.set_content(root.clone());
                                });
                                // Only navigate to root if the caller signalled intent
                                // (selected_person_id already set to this root) or if
                                // there is no selection yet (initial load).
                                let should_navigate = load_person_detail
                                    && (this.selected_person_id.is_none()
                                        || this.selected_person_id.as_deref()
                                            == Some(root.as_str()));
                                if this.selected_person_id.is_none() {
                                    this.selected_person_id = Some(root.clone());
                                }
                                if should_navigate {
                                    this.load_person_detail_for_id(root, cx);
                                }
                            }
                            Err(err) => {
                                this.set_error(format!("load tree for {normalized_root}: {err:#}"))
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    fn persist_default_root_person_id_value(db_path: &Path, root_person_id: &str) -> Result<()> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('default_root_person_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [root_person_id],
        )
        .context("upsert metadata.default_root_person_id")?;
        Ok(())
    }

    fn apply_root_from_settings(&mut self, cx: &mut Context<Self>) {
        let requested_root = self
            .settings_root_input
            .read(cx)
            .content()
            .trim()
            .to_uppercase();
        if requested_root.is_empty() {
            self.set_error("Invalid root ID: enter a Person ID.");
            cx.notify();
            return;
        }

        if !self
            .person_lookup
            .iter()
            .any(|person| person.person_id == requested_root)
        {
            self.set_error(format!(
                "Invalid root ID: '{requested_root}' does not exist in the local database."
            ));
            cx.notify();
            return;
        }

        self.selected_person_id = Some(requested_root.clone());
        self.load_tree_for_root_async(requested_root.clone(), true, cx);
        self.set_info(format!("Changing tree root to {requested_root}..."));
        cx.notify();
    }

    fn set_error(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice::error(message));
    }

    fn set_info(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice::info(message));
    }

    fn set_theme_mode(&mut self, mode: crate::gui::theme::ThemeMode, cx: &mut Context<Self>) {
        self.theme.set_mode(mode);
        self.theme_combo_open = false;
        cx.set_global(self.theme.mode);
        cx.update_global::<crate::gui::theme::AppTheme, _>(|theme, _| {
            theme.set_mode(mode);
        });
    }

    fn cycle_theme_mode(&mut self, cx: &mut Context<Self>) {
        let next = self.theme.mode.next();
        self.set_theme_mode(next, cx);
    }

    fn set_lang(&mut self, lang: i18n::Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.lang_combo_open = false;
        let db_path = self.db_path.clone();
        cx.background_executor()
            .spawn(async move {
                if let Ok(conn) = db::open_connection(&db_path) {
                    let _ = conn.execute(
                        "INSERT INTO metadata(key, value) VALUES('ui_lang', ?1)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        [lang.code()],
                    );
                }
            })
            .detach();
        cx.notify();
    }

    fn half_w(&self) -> f32 {
        if self.tree_w > 0.0 {
            self.tree_w * 0.5
        } else {
            600.0
        }
    }

    fn half_h(&self) -> f32 {
        if self.tree_h > 0.0 {
            self.tree_h * 0.5
        } else {
            400.0
        }
    }

    fn world_to_scene(&self, world: NodePoint) -> NodePoint {
        NodePoint::new(
            self.half_w() + self.pan_x + world.x * self.zoom,
            self.half_h() + self.pan_y + world.y * self.zoom,
        )
    }

    fn scene_point_from_window_position(
        &self,
        window_pos: gpui::Point<Pixels>,
    ) -> Option<NodePoint> {
        let bounds = self.scroll_handle.bounds();
        if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
            return None;
        }
        if !bounds.contains(&window_pos) {
            return None;
        }
        let local = window_pos - bounds.origin;
        Some(NodePoint::new(f32::from(local.x), f32::from(local.y)))
    }

    fn viewport_center_scene_point(&self) -> NodePoint {
        NodePoint::new(self.half_w(), self.half_h())
    }

    fn apply_zoom(&mut self, factor: f32, scene_focus: Option<NodePoint>) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() <= f32::EPSILON {
            return;
        }

        let focus = scene_focus.unwrap_or_else(|| self.viewport_center_scene_point());
        let hw = self.half_w();
        let hh = self.half_h();
        let world_x = (focus.x - hw - self.pan_x) / old_zoom;
        let world_y = (focus.y - hh - self.pan_y) / old_zoom;

        self.zoom = new_zoom;
        self.pan_x = focus.x - hw - world_x * new_zoom;
        self.pan_y = focus.y - hh - world_y * new_zoom;
    }

    fn export_svg(&mut self) -> Result<()> {
        let Some(path) = pick_save_path("familybook-tree.svg") else {
            return Ok(());
        };

        crate::tree_export::export_svg(self.pedigree.as_ref(), self.family_tree.as_ref(), &path)
            .with_context(|| format!("exportar svg {}", path.display()))?;

        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_svg_exported, path.display()));
        Ok(())
    }

    fn export_pdf(&mut self) -> Result<()> {
        let Some(path) = pick_save_path("familybook-tree.pdf") else {
            return Ok(());
        };

        crate::tree_export::export_pdf(self.pedigree.as_ref(), self.family_tree.as_ref(), &path)
            .with_context(|| format!("exportar pdf {}", path.display()))?;

        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_pdf_exported, path.display()));
        Ok(())
    }

    fn print_tree(&mut self) -> Result<()> {
        let path = std::env::temp_dir().join("familybook-tree-print.pdf");
        crate::tree_export::export_pdf(self.pedigree.as_ref(), self.family_tree.as_ref(), &path)
            .with_context(|| format!("generar pdf para imprimir {}", path.display()))?;
        let _ = open::that_detached(&path);
        self.set_info("PDF de impresion abierto en el visor del sistema".to_string());
        Ok(())
    }

    fn export_gedcom(&mut self) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("familybook.ged")
            .add_filter("GEDCOM", &["ged", "gedcom"])
            .save_file()
        else {
            return Ok(());
        };

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let bytes = familybook::gedcom::exporter::export_gedcom(&conn).context("export gedcom")?;
        std::fs::write(&path, bytes).with_context(|| format!("write {}", path.display()))?;
        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_gedcom_exported, path.display()));
        Ok(())
    }

    fn backup_db_sqlite(&mut self) -> Result<()> {
        let source_name = self
            .db_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("familybook.sqlite");
        let default_name = format!("backup-{source_name}");
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("SQLite", &["sqlite", "db"])
            .save_file()
        else {
            return Ok(());
        };

        std::fs::copy(&self.db_path, &path)
            .with_context(|| format!("copy {} -> {}", self.db_path.display(), path.display()))?;
        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_backup_sqlite, path.display()));
        Ok(())
    }

    fn backup_full_zip(&mut self) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("familybook-backup.zip")
            .add_filter("ZIP", &["zip"])
            .save_file()
        else {
            return Ok(());
        };

        backup_full_zip_archive(&self.db_path, &self.assets_path, &path)?;
        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_backup_zip, path.display()));
        Ok(())
    }

    fn backup_full_7z(&mut self) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("familybook-backup.7z")
            .add_filter("7z", &["7z"])
            .save_file()
        else {
            return Ok(());
        };

        backup_full_7z_archive(&self.db_path, &self.assets_path, &path)?;
        let _ = open::that_detached(&path);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {}", t.status_backup_7z, path.display()));
        Ok(())
    }

    fn import_backup(&mut self) -> Result<()> {
        let Some(src_path) = rfd::FileDialog::new()
            .add_filter("Backups", &["sqlite", "db", "zip", "7z"])
            .pick_file()
        else {
            return Ok(());
        };

        let ext = src_path
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase);

        match ext.as_deref() {
            Some("zip") => import_sqlite_from_zip(&src_path, &self.db_path)?,
            Some("7z") => import_sqlite_from_7z(&src_path, &self.db_path)?,
            _ => {
                std::fs::copy(&src_path, &self.db_path).with_context(|| {
                    format!("copy {} -> {}", src_path.display(), self.db_path.display())
                })?;
            }
        }

        self.family_tree = None;
        self.pedigree = None;
        self.layout = None;
        self.person_detail = None;
        self.person_media.clear();
        self.person_media_filter = 0;
        self.person_media_selected_key = None;
        self.person_notes.clear();
        self.person_sources.clear();
        self.person_memories.clear();
        self.person_timeline.clear();
        self.conn_result = None;
        self.historical_loaded = false;
        self.historical_events.clear();
        self.dedupe_loaded = false;
        self.dedupe_candidates.clear();
        self.sync_loaded = false;
        self.sync_runs.clear();
        self.sync_queue_count = 0;
        self.book_loaded = false;
        self.book_markdown = None;
        self.db_status = None;
        self.dna_loaded = false;
        self.dna_person_id = None;
        self.dna_summary = None;
        self.dna_ethnicity = None;
        self.dna_matches = None;
        self.dna_painter = None;
        self.dna_haplogroups = None;
        self.dna_traits = None;

        self.load_people_lookup()
            .context("reload people after import")?;

        if !self.root_person_id.trim().is_empty() {
            let requested_root = self.root_person_id.clone();
            if self.load_tree_for_root(requested_root).is_err()
                && let Some(first) = self.person_lookup.first()
            {
                let _ = self.load_tree_for_root(first.person_id.clone());
            }
        }

        if let Some(selected) = self.selected_person_id.clone() {
            let _ = self.do_load_person_detail(&selected);
        }

        self.set_info(format!(
            "Imported backup: {}. Data reloaded.",
            src_path.display()
        ));
        Ok(())
    }

    fn restore_auto_backup(&mut self, backup_path: PathBuf) -> Result<()> {
        self.auto_backup_restore_confirm = None;
        restore_full_zip_archive(&backup_path, &self.db_path, &self.assets_path)?;

        self.family_tree = None;
        self.pedigree = None;
        self.layout = None;
        self.person_detail = None;
        self.person_media.clear();
        self.person_media_filter = 0;
        self.person_media_selected_key = None;
        self.person_notes.clear();
        self.person_sources.clear();
        self.person_memories.clear();
        self.person_timeline.clear();
        self.conn_result = None;
        self.historical_loaded = false;
        self.historical_events.clear();
        self.dedupe_loaded = false;
        self.dedupe_candidates.clear();
        self.sync_loaded = false;
        self.sync_runs.clear();
        self.sync_queue_count = 0;
        self.book_loaded = false;
        self.book_markdown = None;
        self.db_status = None;
        self.dna_loaded = false;
        self.dna_person_id = None;
        self.dna_summary = None;
        self.dna_ethnicity = None;
        self.dna_matches = None;
        self.dna_painter = None;
        self.dna_haplogroups = None;
        self.dna_traits = None;

        self.load_people_lookup()
            .context("reload people after auto backup restore")?;

        if !self.root_person_id.trim().is_empty() {
            let requested_root = self.root_person_id.clone();
            if self.load_tree_for_root(requested_root).is_err()
                && let Some(first) = self.person_lookup.first()
            {
                let _ = self.load_tree_for_root(first.person_id.clone());
            }
        }

        if let Some(selected) = self.selected_person_id.clone() {
            let _ = self.do_load_person_detail(&selected);
        }

        self.set_info(format!(
            "Automatic backup restored: {}. Data reloaded.",
            backup_path.display()
        ));
        Ok(())
    }

    fn selected_person_for_dna_import(&self) -> Result<String> {
        self.person_detail
            .as_ref()
            .map(|detail| detail.person.person_id.clone())
            .ok_or_else(|| anyhow!("Select a person in People first"))
    }

    fn refresh_dna_after_import(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.dna_loaded = false;
        self.load_dna_for_person(person_id, cx);
    }

    fn import_dna_segments(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Segmentos ADN", &["csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let (source, segments) = familybook::dna::parse_dna_segments_payload(&bytes)
            .with_context(|| format!("parse DNA segments {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored =
            familybook::db::dna::upsert_dna_segments(&conn, &person_id, &source, &segments)
                .context("save DNA segments")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {stored} ({source}).", t.status_dna_segments_imported));
        Ok(())
    }

    fn import_dna_raw_snps(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("SNPs raw", &["txt", "csv", "json"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let snps = familybook::dna::parse_dna_raw_snps_payload(&payload)
            .with_context(|| format!("parsear SNPs raw {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_raw_snps(&conn, &person_id, &snps)
            .context("save raw SNPs")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {stored}.", t.status_snps_imported));
        Ok(())
    }

    fn import_dna_ethnicity(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Etnicidad ADN", &["json", "csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let rows = familybook::dna::parse_dna_ethnicity_payload(&payload)
            .with_context(|| format!("parse DNA ethnicity {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_ethnicity(&conn, &person_id, &rows)
            .context("save DNA ethnicity")?;

        self.refresh_dna_after_import(person_id, cx);
        self.set_info(format!("DNA ethnicity imported: {stored} rows."));
        Ok(())
    }

    fn import_dna_haplogroups(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Haplogrupos ADN", &["json", "csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let haplo = familybook::dna::parse_dna_haplogroups_payload(&payload)
            .with_context(|| format!("parse DNA haplogroups {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let _stored = familybook::db::dna::upsert_dna_haplogroups(
            &conn,
            &person_id,
            haplo.y_haplogroup.as_deref(),
            haplo.mt_haplogroup.as_deref(),
            haplo.y_timeline.as_ref(),
            haplo.mt_timeline.as_ref(),
            haplo.notes.as_ref(),
        )
        .context("save DNA haplogroups")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(t.status_haplogroups_imported.to_string());
        Ok(())
    }

    fn import_dna_matches(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let person_id = self.selected_person_for_dna_import()?;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Matches ADN", &["json", "csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };

        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let payload = String::from_utf8_lossy(&bytes);
        let matches = familybook::dna::parse_dna_matches_payload(&payload)
            .with_context(|| format!("parsear matches ADN {}", path.display()))?;

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        let stored = familybook::db::dna::replace_dna_matches(&conn, &person_id, &matches)
            .context("save DNA matches")?;

        self.refresh_dna_after_import(person_id, cx);
        let t = i18n::t(self.lang);
        self.set_info(format!("{}: {stored} registros.", t.status_matches_imported));
        Ok(())
    }

    fn on_zoom_in(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_zoom(1.12, None);
        cx.notify();
    }

    fn on_zoom_out(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_zoom(0.89, None);
        cx.notify();
    }

    fn on_zoom_reset(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.zoom = 1.0;
        self.pan_animating = false;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        cx.notify();
    }

    /// Smoothly animate the pan to the given layout-space target (screen coords).
    /// Uses exponential easing (~18% per frame at 60fps → ~250ms to settle).
    fn animate_pan_to(&mut self, tx: f32, ty: f32, cx: &mut Context<Self>) {
        self.pan_target_x = tx;
        self.pan_target_y = ty;
        if self.pan_animating {
            // Already running — the loop will pick up the new target automatically.
            return;
        }
        self.pan_animating = true;
        let _ = cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;

                    let keep_going = this
                        .update(&mut cx, |this, cx| {
                            if !this.pan_animating {
                                return false;
                            }
                            let dx = this.pan_target_x - this.pan_x;
                            let dy = this.pan_target_y - this.pan_y;
                            if dx.abs() < 0.8 && dy.abs() < 0.8 {
                                this.pan_x = this.pan_target_x;
                                this.pan_y = this.pan_target_y;
                                this.pan_animating = false;
                                cx.notify();
                                return false;
                            }
                            this.pan_x += dx * 0.18;
                            this.pan_y += dy * 0.18;
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);

                    if !keep_going {
                        break;
                    }
                }
            }
        });
    }

    fn on_tree_scroll(
        &mut self,
        ev: &ScrollWheelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = ev.delta.pixel_delta(px(24.0));
        let dx = f32::from(delta.x);
        let dy = f32::from(delta.y);

        if dx.abs() <= f32::EPSILON && dy.abs() <= f32::EPSILON {
            return;
        }

        self.pan_animating = false; // user takes control

        // Ctrl/Cmd+scroll always zooms (standard macOS pattern for map apps).
        let force_zoom = ev.modifiers.control || ev.modifiers.platform;
        // Trackpad sends ScrollDelta::Pixels; regular mouse/wheel sends ScrollDelta::Lines.
        let is_precise = matches!(ev.delta, ScrollDelta::Pixels(_));

        if force_zoom {
            // Ctrl/Cmd + scroll → zoom centred on cursor
            let Some(scene_focus) = self.scene_point_from_window_position(ev.position) else {
                return;
            };
            let factor = (1.0 - dy * 0.012).clamp(0.80, 1.25);
            self.apply_zoom(factor, Some(scene_focus));
        } else if is_precise {
            // Trackpad two-finger scroll → pan in both axes (natural direction)
            self.pan_x -= dx;
            self.pan_y -= dy;
        } else {
            // Regular mouse wheel → vertical scroll zooms, horizontal pans
            let dominantly_vertical = dy.abs() > dx.abs() * 2.5;
            if dominantly_vertical {
                let Some(scene_focus) = self.scene_point_from_window_position(ev.position) else {
                    return;
                };
                let factor = (1.0 - dy * 0.012).clamp(0.80, 1.25);
                self.apply_zoom(factor, Some(scene_focus));
            } else {
                self.pan_x -= dx;
                self.pan_y -= dy;
            }
        }

        window.prevent_default();
        cx.notify();
    }

    fn on_tree_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let allow_left_drag = event.button == MouseButton::Left;
        let allow_aux_drag = matches!(event.button, MouseButton::Middle | MouseButton::Right);
        if !allow_left_drag && !allow_aux_drag {
            return;
        }

        self.pan_animating = false; // user takes control
        self.dragging = true;
        self.drag_moved = false;
        self.drag_button = Some(event.button);
        self.drag_start_cursor = Some(event.position);
        self.drag_start_pan_x = self.pan_x;
        self.drag_start_pan_y = self.pan_y;
        window.prevent_default();
        cx.notify();
    }

    fn on_tree_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.dragging {
            return;
        }
        if event.pressed_button != self.drag_button {
            return;
        }

        let Some(start) = self.drag_start_cursor else {
            return;
        };

        let dx = f32::from(event.position.x - start.x);
        let dy = f32::from(event.position.y - start.y);
        self.pan_x = self.drag_start_pan_x + dx;
        self.pan_y = self.drag_start_pan_y + dy;
        if dx.abs() + dy.abs() > 6.0 {
            self.drag_moved = true;
        }
        cx.notify();
    }

    fn on_tree_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dragging && (self.drag_button.is_none() || self.drag_button == Some(event.button)) {
            self.dragging = false;
            self.drag_button = None;
            self.drag_start_cursor = None;
            self.drag_moved = false;
            cx.notify();
        }
    }

    fn select_root_from_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.selected_person_id = Some(person_id.clone());
        self.last_auto_enriched_root = None; // allow re-enrich for new root
        self.load_tree_for_root_async(person_id, true, cx);
        cx.notify();
    }

    /// Sets the selected node as root and increases pedigree generations by 2 to reveal more ancestors.
    pub(crate) fn expand_ancestors_from(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.selected_person_id = Some(person_id.clone());
        self.root_person_id = person_id.clone();
        self.last_auto_enriched_root = None; // allow re-enrich with deeper pedigree
        // Increase pedigree depth to show more ancestors (up to max 8)
        let new_depth = (self.pedigree_depth + 2).min(8);
        self.pedigree_depth = new_depth;
        self.load_tree_for_root_async(person_id, true, cx);
    }

    /// When the tree loads, enqueue all visible stub nodes (parents, spouses, children,
    /// siblings) for sync at high priority and auto-start the worker if FS is connected.
    /// Tracks the root to avoid re-triggering on every subsequent background reload.
    fn enqueue_and_auto_sync_layout_stubs(&mut self, root: &str, cx: &mut Context<Self>) {
        if !self.fs_connected || self.sync_running {
            return;
        }
        if self.last_auto_enriched_root.as_deref() == Some(root) {
            return; // already triggered for this root
        }

        let Some(layout) = &self.layout else { return };

        // Collect all visible stub nodes. Skip local GED-... IDs — those are local-only
        // persons that will never exist in FamilySearch.
        let stub_ids: Vec<String> = layout
            .nodes
            .iter()
            .filter(|node| {
                node.is_stub
                    && !node.person_id.is_empty()
                    && !node.person_id.to_uppercase().starts_with("GED-")
            })
            .map(|node| node.person_id.clone())
            .collect();

        if stub_ids.is_empty() {
            return;
        }

        self.last_auto_enriched_root = Some(root.to_string());

        let db_path = self.db_path.clone();
        let stub_count = stub_ids.len();
        let _ = cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)
                                .context("open db for auto-enrich")?;
                            familybook::db::sync::enqueue_persons_for_sync(&conn, &stub_ids, 50)
                        })
                        .await;

                    let _ =
                        this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| match result {
                            Ok(enqueued) if enqueued > 0 => {
                                this.push_sync_log(format!(
                                    "Auto-enrich: {enqueued}/{stub_count} tree profiles queued."
                                ));
                                let _ = this.start_sync_worker(FsWorkerMode::Sync, cx);
                            }
                            _ => {}
                        });
                }
            },
        );
    }

    pub(crate) fn toggle_siblings_for_node(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.expanded_siblings.contains(&person_id) {
            self.expanded_siblings.remove(&person_id);
            self.siblings_cache.remove(&person_id);
            self.layout = layout_from_sources(
                self.pedigree.as_ref(),
                self.family_tree.as_ref(),
                &self.siblings_cache,
            );
            cx.notify();
        } else {
            let db_path = self.db_path.clone();
            let pid = person_id.clone();
            let _ = cx.spawn(
                move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let conn = familybook::db::open_connection(&db_path)
                                    .context("open db for siblings")?;
                                familybook::db::tree::get_person_siblings(&conn, &pid)
                            })
                            .await;

                        let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                            match result {
                                Ok(list) if list.is_empty() => {
                                    this.set_info("No siblings found in the database");
                                }
                                Ok(list) => {
                                    let n = list.len();
                                    this.expanded_siblings.insert(person_id.clone());
                                    this.siblings_cache.insert(person_id.clone(), list);
                                    this.layout = layout_from_sources(
                                        this.pedigree.as_ref(),
                                        this.family_tree.as_ref(),
                                        &this.siblings_cache,
                                    );
                                    // Pan to center the node + siblings cluster
                                    if let Some(layout) = &this.layout {
                                        if let Some(node) =
                                            layout.nodes.iter().find(|nd| nd.person_id == person_id)
                                        {
                                            // Siblings span to the left: node_x down to node_x - n*H_SPACING
                                            let cluster_center_x =
                                                node.center.x - (n as f32 * H_SPACING) / 2.0;
                                            let target_pan_x = -cluster_center_x * this.zoom;
                                            let target_pan_y = -node.center.y * this.zoom;
                                            this.animate_pan_to(target_pan_x, target_pan_y, cx);
                                        }
                                    }
                                    let t = i18n::t(this.lang);
                                    this.set_info(format!("{n} {}", t.siblings_shown));
                                }
                                Err(err) => {
                                    this.set_error(format!("Error loading siblings: {err:#}"));
                                }
                            }
                            cx.notify();
                        });
                    }
                },
            );
        }
    }

    fn load_person_detail_snapshot(
        db_path: &Path,
        person_id: &str,
    ) -> Result<PersonDetailSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let detail = db::person_detail::get_person_detail(&conn, person_id)
            .context("get person detail")?
            .map(Arc::new);
        let media = match familybook::db::media::list_person_media(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_media failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let notes = match familybook::db::media::list_person_notes(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_notes failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let sources = match familybook::db::media::list_person_sources(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_sources failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let memories = match familybook::db::media::list_person_memories(&conn, person_id) {
            Ok(items) => items,
            Err(err) => {
                eprintln!("list_person_memories failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        let timeline = match familybook::db::timeline::get_person_timeline(&conn, person_id) {
            Ok(Some(items)) => items,
            Ok(None) => Vec::new(),
            Err(err) => {
                eprintln!("get_person_timeline failed for {person_id}: {err:#}");
                Vec::new()
            }
        };
        Ok(PersonDetailSnapshot {
            detail,
            media,
            notes,
            sources,
            memories,
            timeline,
        })
    }

    fn apply_person_detail_snapshot(&mut self, snapshot: PersonDetailSnapshot) {
        self.person_detail = snapshot.detail;
        self.person_media = snapshot.media;
        self.person_notes = snapshot.notes;
        self.person_sources = snapshot.sources;
        self.person_memories = snapshot.memories;
        self.person_timeline = snapshot.timeline;
    }

    /// Navigate to a person detail, pushing the current person onto the back-stack.
    fn load_person_detail_for_id(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Push the currently viewed person onto the back-navigation stack
        if let Some(current) = self
            .person_detail
            .as_ref()
            .map(|d| d.person.person_id.clone())
        {
            if current != person_id {
                self.person_nav_history.push(current);
                // Cap history depth at 20 to avoid unbounded growth
                if self.person_nav_history.len() > 20 {
                    self.person_nav_history.remove(0);
                }
            }
        }
        self.load_person_detail_internal(person_id, cx);
    }

    /// Navigate to a person from the list panel — clears the back-stack.
    pub(crate) fn select_person_from_list(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.person_nav_history.clear();
        self.load_person_detail_internal(person_id, cx);
    }

    /// Navigate back to the previous person in history.
    pub(crate) fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev_id) = self.person_nav_history.pop() {
            self.load_person_detail_internal(prev_id, cx);
        }
    }

    fn load_person_detail_internal(&mut self, person_id: String, cx: &mut Context<Self>) {
        // Clear stale data and show loading indicator immediately
        self.person_edit_mode = false;
        self.person_detail = None;
        self.person_detail_loading = true;
        self.person_media.clear();
        self.person_media_page = 0;
        self.person_media_filter = 0;
        self.person_media_selected_key = None;
        self.person_notes.clear();
        self.person_sources.clear();
        self.person_memories.clear();
        self.person_timeline.clear();
        // Dismiss any open relationship link panel and its state
        self.rel_link_mode = None;
        self.rel_delete_confirm = None;
        self.person_delete_confirm = None;
        self.person_edit_validation = PersonEditValidation::default();
        self.rel_link_input.update(cx, |i, _| i.clear());
        cx.notify();

        let db_path = self.db_path.clone();
        let assets_path = self.assets_path.clone();
        // Read token now (before spawn) — None if not authenticated
        let maybe_token = Self::load_fs_session_snapshot(&db_path)
            .ok()
            .and_then(|s| s.token)
            .filter(|t| !t.trim().is_empty());
        let maybe_api_base = self.load_fs_api_base_url_for_worker().ok();

        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let pid = person_id.clone();
                let db_path2 = db_path.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_person_detail_snapshot(&db_path2, &pid) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.person_detail_loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.apply_person_detail_snapshot(snapshot);
                            if this.auto_edit_after_load {
                                this.auto_edit_after_load = false;
                                this.begin_person_edit(cx);
                            }
                        }
                        Err(err) => {
                            this.set_error(format!("load details {person_id}: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();

                // After detail loads, trigger download of any pending media (portrait + images)
                // only if we have an authenticated token
                if let (Some(token), Some(api_base)) = (maybe_token, maybe_api_base) {
                    let rt = shared_worker_runtime();
                    if let Ok(rt) = rt {
                        let person_id2 = person_id.clone();
                        let db_path3 = db_path.clone();
                        let assets3 = assets_path.clone();
                        let cancel = CancellationToken::new();
                        rt.spawn(async move {
                            let client = familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                                token, api_base,
                            );
                            let dummy_tx = {
                                let (tx, _rx) =
                                    tokio::sync::mpsc::unbounded_channel::<familybook::sync::queue::SyncProgressEvent>();
                                tx
                            };
                            familybook::sync::tree_import::download_pending_portraits(
                                &client,
                                &db_path3,
                                &assets3,
                                &[person_id2.clone()],
                                &dummy_tx,
                                &cancel,
                            )
                            .await;
                        });

                        // After download completes, reload the person detail to show new images
                        cx.background_executor()
                            .timer(std::time::Duration::from_secs(3))
                            .await;
                        this.update(&mut cx, |this, cx| {
                            this.do_load_person_detail(&person_id).ok();
                            cx.notify();
                        })
                        .ok();
                    }
                }
            }
        })
        .detach();
    }

    fn do_load_person_detail(&mut self, person_id: &str) -> Result<()> {
        self.person_edit_mode = false;
        let snapshot = Self::load_person_detail_snapshot(&self.db_path, person_id)?;
        self.apply_person_detail_snapshot(snapshot);
        Ok(())
    }

    fn begin_person_edit(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.person_detail.as_ref() else {
            return;
        };
        self.person_edit_input_name.update(cx, |input, _| {
            input.set_content(detail.person.name.clone().unwrap_or_default());
        });
        self.person_edit_gender = detail
            .person
            .gender
            .clone()
            .unwrap_or_else(|| "U".to_string());
        self.person_edit_input_birth_date.update(cx, |input, _| {
            input.set_content(detail.person.birth_date.clone().unwrap_or_default());
        });
        self.person_edit_input_birth_place.update(cx, |input, _| {
            input.set_content(detail.person.birth_place.clone().unwrap_or_default());
        });
        self.person_edit_input_death_date.update(cx, |input, _| {
            input.set_content(detail.person.death_date.clone().unwrap_or_default());
        });
        self.person_edit_input_death_place.update(cx, |input, _| {
            input.set_content(detail.person.death_place.clone().unwrap_or_default());
        });
        self.person_edit_mode = true;
        // Clear previous validation when entering edit mode
        self.person_edit_validation = PersonEditValidation::default();
        cx.notify();
    }

    fn cancel_person_edit(&mut self, cx: &mut Context<Self>) {
        self.person_edit_mode = false;
        self.person_edit_validation = PersonEditValidation::default();
        cx.notify();
    }

    fn save_person_edits(&mut self, cx: &mut Context<Self>) {
        // Validate first; abort if there are blocking errors
        self.validate_person_edit_form(cx);
        if !self.person_edit_validation.blocking.is_empty() {
            return;
        }

        let Some(detail) = self.person_detail.as_ref() else {
            return;
        };
        let person_id = detail.person.person_id.clone();

        let normalize = |value: String| -> Option<String> {
            let trimmed = value.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        };

        let name = normalize(self.person_edit_input_name.read(cx).content().to_string());
        let gender = {
            let g = self.person_edit_gender.trim().to_string();
            if g.is_empty() || g == "U" {
                None
            } else {
                Some(g)
            }
        };
        let birth_date = normalize(
            self.person_edit_input_birth_date
                .read(cx)
                .content()
                .to_string(),
        );
        let birth_place = normalize(
            self.person_edit_input_birth_place
                .read(cx)
                .content()
                .to_string(),
        );
        let death_date = normalize(
            self.person_edit_input_death_date
                .read(cx)
                .content()
                .to_string(),
        );
        let death_place = normalize(
            self.person_edit_input_death_place
                .read(cx)
                .content()
                .to_string(),
        );

        let conn = match db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))
        {
            Ok(conn) => conn,
            Err(err) => {
                self.set_error(format!("save person {person_id}: {err:#}"));
                cx.notify();
                return;
            }
        };

        let profile = db::people::PersonProfileUpdate {
            name: name.as_deref(),
            gender: gender.as_deref(),
            birth_date: birth_date.as_deref(),
            birth_place: birth_place.as_deref(),
            death_date: death_date.as_deref(),
            death_place: death_place.as_deref(),
        };
        if let Err(err) = db::people::update_person_profile(&conn, &person_id, profile) {
            self.set_error(format!("save person {person_id}: {err:#}"));
            cx.notify();
            return;
        }

        self.person_edit_mode = false;
        self.load_people_lookup_async(false, cx);
        self.set_info(format!("Person updated: {person_id}"));
        self.load_person_detail_for_id(person_id, cx);
        cx.notify();
    }

    /// Permanently deletes the person whose ID is in `person_delete_confirm`.
    pub(crate) fn do_delete_person(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.person_delete_confirm.take() else {
            return;
        };

        let result = (|| -> anyhow::Result<usize> {
            let conn = db::open_connection(&self.db_path)?;
            db::people::delete_person_cascade(&conn, &person_id)
        })();

        match result {
            Ok(0) => {
                self.set_error(format!("Person {person_id} not found"));
            }
            Ok(_) => {
                // Clear details if it was the active person
                if self
                    .person_detail
                    .as_ref()
                    .is_some_and(|d| d.person.person_id == person_id)
                {
                    self.person_detail = None;
                    self.person_edit_mode = false;
                }
                // Clear tree if it was the root
                if self.root_person_id == person_id {
                    self.root_person_id = String::new();
                    self.pedigree = None;
                    self.layout = None;
                }
                self.selected_person_id =
                    self.selected_person_id.take().filter(|id| id != &person_id);
                self.load_people_lookup_async(true, cx);
                self.set_info(format!("Person {person_id} deleted"));
            }
            Err(err) => {
                self.set_error(format!("Error deleting {person_id}: {err:#}"));
            }
        }
        cx.notify();
    }

    /// Deletes the link stored in `rel_delete_confirm` and reloads details.
    pub(crate) fn do_delete_relationship(&mut self, cx: &mut Context<Self>) {
        let Some((person_id, rel_type, related_id)) = self.rel_delete_confirm.take() else {
            return;
        };

        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::delete_relationship_pair(&conn, &person_id, &rel_type, &related_id)
        })();

        match result {
            Ok(()) => {
                self.set_info(format!("Link removed: {rel_type} → {related_id}"));
                // Reload details to reflect the change
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(err) => {
                self.set_error(format!("Error removing link: {err:#}"));
                cx.notify();
            }
        }
    }

    /// Links an existing person (`related_pid`) to the current person
    /// with the relation type specified in `rel_link_mode`.
    pub(crate) fn do_link_existing_person(&mut self, related_pid: String, cx: &mut Context<Self>) {
        let Some(mode) = self.rel_link_mode.take() else {
            return;
        };

        let draft = match mode.link_type.as_str() {
            "parent" => RelationshipDraft {
                // parent → child: person1=parent, person2=child actual
                relationship_type: RelationshipType::ParentChild,
                person1_id: related_pid.clone(),
                person2_id: mode.current_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            "child" => RelationshipDraft {
                // parent → child: person1=actual, person2=child
                relationship_type: RelationshipType::ParentChild,
                person1_id: mode.current_pid.clone(),
                person2_id: related_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            _ => RelationshipDraft {
                // spouse (bidireccional)
                relationship_type: RelationshipType::Couple,
                person1_id: mode.current_pid.clone(),
                person2_id: related_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
        };

        let current_pid = mode.current_pid.clone();
        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::create_relationship_typed(&conn, &draft)
        })();

        self.rel_link_input.update(cx, |i, _| i.clear());

        match result {
            Ok(()) => {
                self.set_info(format!(
                    "Link from {} created with {}",
                    mode.link_type_label, related_pid
                ));
                self.load_person_detail_for_id(current_pid, cx);
            }
            Err(err) => {
                self.set_error(format!("Error linking: {err:#}"));
                cx.notify();
            }
        }
    }

    /// Runs quick validation for the person edit form
    /// (sin persistir) y actualiza `person_edit_validation`.
    pub(crate) fn validate_person_edit_form(&mut self, cx: &mut Context<Self>) {
        let name = self
            .person_edit_input_name
            .read(cx)
            .content()
            .trim()
            .to_string();
        let birth_date = self
            .person_edit_input_birth_date
            .read(cx)
            .content()
            .trim()
            .to_string();
        let death_date = self
            .person_edit_input_death_date
            .read(cx)
            .content()
            .trim()
            .to_string();

        let mut blocking = vec![];
        let mut warnings = vec![];

        if name.is_empty() {
            blocking.push("Name cannot be empty".to_string());
        }

        // Detect living/deceased inconsistency: if the person is marked
        // as living (without death date) but a death date was entered,
        // o si la fecha de nacimiento es posterior a la de muerte
        if !birth_date.is_empty() && !death_date.is_empty() {
            let birth_yr = extract_year_from_text(&birth_date);
            let death_yr = extract_year_from_text(&death_date);
            if let (Some(b), Some(d)) = (birth_yr, death_yr) {
                if b > d {
                    blocking.push(format!(
                        "Birth date ({b}) cannot be later than death date ({d})"
                    ));
                }
                if d - b > 130 {
                    warnings.push(format!("Unusually high age at death: {} years", d - b));
                }
            }
        }

        if birth_date.is_empty() {
            warnings.push("Sin fecha de nacimiento registrada".to_string());
        }

        self.person_edit_validation = PersonEditValidation { blocking, warnings };
        cx.notify();
    }

    fn save_historical_form(&mut self, cx: &mut Context<Self>) {
        let title = self
            .historical_input_title
            .read(cx)
            .content()
            .trim()
            .to_string();
        let start_str = self
            .historical_input_start_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let end_str = self
            .historical_input_end_year
            .read(cx)
            .content()
            .trim()
            .to_string();
        let desc = self
            .historical_input_desc
            .read(cx)
            .content()
            .trim()
            .to_string();
        let source_url = self
            .historical_input_source_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let match_terms_raw = self
            .historical_input_match_terms
            .read(cx)
            .content()
            .trim()
            .to_string();

        if title.is_empty() {
            self.set_error("Event title is required.");
            cx.notify();
            return;
        }

        let start_year: i64 = match start_str.parse() {
            Ok(v) => v,
            Err(_) => {
                self.set_error("Invalid start year.");
                cx.notify();
                return;
            }
        };
        let end_year: i64 = if end_str.is_empty() {
            start_year
        } else {
            match end_str.parse() {
                Ok(v) => v,
                Err(_) => {
                    self.set_error("Invalid end year.");
                    cx.notify();
                    return;
                }
            }
        };

        let match_terms: Vec<String> = if match_terms_raw.is_empty() {
            vec![]
        } else {
            match_terms_raw
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        let event_key = format!(
            "evt_{}",
            title
                .to_lowercase()
                .replace(' ', "_")
                .chars()
                .take(40)
                .collect::<String>()
        );
        let scope = self.historical_form_scope.clone();
        let description = if desc.is_empty() { None } else { Some(desc) };
        let source_url_opt = if source_url.is_empty() {
            None
        } else {
            Some(source_url)
        };

        let params = db::events::UpsertEventParams {
            event_key,
            scope,
            title,
            description,
            start_year,
            end_year,
            source_url: source_url_opt,
            match_terms,
        };

        match db::open_connection(&self.db_path)
            .and_then(|conn| db::events::upsert_historical_event(&conn, &params))
        {
            Ok(_) => {
                self.set_info("Evento guardado correctamente.");
                self.historical_form_show = false;
                self.historical_loaded = false;
                self.load_historical_if_needed(cx);
                // Clear inputs
                self.historical_input_title.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_start_year.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_end_year.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_desc.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_source_url.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
                self.historical_input_match_terms.update(cx, |inp, cx| {
                    inp.clear();
                    cx.notify();
                });
            }
            Err(err) => {
                self.set_error(format!("Error guardando evento: {err:#}"));
            }
        }
        cx.notify();
    }

    fn sync_historical_from_service(&mut self, cx: &mut Context<Self>) {
        if self.historical_sync_loading {
            return;
        }

        let year_from_raw = self
            .historical_sync_input_year_from
            .read(cx)
            .content()
            .trim()
            .to_string();
        let year_to_raw = self
            .historical_sync_input_year_to
            .read(cx)
            .content()
            .trim()
            .to_string();
        let country_raw = self
            .historical_sync_input_country
            .read(cx)
            .content()
            .trim()
            .to_string();

        let year_from = match year_from_raw.parse::<i64>() {
            Ok(value) => value,
            Err(_) => {
                self.set_error("Invalid start year for historical sync.");
                cx.notify();
                return;
            }
        };

        let year_to = if year_to_raw.trim().is_empty() {
            year_from
        } else {
            match year_to_raw.parse::<i64>() {
                Ok(value) => value,
                Err(_) => {
                    self.set_error("Invalid end year for historical sync.");
                    cx.notify();
                    return;
                }
            }
        };

        let country = if country_raw.is_empty() {
            "Venezuela".to_string()
        } else {
            country_raw
        };

        self.historical_sync_loading = true;
        self.set_info(format!(
            "Syncing history {}-{} ({country})...",
            year_from.min(year_to),
            year_from.max(year_to)
        ));
        cx.notify();

        let db_path = self.db_path.clone();
        let runtime = match shared_worker_runtime() {
            Ok(rt) => rt,
            Err(err) => {
                self.historical_sync_loading = false;
                self.set_error(format!("historical runtime: {err:#}"));
                cx.notify();
                return;
            }
        };
        let total_years = (year_from.max(year_to) - year_from.min(year_to) + 1) as usize;
        let progress = Arc::new(AtomicUsize::new(0));
        let progress_for_task = progress.clone();
        let progress_for_poll = progress.clone();

        let (tx, rx) = tokio::sync::oneshot::channel::<
            Result<familybook::sync::historical::HistoricalSyncReport>,
        >();
        runtime.spawn(async move {
            let result = familybook::sync::historical::sync_historical_events_from_service(
                &db_path,
                year_from,
                year_to,
                &country,
                progress_for_task,
            )
            .await;
            let _ = tx.send(result);
        });

        // Progress polling task — updates UI every 400ms while sync is running.
        cx.spawn({
            let total = total_years;
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    loop {
                        let processed = progress_for_poll.load(Ordering::Relaxed);
                        let still_loading = this
                            .update(&mut cx, |this, cx| {
                                this.historical_sync_progress = Some((processed, total));
                                cx.notify();
                                this.historical_sync_loading
                            })
                            .unwrap_or(false);
                        if !still_loading {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(400))
                            .await;
                    }
                }
            }
        })
        .detach();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            rx.await
                                .unwrap_or_else(|_| Err(anyhow::anyhow!("worker panicked")))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.historical_sync_loading = false;
                        this.historical_sync_progress = None;
                        match result {
                            Ok(report) => {
                                this.historical_loaded = false;
                                this.historical_page = 0;
                                this.load_historical_if_needed(cx);
                                this.set_info(format!(
                                    "History synced: {} years · global {} · local {} ({})",
                                    report.years_processed,
                                    report.stored_global,
                                    report.stored_local,
                                    report.country
                                ));
                            }
                            Err(err) => {
                                this.set_error(format!("historical sync: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    fn load_historical_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.historical_loaded || self.historical_loading {
            return;
        }
        self.historical_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let events = db::events::list_historical_events(
                            &conn, None, None, None, None, 0, 500,
                        )
                        .context("list historical events")?;
                        Ok::<_, anyhow::Error>(events)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.historical_loading = false;
                    match result {
                        Ok(events) => {
                            this.historical_events = events;
                            this.historical_loaded = true;
                        }
                        Err(err) => this.set_error(format!("load history: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn load_dedupe_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.dedupe_loaded || self.dedupe_loading {
            return;
        }
        self.dedupe_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_dedupe_candidates(&db_path) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.dedupe_loading = false;
                    match result {
                        Ok(items) => {
                            this.dedupe_candidates = items;
                            this.dedupe_loaded = true;
                        }
                        Err(err) => this.set_error(format!("load duplicates: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn load_dedupe_candidates(db_path: &Path) -> Result<Vec<DupeCandidate>> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let result =
            db::dedupe::list_duplicate_candidates(&conn, 200, 55, 0).context("list dedupe")?;
        Ok(result.items)
    }

    fn ignore_dedupe_pair(
        &mut self,
        left_person_id: String,
        right_person_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.dedupe_loading {
            return;
        }

        let left = left_person_id.trim().to_uppercase();
        let right = right_person_id.trim().to_uppercase();
        if left.is_empty() || right.is_empty() || left == right {
            self.set_error("Par invalido para ignorar.");
            cx.notify();
            return;
        }

        self.dedupe_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let left_for_message = left.clone();
                let right_for_message = right.clone();

                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)
                            .with_context(|| format!("open db {}", db_path.display()))?;
                        db::dedupe::ignore_duplicate_pair(
                            &conn,
                            &left,
                            &right,
                            Some("manual_ignore"),
                        )
                        .context("ignore dedupe pair")?;
                        Self::load_dedupe_candidates(&db_path)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.dedupe_loading = false;
                    match result {
                        Ok(items) => {
                            this.dedupe_candidates = items;
                            this.dedupe_loaded = true;

                            let total_pages =
                                this.dedupe_candidates.len().div_ceil(ITEMS_PER_PAGE).max(1);
                            if this.dedupe_page >= total_pages {
                                this.dedupe_page = total_pages.saturating_sub(1);
                            }

                            this.set_info(format!(
                                "Par ignorado: {left_for_message} ↔ {right_for_message}"
                            ));
                        }
                        Err(err) => this.set_error(format!("ignorar duplicado: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn load_db_status_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.db_status.is_some() || self.db_status_loading {
            return;
        }
        self.db_status_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            let status =
                                db::status::get_status(&conn, db_path.to_str().unwrap_or(""))?;
                            Ok::<_, anyhow::Error>(status)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.db_status_loading = false;
                        match result {
                            Ok(status) => this.db_status = Some(status),
                            Err(err) => this.set_error(format!("load status: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    fn find_connection(&mut self, cx: &mut Context<Self>) {
        let (Some(src), Some(tgt)) = (self.conn_source_id.clone(), self.conn_target_id.clone())
        else {
            return;
        };
        self.conn_loading = true;
        self.conn_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let src_id = src.clone();
                let tgt_id = tgt.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let conn_result =
                            db::connection::get_connection_view(&conn, &src_id, &tgt_id, 15, 3)
                                .context("get connection")?
                                .map(Arc::new);
                        Ok::<_, anyhow::Error>(conn_result)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.conn_loading = false;
                    match result {
                        Ok(conn_result) => {
                            this.conn_result = conn_result;
                        }
                        Err(err) => this.set_error(format!("relationship: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub(crate) fn find_hub_connections(&mut self, cx: &mut Context<Self>) {
        let Some(hub_id) = self.conn_hub_id.clone() else {
            return;
        };
        if self.conn_hub_people.is_empty() {
            return;
        }
        self.conn_hub_loading = true;
        self.conn_hub_result = None;
        cx.notify();
        let db_path = self.db_path.clone();
        let target_ids = self.conn_hub_people.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let entries = db::connection::get_hub_connection_view(
                            &conn,
                            &hub_id,
                            &target_ids,
                            15,
                            3,
                        )
                        .context("get hub connections")?;
                        Ok::<_, anyhow::Error>(Arc::new(entries))
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.conn_hub_loading = false;
                    match result {
                        Ok(hub_result) => {
                            this.conn_hub_result = Some(hub_result);
                        }
                        Err(err) => this.set_error(format!("hub relationship: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn load_sync_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.sync_loading {
            return;
        }
        self.load_sync_snapshot_async(cx);
    }

    fn metadata_value(conn: &rusqlite::Connection, key: &str) -> Option<String> {
        conn.query_row(
            "SELECT value FROM metadata WHERE key = ?1 LIMIT 1",
            [key],
            |row| row.get(0),
        )
        .ok()
    }

    fn load_fs_session_snapshot_from_conn(conn: &rusqlite::Connection) -> FsSessionSnapshot {
        FsSessionSnapshot {
            token: Self::metadata_value(conn, "fs_access_token"),
            username: Self::metadata_value(conn, "fs_username"),
        }
    }

    fn load_fs_session_snapshot(db_path: &Path) -> Result<FsSessionSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        Ok(Self::load_fs_session_snapshot_from_conn(&conn))
    }

    fn apply_fs_session_snapshot(&mut self, snapshot: FsSessionSnapshot) {
        self.fs_connected = snapshot.is_connected();
        self.fs_username = snapshot.username;
    }

    fn load_sync_snapshot(db_path: &Path) -> Result<SyncSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let runs = db::sync::list_sync_runs(&conn, 20).context("list sync runs")?;
        let queue = db::sync::list_sync_queue(&conn, 9999).context("list sync queue")?;
        let stub_count = db::runs::get_stub_count(&conn).context("get stub count")?;
        let fs_session = Self::load_fs_session_snapshot_from_conn(&conn);

        Ok(SyncSnapshot {
            runs,
            queue_count: queue.len(),
            stub_count,
            fs_connected: fs_session.is_connected(),
            fs_username: fs_session.username,
        })
    }

    fn load_sync_snapshot_async(&mut self, cx: &mut Context<Self>) {
        self.sync_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move { Self::load_sync_snapshot(&db_path) })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.sync_loading = false;
                    match result {
                        Ok(snapshot) => {
                            this.sync_runs = snapshot.runs;
                            this.sync_queue_count = snapshot.queue_count;
                            this.sync_stub_count = snapshot.stub_count;
                            this.fs_connected = snapshot.fs_connected;
                            this.fs_username = snapshot.fs_username;
                            this.sync_loaded = true;
                        }
                        Err(err) => this.set_error(format!("sync: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn refresh_fs_session_state(&mut self) -> Result<()> {
        let snapshot = Self::load_fs_session_snapshot(&self.db_path)?;
        self.apply_fs_session_snapshot(snapshot);
        Ok(())
    }

    fn load_fs_token_for_worker(&self) -> Result<String> {
        let session = Self::load_fs_session_snapshot(&self.db_path)?;
        session
            .token
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| anyhow!("No FamilySearch token. Connect your account first."))
    }

    fn load_fs_api_base_url_for_worker(&self) -> Result<String> {
        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        Ok(config.api_base_url)
    }

    fn enqueue_stub_sync_queue(db_path: &Path, limit: usize) -> Result<(usize, usize)> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let stub_total_raw = db::runs::get_stub_count(&conn).context("get stub count")?;
        if stub_total_raw <= 0 {
            return Ok((0, 0));
        }

        let stub_total = usize::try_from(stub_total_raw).unwrap_or(usize::MAX);
        let stub_ids = db::runs::list_stub_person_ids(&conn, limit).context("list stub ids")?;
        let enqueued = db::sync::enqueue_persons_for_sync(&conn, &stub_ids, 100)
            .context("enqueue stub persons")?;

        Ok((stub_total, enqueued))
    }

    pub(crate) fn sync_single_person(&mut self, person_id: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        match db::open_connection(&db_path) {
            Err(e) => {
                self.set_error(format!("Could not open database: {e:#}"));
                return;
            }
            Ok(conn) => {
                let ids = vec![person_id.clone()];
                match db::sync::enqueue_persons_for_sync(&conn, &ids, 1) {
                    Err(e) => {
                        self.set_error(format!("Error queueing person: {e:#}"));
                        return;
                    }
                    Ok(_) => {}
                }
            }
        }

        self.syncing_person_ids.insert(person_id.clone());

        if self.sync_running {
            cx.notify();
        } else {
            if let Err(e) = self.start_sync_worker(FsWorkerMode::Sync, cx) {
                self.syncing_person_ids.remove(&person_id);
                self.set_error(format!("Could not start sync: {e:#}"));
            }
        }
    }

    fn push_sync_log(&mut self, summary: impl Into<String>) {
        let id = self.sync_log_next_id;
        self.sync_log_next_id = self.sync_log_next_id.saturating_add(1);
        self.sync_log.push(SyncLogEntry {
            id,
            summary: summary.into(),
        });
    }

    fn reset_sync_runtime_state(&mut self) {
        self.sync_running = false;
        self.sync_worker_mode = None;
        self.sync_cancel_token = None;
        self.sync_progress_rx = None;
    }

    fn handle_sync_worker_done(
        &mut self,
        mode: Option<FsWorkerMode>,
        count: u32,
        cx: &mut Context<Self>,
    ) {
        self.reset_sync_runtime_state();
        if self.sync_progress_total > 0 {
            self.sync_progress_completed = self.sync_progress_total;
        }
        self.push_sync_log(match mode {
            Some(FsWorkerMode::ImportTree) => {
                format!("FamilySearch import completed ({count} people).")
            }
            Some(FsWorkerMode::StubSync) => {
                format!("Missing profile sync completed ({count} people).")
            }
            _ => format!("Sync completed ({count} people)."),
        });

        // If we were syncing specific persons from the detail view, reload the detail.
        let had_person_syncs = !self.syncing_person_ids.is_empty();
        self.syncing_person_ids.clear();

        self.sync_loading = false;
        self.sync_loaded = false;
        self.load_sync_snapshot_async(cx);
        self.load_people_lookup_async(true, cx);

        if had_person_syncs {
            if count == 0 {
                // Sync ran but fetched nothing — most likely the FamilySearch token expired.
                self.set_error(
                    "Could not retrieve FamilySearch data. \
                     The token may have expired - go to Sync to reconnect."
                        .to_string(),
                );
            }
            // Reload the currently open person detail so names appear immediately.
            if let Some(pid) = self
                .person_detail
                .as_ref()
                .map(|d| d.person.person_id.clone())
            {
                self.load_person_detail_for_id(pid, cx);
            }
            // Start a follow-up sync pass in case the person was enqueued while a previous sync
            // was already running (the running sync's batch would have been fetched before the
            // new item was inserted, so it wouldn't have been included in that run).
            // If nothing is pending this returns Done(0) immediately and has no visible effect.
            let _ = self.start_sync_worker(FsWorkerMode::Sync, cx);
        }

        if matches!(mode, Some(FsWorkerMode::ImportTree)) {
            let import_root = self
                .sync_input_root
                .read(cx)
                .content()
                .trim()
                .to_uppercase();
            if !import_root.is_empty() {
                self.selected_person_id = Some(import_root.clone());
                self.load_tree_for_root_async(import_root, true, cx);
            }
        }
    }

    fn handle_sync_worker_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.reset_sync_runtime_state();
        self.syncing_person_ids.clear();
        self.push_sync_log(format!("Error in sync process: {error}"));
        self.set_error(error);
        self.sync_loading = false;
        self.sync_loaded = false;
        self.load_sync_snapshot_async(cx);
    }

    fn start_sync_worker(&mut self, mode: FsWorkerMode, cx: &mut Context<Self>) -> Result<()> {
        if self.sync_running {
            return Ok(());
        }

        if mode == FsWorkerMode::StubSync {
            let (stub_total, enqueued) = Self::enqueue_stub_sync_queue(&self.db_path, 5000)
                .context("enqueue missing profiles")?;
            if stub_total == 0 {
                self.set_info("No missing profiles to sync.");
                cx.notify();
                return Ok(());
            }
            if enqueued > 0 {
                self.set_info(format!(
                    "Missing profiles queued: {enqueued} of {stub_total}."
                ));
            } else {
                self.set_info(format!(
                    "Missing profiles detected ({stub_total}), but they were already in queue."
                ));
            }
            self.push_sync_log(format!(
                "Stub sync prepared: {stub_total} missing, {enqueued} queued."
            ));
        }

        let token = self.load_fs_token_for_worker()?;
        let api_base_url = self.load_fs_api_base_url_for_worker()?;
        let provider: std::sync::Arc<dyn familybook::sync::provider::PersonDataProvider> =
            std::sync::Arc::new(
                familybook::sync::familysearch::FamilySearchClient::new_with_base_url(
                    token,
                    api_base_url,
                ),
            );

        let request = if mode == FsWorkerMode::ImportTree {
            let fallback_root = self.root_person_id.trim().to_uppercase();
            let root = self
                .sync_input_root
                .read(cx)
                .content()
                .trim()
                .to_uppercase();
            let root_person_id = if root.is_empty() { fallback_root } else { root };
            if root_person_id.is_empty() {
                anyhow::bail!("Define a root Person ID for import.");
            }
            Some(TreeImportRequest {
                root_person_id: root_person_id.clone(),
                ancestors_generations: parse_generation_input(
                    self.sync_input_ancestors.read(cx).content(),
                    4,
                ),
                collateral_generations: parse_generation_input(
                    self.sync_input_collateral.read(cx).content(),
                    2,
                ),
                descendants_generations: parse_generation_input(
                    self.sync_input_descendants.read(cx).content(),
                    3,
                ),
            })
        } else {
            None
        };

        let db_path = self.db_path.clone();
        let assets_path_for_sync = self.assets_path.clone();
        let cancel_token = CancellationToken::new();
        let cancel_for_worker = cancel_token.clone();
        let (progress_tx, progress_rx) = mpsc::channel::<SyncProgressEvent>();
        self.sync_progress_rx = Some(progress_rx);
        self.sync_cancel_token = Some(cancel_token);
        self.sync_running = true;
        self.sync_worker_mode = Some(mode);
        self.sync_progress_completed = 0;
        self.sync_progress_total = 0;
        self.sync_progress_detail = match mode {
            FsWorkerMode::ImportTree => "Preparing import...".to_string(),
            FsWorkerMode::StubSync => "Preparing missing profile sync...".to_string(),
            FsWorkerMode::Sync => "Preparing sync...".to_string(),
        };
        self.push_sync_log(self.sync_progress_detail.clone());
        self.start_sync_poller(cx);

        let runtime = match shared_worker_runtime() {
            Ok(runtime) => runtime,
            Err(err) => {
                self.reset_sync_runtime_state();
                self.sync_poller_running = false;
                return Err(anyhow!("get worker runtime for sync: {err:#}"));
            }
        };

        runtime.spawn(async move {
            let (worker_tx, mut worker_rx) =
                tokio::sync::mpsc::unbounded_channel::<SyncProgressEvent>();
            let progress_tx_for_forward = progress_tx.clone();
            let forward = tokio::spawn(async move {
                while let Some(event) = worker_rx.recv().await {
                    let _ = progress_tx_for_forward.send(event);
                }
            });

            let result = match request {
                Some(request) => familybook::sync::tree_import::run_tree_import_worker(
                    db_path,
                    provider.clone(),
                    assets_path_for_sync,
                    request,
                    worker_tx.clone(),
                    cancel_for_worker,
                )
                .await
                .map(|_| ()),
                None => familybook::sync::queue::run_sync_worker(
                    db_path,
                    provider.clone(),
                    assets_path_for_sync,
                    worker_tx.clone(),
                    cancel_for_worker,
                )
                .await
                .map(|_| ()),
            };

            if let Err(err) = result {
                let _ = progress_tx.send(SyncProgressEvent::Failed(err.to_string()));
            }
            drop(worker_tx);
            let _ = forward.await;
        });

        Ok(())
    }

    fn request_stop_sync_worker(&mut self) {
        if let Some(token) = self.sync_cancel_token.as_ref() {
            token.cancel();
            self.push_sync_log("Stop request sent to the active process.");
        }
    }

    fn drain_sync_progress_events(&mut self, cx: &mut Context<Self>) {
        let mut received_done = false;
        while let Some(rx) = self.sync_progress_rx.as_ref() {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.sync_progress_rx = None;
                    // Worker exited without sending Done/Failed (panic or early drop).
                    // Treat it as a completion so syncing_person_ids is cleared and UI resets.
                    let mode = self.sync_worker_mode;
                    self.handle_sync_worker_done(mode, 0, cx);
                    received_done = true;
                    break;
                }
            };

            match event {
                SyncProgressEvent::Line(line) => {
                    self.push_sync_log(line);
                }
                SyncProgressEvent::Progress {
                    completed,
                    total,
                    detail,
                } => {
                    self.sync_progress_completed = completed;
                    self.sync_progress_total = total;
                    self.sync_progress_detail = detail;
                }
                SyncProgressEvent::Done(count) => {
                    let mode = self.sync_worker_mode;
                    self.handle_sync_worker_done(mode, count, cx);
                    received_done = true;
                }
                SyncProgressEvent::Failed(err) => {
                    self.handle_sync_worker_failed(err, cx);
                    received_done = true;
                }
            }
        }

        if received_done {
            self.sync_poller_running = false;
        }
    }

    fn start_sync_poller(&mut self, cx: &mut Context<Self>) {
        if self.sync_poller_running {
            return;
        }
        self.sync_poller_running = true;
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let should_stop = this
                        .update(&mut cx, |this, cx| {
                            this.drain_sync_progress_events(cx);
                            cx.notify();
                            !this.sync_running && this.sync_progress_rx.is_none()
                        })
                        .unwrap_or(true);

                    if should_stop {
                        let _ = this.update(&mut cx, |this, _| {
                            this.sync_poller_running = false;
                        });
                        break;
                    }

                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                }
            }
        })
        .detach();
    }

    fn start_fs_auth(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if self.fs_auth_in_progress || self.fs_pending_auth.is_some() {
            return Ok(());
        }

        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        if config.client_id.trim().is_empty() {
            anyhow::bail!(
                "Falta client_id de FamilySearch. Define FAMILYSEARCH_CLIENT_ID o fs_client_id."
            );
        }

        reqwest::Url::parse(config.redirect_uri.trim())
            .context("parse familysearch redirect uri")?;

        // Try to start callback server in background
        // If it fails, we'll use manual callback fallback
        let runtime = shared_worker_runtime()?;

        let redirect_uri_trimmed = config.redirect_uri.trim();
        eprintln!(
            "DEBUG: start_fs_auth - redirect_uri = {}",
            redirect_uri_trimmed
        );

        let listen_addr = redirect_uri_trimmed
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or("127.0.0.1:53682");

        eprintln!(
            "DEBUG: start_fs_auth - extracted listen_addr = {}",
            listen_addr
        );

        let callback_rx =
            match familybook::sync::oauth_server::start_callback_server(listen_addr, runtime) {
                Ok(rx) => {
                    log::info!("OAuth callback server started successfully");
                    Some(rx)
                }
                Err(e) => {
                    log::warn!("Failed to start OAuth callback server: {}", e);
                    log::debug!("Failed to start OAuth callback server: {}", e);
                    None
                }
            };

        let pkce = PkceChallenge::new();
        let mut auth_url = reqwest::Url::parse(config.authorization_url.trim())
            .context("parse familysearch authorization url")?;
        auth_url
            .query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &config.client_id)
            .append_pair("redirect_uri", config.redirect_uri.trim())
            .append_pair("scope", "openid offline_access")
            .append_pair("code_challenge", &pkce.code_challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &pkce.state);

        open::that_detached(auth_url.as_str()).context("open familysearch auth url")?;

        self.fs_pending_auth = Some(PendingFsAuth { config, pkce });
        self.fs_callback_rx = callback_rx;
        self.fs_auto_callback_received = false;
        self.fs_pending_auth_started = Some(std::time::Instant::now());
        self.fs_input_callback_url.update(cx, |input, _| {
            input.clear();
        });

        // Start polling for OAuth callback even before user manually completes it
        self.start_fs_auth_poller(cx);
        self.push_sync_log("FamilySearch authentication started. Opening browser...".to_string());
        self.set_info(
            "Complete login in your browser. If it opens successfully, authentication will happen automatically."
                .to_string(),
        );

        Ok(())
    }

    fn complete_fs_auth_from_callback(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if self.fs_auth_in_progress {
            return Ok(());
        }

        let pending = self
            .fs_pending_auth
            .clone()
            .ok_or_else(|| anyhow!("No pending FamilySearch authentication."))?;

        // Try to get callback from server first (non-blocking check)
        let callback = if let Some(rx) = self.fs_callback_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    log::info!("Callback received from OAuth server");
                    OAuthCallback {
                        code: result.code,
                        state: result.state,
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    // No callback yet, fall back to manual input
                    let callback_input = self
                        .fs_input_callback_url
                        .read(cx)
                        .content()
                        .trim()
                        .to_string();

                    if callback_input.is_empty() {
                        self.fs_callback_rx = Some(rx);
                        anyhow::bail!(
                            "Esperando callback del navegador o entrada manual. Por favor ingresa la URL del callback."
                        );
                    }

                    parse_oauth_callback_input(&callback_input, pending.config.redirect_uri.trim())?
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Fallback to manual
                    let callback_input = self
                        .fs_input_callback_url
                        .read(cx)
                        .content()
                        .trim()
                        .to_string();

                    if callback_input.is_empty() {
                        anyhow::bail!(
                            "The callback server disconnected and there is no manual input."
                        );
                    }

                    parse_oauth_callback_input(&callback_input, pending.config.redirect_uri.trim())?
                }
            }
        } else {
            // No callback_rx, use manual input
            let callback_input = self
                .fs_input_callback_url
                .read(cx)
                .content()
                .trim()
                .to_string();
            parse_oauth_callback_input(&callback_input, pending.config.redirect_uri.trim())?
        };

        if callback.state != pending.pkce.state {
            anyhow::bail!("oauth state mismatch");
        }

        self.execute_fs_token_exchange(cx, pending, callback)
    }

    fn execute_fs_token_exchange(
        &mut self,
        cx: &mut Context<Self>,
        pending: PendingFsAuth,
        callback: OAuthCallback,
    ) -> Result<()> {
        let runtime = shared_worker_runtime()
            .map_err(|err| anyhow!("get worker runtime for auth: {err:#}"))?;
        let db_path = self.db_path.clone();
        let (auth_tx, auth_rx) = mpsc::channel::<FsAuthEvent>();
        self.fs_auth_rx = Some(auth_rx);
        self.fs_auth_in_progress = true;
        self.push_sync_log("Procesando callback FamilySearch dentro de GPUI...".to_string());
        self.start_fs_auth_poller(cx);

        runtime.spawn(async move {
            let result: Result<Option<String>> = async {
                let token_response = reqwest::Client::new()
                    .post(pending.config.token_url.trim())
                    .form(&[
                        ("grant_type", "authorization_code"),
                        ("client_id", pending.config.client_id.as_str()),
                        ("code", callback.code.as_str()),
                        ("redirect_uri", pending.config.redirect_uri.trim()),
                        ("code_verifier", pending.pkce.code_verifier.as_str()),
                    ])
                    .send()
                    .await
                    .context("exchange oauth code for token")?;

                if !token_response.status().is_success() {
                    let status = token_response.status();
                    let body = token_response
                        .text()
                        .await
                        .unwrap_or_else(|_| "<body unavailable>".to_string());
                    anyhow::bail!("oauth token exchange failed ({status}): {body}");
                }

                let payload: serde_json::Value = token_response
                    .json()
                    .await
                    .context("decode oauth token payload")?;
                let access_token = payload
                    .get("access_token")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|token| !token.is_empty())
                    .map(ToString::to_string)
                    .ok_or_else(|| anyhow!("oauth response missing access_token"))?;

                let username = FamilySearchClient::new_with_base_url(
                    access_token.clone(),
                    pending.config.api_base_url.clone(),
                )
                .get_current_user_name()
                .await
                .ok()
                .flatten();

                let db_path_for_write = db_path.clone();
                let token_for_write = access_token.clone();
                let username_for_write = username.clone();
                tokio::task::spawn_blocking(move || -> Result<()> {
                    let conn = db::open_connection(&db_path_for_write)?;
                    conn.execute(
                        "INSERT INTO metadata(key, value) VALUES('fs_access_token', ?1)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        [token_for_write.as_str()],
                    )?;
                    if let Some(name) = username_for_write.as_ref() {
                        conn.execute(
                            "INSERT INTO metadata(key, value) VALUES('fs_username', ?1)
                             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                            [name.as_str()],
                        )?;
                    }
                    Ok(())
                })
                .await
                .map_err(anyhow::Error::from)??;

                Ok(username)
            }
            .await;

            match result {
                Ok(username) => {
                    let _ = auth_tx.send(FsAuthEvent::Success { username });
                }
                Err(err) => {
                    let _ = auth_tx.send(FsAuthEvent::Failed(err.to_string()));
                }
            }
        });

        Ok(())
    }

    fn cancel_fs_auth(&mut self, cx: &mut Context<Self>) {
        self.fs_pending_auth = None;
        self.fs_pending_auth_started = None;
        self.fs_auth_in_progress = false;
        self.fs_auth_rx = None;
        self.fs_input_callback_url.update(cx, |input, _| {
            input.clear();
        });
        self.set_info("FamilySearch authentication canceled.".to_string());
    }

    fn drain_fs_auth_events(&mut self, cx: &mut Context<Self>) {
        while let Some(rx) = self.fs_auth_rx.as_ref() {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.fs_auth_rx = None;
                    self.fs_auth_in_progress = false;
                    break;
                }
            };

            match event {
                FsAuthEvent::Success { username } => {
                    self.fs_auth_in_progress = false;
                    self.fs_auth_rx = None;
                    self.fs_pending_auth = None;
                    self.fs_pending_auth_started = None;
                    self.fs_auto_callback_received = false;
                    self.fs_input_callback_url.update(cx, |input, _| {
                        input.clear();
                    });
                    self.fs_connected = true;
                    self.fs_username = username.clone();
                    self.push_sync_log("FamilySearch authentication completed.".to_string());
                    self.set_info("FamilySearch authentication completed.".to_string());
                    self.sync_loading = false;
                    self.sync_loaded = false;
                    self.load_sync_snapshot_async(cx);
                }
                FsAuthEvent::Failed(err) => {
                    self.fs_auth_in_progress = false;
                    self.fs_auth_rx = None;
                    self.fs_pending_auth_started = None;
                    self.fs_auto_callback_received = false;
                    self.push_sync_log(format!("FamilySearch authentication error: {err}"));
                    self.set_error(err);
                }
            }
        }
    }

    fn start_fs_auth_poller(&mut self, cx: &mut Context<Self>) {
        if self.fs_auth_poller_running {
            return;
        }
        self.fs_auth_poller_running = true;
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let should_stop = this
                        .update(&mut cx, |this, cx| {
                            this.drain_fs_auth_events(cx);

                            // Check for auto callback
                            this.check_auto_oauth_callback(cx);

                            cx.notify();
                            !this.fs_auth_in_progress
                                && this.fs_auth_rx.is_none()
                                && this.fs_callback_rx.is_none()
                                && this.fs_pending_auth.is_none()
                        })
                        .unwrap_or(true);

                    if should_stop {
                        let _ = this.update(&mut cx, |this, _| {
                            this.fs_auth_poller_running = false;
                        });
                        break;
                    }

                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                }
            }
        })
        .detach();
    }

    fn check_auto_oauth_callback(&mut self, cx: &mut Context<Self>) {
        eprintln!(
            "DEBUG: check_auto_oauth_callback called: fs_auth_in_progress={}, fs_pending_auth_some={}, fs_auto_callback_received={}, fs_callback_rx_some={}",
            self.fs_auth_in_progress,
            self.fs_pending_auth.is_some(),
            self.fs_auto_callback_received,
            self.fs_callback_rx.is_some()
        );
        if let Some(start) = self.fs_pending_auth_started {
            eprintln!(
                "DEBUG: fs_pending_auth_started elapsed={:?}",
                start.elapsed()
            );
        }
        // If a pending auth was started, check for timeout first
        if let Some(start) = self.fs_pending_auth_started {
            if !self.fs_auto_callback_received
                && !self.fs_auth_in_progress
                && self.fs_pending_auth.is_some()
            {
                const TIMEOUT_SECS: u64 = 60;
                if start.elapsed() > Duration::from_secs(TIMEOUT_SECS) {
                    log::info!("OAuth callback timeout reached ({}s)", TIMEOUT_SECS);
                    self.push_sync_log(
                        "Tiempo de espera para callback agotado. Por favor ingresa la URL del callback manualmente o reintenta."
                            .to_string(),
                    );
                    // Clear auto-callback receiver so UI falls back to manual
                    self.fs_callback_rx = None;
                    self.fs_pending_auth_started = None;
                    // Note: Don't clear fs_pending_auth - allow manual callback input to continue
                    return;
                }
            }
        }

        // Check if we have a pending auth with a callback receiver
        if self.fs_auth_in_progress
            || self.fs_pending_auth.is_none()
            || self.fs_auto_callback_received
        {
            return;
        }

        if self.fs_callback_rx.is_none() {
            log::debug!("check_auto_oauth_callback: fs_callback_rx is None");
            return;
        }

        // Try to receive callback without blocking
        if let Some(rx) = self.fs_callback_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    log::info!("Auto-received OAuth callback from server");
                    self.push_sync_log("Callback received automatically from browser.".to_string());

                    // Mark that we received callback automatically to prevent double-processing
                    self.fs_auto_callback_received = true;

                    let pending = self
                        .fs_pending_auth
                        .clone()
                        .expect("fs_pending_auth should exist");

                    let callback = OAuthCallback {
                        code: result.code,
                        state: result.state,
                    };

                    // Validate state
                    if callback.state != pending.pkce.state {
                        self.set_error("OAuth state mismatch in automatic callback".to_string());
                        return;
                    }

                    // Clear pending start timestamp — we're processing it now
                    self.fs_pending_auth_started = None;

                    log::info!("State validation passed, proceeding with token exchange");
                    // Process the callback directly
                    if let Err(err) = self.execute_fs_token_exchange(cx, pending, callback) {
                        self.set_error(format!("procesar callback FamilySearch: {err:#}"));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    log::debug!("check_auto_oauth_callback: TryRecvError::Empty");
                    // Still waiting for callback, put receiver back
                    self.fs_callback_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Receiver disconnected: stop waiting for auto-callback and fall back to manual input
                    log::debug!(
                        "OAuth callback receiver disconnected - falling back to manual input"
                    );
                    self.push_sync_log(
                        "The callback server disconnected. Use manual input or retry.".to_string(),
                    );
                    self.fs_callback_rx = None;
                    self.fs_pending_auth = None;
                    self.fs_pending_auth_started = None;
                    self.set_info("The callback server disconnected. Please paste the callback URL or try connecting again.".to_string());
                    return;
                }
            }
        }
    }

    fn load_fs_settings_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.fs_config_loaded {
            return;
        }
        match self.do_load_fs_settings(cx) {
            Ok(()) => self.fs_config_loaded = true,
            Err(err) => self.set_error(format!("familysearch settings: {err:#}")),
        }
        cx.notify();
    }

    fn do_load_fs_settings(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let config = read_fs_runtime_config_blocking(&self.db_path)?;
        self.fs_config_path = config.config_path.clone();

        self.fs_input_client_id.update(cx, |input, _| {
            input.set_content(config.client_id.clone());
        });
        self.fs_input_authorization_url.update(cx, |input, _| {
            input.set_content(config.authorization_url.clone());
        });
        self.fs_input_token_url.update(cx, |input, _| {
            input.set_content(config.token_url.clone());
        });
        self.fs_input_redirect_uri.update(cx, |input, _| {
            input.set_content(config.redirect_uri.clone());
        });
        self.refresh_fs_session_state()?;
        Ok(())
    }

    fn save_fs_settings(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let path = self.fs_config_path.clone();
        let client_id = self
            .fs_input_client_id
            .read(cx)
            .content()
            .trim()
            .to_string();
        let authorization_url = self
            .fs_input_authorization_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let token_url = self
            .fs_input_token_url
            .read(cx)
            .content()
            .trim()
            .to_string();
        let redirect_uri = self
            .fs_input_redirect_uri
            .read(cx)
            .content()
            .trim()
            .to_string();

        let form = FsConfigForm {
            client_id: client_id.clone(),
            authorization_url: authorization_url.clone(),
            token_url: token_url.clone(),
            redirect_uri: redirect_uri.clone(),
        };
        write_fs_config_file(&path, &form)?;

        let inferred_api_base_url =
            infer_fs_api_base_url_from_identity_urls(&authorization_url, &token_url)
                .unwrap_or_else(|| "https://api.familysearch.org".to_string());

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_client_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [client_id.as_str()],
        )
        .context("upsert metadata.fs_client_id")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_authorization_url', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [authorization_url.as_str()],
        )
        .context("upsert metadata.fs_authorization_url")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_token_url', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [token_url.as_str()],
        )
        .context("upsert metadata.fs_token_url")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_redirect_uri', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [redirect_uri.as_str()],
        )
        .context("upsert metadata.fs_redirect_uri")?;
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('fs_api_base_url', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [inferred_api_base_url.as_str()],
        )
        .context("upsert metadata.fs_api_base_url")?;

        self.set_info(format!(
            "Configuracion FamilySearch guardada en {}",
            path.display()
        ));
        Ok(())
    }

    fn disconnect_familysearch(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if let Some(token) = self.sync_cancel_token.as_ref() {
            token.cancel();
        }
        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        conn.execute("DELETE FROM metadata WHERE key = 'fs_access_token'", [])
            .context("delete metadata.fs_access_token")?;
        conn.execute("DELETE FROM metadata WHERE key = 'fs_username'", [])
            .context("delete metadata.fs_username")?;
        self.fs_connected = false;
        self.fs_username = None;
        self.reset_sync_runtime_state();
        self.sync_poller_running = false;
        self.fs_pending_auth = None;
        self.fs_auth_in_progress = false;
        self.fs_auth_rx = None;
        self.fs_auth_poller_running = false;
        self.fs_auto_callback_received = false;
        self.fs_input_callback_url.update(cx, |input, _| {
            input.clear();
        });
        self.set_info("Sesion FamilySearch desconectada.".to_string());
        Ok(())
    }

    fn load_book_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.book_loaded || self.book_loading {
            return;
        }
        self.book_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        let root_person_id = self.root_person_id.clone();
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let root_id = if root_person_id.trim().is_empty() {
                            None
                        } else {
                            Some(root_person_id.as_str())
                        };
                        let markdown = db::book::generate_book_markdown(&conn, root_id, "es")
                            .context("generate book")?;
                        Ok::<_, anyhow::Error>(markdown)
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.book_loading = false;
                    match result {
                        Ok(markdown) => {
                            this.book_markdown = Some(markdown);
                            this.book_loaded = true;
                        }
                        Err(err) => this.set_error(format!("book: {err:#}")),
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn load_dna_for_person(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.dna_person_id.as_deref() == Some(&person_id)
            && (self.dna_loaded || self.dna_loading)
        {
            return;
        }
        self.dna_loading = true;
        self.dna_loaded = false;
        self.dna_person_id = Some(person_id.clone());
        self.dna_summary = None;
        self.dna_ethnicity = None;
        self.dna_matches = None;
        self.dna_painter = None;
        self.dna_haplogroups = None;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move { Self::load_dna_snapshot(&db_path, &pid) })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna_loading = false;
                        match result {
                            Ok((summary, ethnicity, matches, painter, haplogroups, traits)) => {
                                this.dna_summary = Some(summary);
                                this.dna_ethnicity = Some(ethnicity);
                                this.dna_matches = Some(matches);
                                this.dna_painter = Some(painter);
                                this.dna_haplogroups = Some(haplogroups);
                                this.dna_traits = Some(traits);
                                this.dna_loaded = true;
                            }
                            Err(err) => {
                                this.dna_loaded = false;
                                this.set_error(format!("load DNA {person_id}: {err:#}"));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    fn load_dna_snapshot(
        db_path: &Path,
        person_id: &str,
    ) -> Result<(
        familybook::db::dna::DnaSummary,
        familybook::db::dna::DnaEthnicityResponse,
        familybook::db::dna::DnaMatchesResponse,
        familybook::db::dna::DnaPainterResponse,
        familybook::db::dna::DnaHaplogroupsResponse,
        familybook::db::dna::DnaTraitsResponse,
    )> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let summary =
            familybook::db::dna::get_dna_summary(&conn, person_id).context("dna summary")?;
        let ethnicity =
            familybook::db::dna::get_dna_ethnicity(&conn, person_id).context("dna ethnicity")?;
        let matches =
            familybook::db::dna::get_dna_matches(&conn, person_id).context("dna matches")?;
        let painter =
            familybook::db::dna::get_dna_painter(&conn, person_id).context("dna painter")?;
        let haplogroups = familybook::db::dna::get_dna_haplogroups(&conn, person_id)
            .context("dna haplogroups")?;
        let traits = familybook::db::dna::get_dna_traits(&conn, person_id).context("dna traits")?;
        Ok((summary, ethnicity, matches, painter, haplogroups, traits))
    }

    fn on_navigate_to(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.active_view = view;
        match view {
            View::Historical => self.load_historical_if_needed(cx),
            View::Dedupe => self.load_dedupe_if_needed(cx),
            View::Info => self.load_db_status_if_needed(cx),
            View::Sync => self.load_sync_if_needed(cx),
            View::Book => self.load_book_if_needed(cx),
            View::Settings => self.load_fs_settings_if_needed(cx),
            View::Dna => {
                if let Some(pid) = self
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

    fn on_global_key_down(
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
            if self.notice.is_some() {
                self.notice = None;
                handled = true;
            }
            if self.rel_link_mode.is_some() {
                self.rel_link_mode = None;
                self.rel_link_input.update(cx, |i, _| i.clear());
                handled = true;
            }
            if self.rel_delete_confirm.is_some() {
                self.rel_delete_confirm = None;
                handled = true;
            }
            if self.person_delete_confirm.is_some() {
                self.person_delete_confirm = None;
                handled = true;
            }
            if self.theme_combo_open {
                self.theme_combo_open = false;
                handled = true;
            }
            if self.auto_backup_restore_confirm.is_some() {
                self.auto_backup_restore_confirm = None;
                handled = true;
            }
            if self.person_edit_mode {
                self.cancel_person_edit(cx);
                handled = true;
            }
            if self.historical_form_show {
                self.historical_form_show = false;
                handled = true;
            }
            if handled {
                cx.notify();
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
                self.on_navigate_to(View::Explorer, window, cx);
                let handle = self.search_input.read(cx).focus_handle.clone();
                window.focus(&handle);
                cx.stop_propagation();
            }
            "=" | "+" => {
                if self.active_view == View::Tree {
                    self.apply_zoom(1.12, None);
                    cx.notify();
                    cx.stop_propagation();
                }
            }
            "-" => {
                if self.active_view == View::Tree {
                    self.apply_zoom(0.89, None);
                    cx.notify();
                    cx.stop_propagation();
                } else {
                    self.on_navigate_to(View::Settings, window, cx);
                    cx.stop_propagation();
                }
            }
            "0" => {
                if self.active_view == View::Tree {
                    self.zoom = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                    cx.notify();
                    cx.stop_propagation();
                } else {
                    self.on_navigate_to(View::Info, window, cx);
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }
}

impl Render for GpuiRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree_empty = self.person_lookup.is_empty()
            && !self.people_lookup_loading
            && self.root_person_id.is_empty();
        let show_wizard = tree_empty
            && matches!(
                self.active_view,
                View::Tree | View::Connections | View::Book
            );
        let content: gpui::AnyElement = if show_wizard {
            self.render_empty_wizard(cx).into_any_element()
        } else {
            match self.active_view {
                View::Tree => self.render_tree_view(window, cx).into_any_element(),
                View::Explorer => self.render_explorer(cx).into_any_element(),
                View::Connections => self.render_connections(cx).into_any_element(),
                View::Dna => self.render_dna(cx),
                View::Historical => self.render_historical(cx).into_any_element(),
                View::Dedupe => self.render_dedupe(cx).into_any_element(),
                View::Sync => self.render_sync(cx).into_any_element(),
                View::Data => self.render_data(cx).into_any_element(),
                View::Book => self.render_book(cx).into_any_element(),
                View::Info => self.render_info(cx).into_any_element(),
                View::Settings => self.render_settings(cx).into_any_element(),
            }
        };
        let has_modal = self.person_form.is_some();
        let sync_running = self.sync_running;

        let t = &self.theme;
        let content_row = div()
            .id("workspace-body")
            .flex_grow()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .font_family(ZED_UI_FONT)
            .line_height(px(18.0))
            .text_color(t.tokens.colors.text.primary)
            .child(
                div()
                    .flex_grow()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .child(content),
            );

        let mut root = div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.0))
            .relative()
            .bg(t.tokens.colors.bg.app)
            .on_key_down(cx.listener(Self::on_global_key_down));

        if sync_running {
            root = root.child(self.render_sync_status_strip(cx));
        }

        root = root.child(content_row);
        root = root.child(self.render_bottom_status_bar());

        if has_modal {
            let modal = self.render_person_form_modal(cx);
            root = root.child(modal);
        }

        if let Some(notice) = self.notice.clone() {
            let (border, bg) = if notice.level == NoticeLevel::Error {
                (rgb(0xE06C75), rgb(0x2C1E22))
            } else {
                (rgb(0x56B6C2), rgb(0x1F3A5E))
            };
            root = root.child(
                div()
                    .absolute()
                    .left(px(16.0))
                    .right(px(16.0))
                    .bottom(px(16.0))
                    .p_2()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .text_xs()
                    .text_color(rgb(0xE2E8F4))
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(notice.message)
                    .child(
                        div()
                            .id("close_notice_global")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(rgb(0x5C6370))
                            .bg(rgb(0x21252B))
                            .cursor_pointer()
                            .hover(|h| h.bg(rgb(0x2C313C)))
                            .child("Close")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.notice = None;
                                cx.notify();
                            })),
                    ),
            );
        }

        root
    }
}

impl GpuiRoot {
    fn status_segment(&self, text: impl Into<SharedString>, accent: bool) -> gpui::Div {
        let t = &self.theme;
        div()
            .h(px(16.0))
            .px_1()
            .flex()
            .items_center()
            .text_xs()
            .text_color(if accent {
                t.tokens.colors.text.primary
            } else {
                t.tokens.colors.text.muted
            })
            .child(text.into())
    }

    fn status_divider(&self) -> gpui::Div {
        let t = &self.theme;
        div()
            .h(px(12.0))
            .w(px(1.0))
            .bg(t.tokens.colors.border.muted)
    }

    fn render_bottom_status_bar(&self) -> impl IntoElement {
        let t = &self.theme;
        let person_count = self.person_lookup.len();
        let is_loading = self.tree_loading || self.people_lookup_loading;

        // LEFT: person count, loading indicator, sync status, tree zoom
        let mut left = div()
            .flex()
            .items_center()
            .flex_grow()
            .min_h(px(0.0))
            .overflow_hidden()
            .gap_0p5()
            .child(self.status_segment(format!("{person_count} people"), false));

        if is_loading {
            left = left
                .child(self.status_divider())
                .child(self.status_segment("Loading...", true));
        }

        if self.sync_running {
            let sync_label = if self.sync_queue_count > 0 {
                format!("Active sync - {} in queue", self.sync_queue_count)
            } else {
                "Active sync".to_string()
            };
            left = left
                .child(self.status_divider())
                .child(self.status_segment(sync_label, true));
        } else if self.sync_queue_count > 0 {
            left = left
                .child(self.status_divider())
                .child(self.status_segment(format!("{} in queue", self.sync_queue_count), false));
        }

        if self.active_view == View::Tree {
            let zoom_pct = (self.zoom * 100.0).round() as i32;
            left = left
                .child(self.status_divider())
                .child(self.status_segment(format!("Zoom {zoom_pct}%"), false));
        }

        // RIGHT: FamilySearch connection dot
        let (fs_dot_color, fs_label) = if self.fs_connected {
            (t.tokens.colors.status.success, "FamilySearch")
        } else {
            (t.tokens.colors.text.disabled, "FamilySearch")
        };

        let fs_pill = div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(fs_dot_color))
            .child(
                div()
                    .text_xs()
                    .text_color(if self.fs_connected {
                        t.tokens.colors.text.secondary
                    } else {
                        t.tokens.colors.text.disabled
                    })
                    .child(fs_label),
            );

        div()
            .id("global_status_bar")
            .w_full()
            .h(px(22.0))
            .px_2()
            .border_t_1()
            .border_color(t.tokens.colors.border.muted)
            .bg(t.tokens.colors.bg.panel_muted)
            .flex()
            .items_center()
            .justify_between()
            .child(left)
            .child(fs_pill)
    }

    fn render_sync_status_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let completed = self.sync_progress_completed;
        let total = self.sync_progress_total;
        let detail = self.sync_progress_detail.clone();
        let queue_count = self.sync_queue_count;

        let mode_label = match self.sync_worker_mode {
            Some(FsWorkerMode::ImportTree) => "Importing tree",
            Some(FsWorkerMode::StubSync) => "Syncing profiles",
            _ => "Syncing",
        };

        let progress_ratio = if total > 0 {
            (completed as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0_f32
        };

        let counter_text = if total > 0 {
            format!("{completed} / {total}")
        } else if queue_count > 0 {
            format!("{queue_count} in queue")
        } else {
            "Iniciando...".to_string()
        };

        let bar_w = 180.0_f32;
        let fill_w = bar_w * progress_ratio;

        let detail_short = if detail.trim().is_empty() {
            "Preparando...".to_string()
        } else {
            detail.chars().take(72).collect::<String>()
        };

        div()
            .w_full()
            .h(px(30.0))
            .bg(t.tokens.colors.bg.surface)
            .border_b_1()
            .border_color(t.tokens.colors.border.muted)
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            // mode label
            .child(
                div()
                    .text_size(t.text_xs())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.tokens.colors.status.info)
                    .child(format!("⟳ {mode_label}")),
            )
            // visual progress bar
            .child(
                div()
                    .w(px(bar_w))
                    .h(px(5.0))
                    .rounded(px(t.tokens.density.radius.xs))
                    .bg(t.tokens.colors.border.muted)
                    .flex()
                    .child(
                        div()
                            .h_full()
                            .w(px(fill_w))
                            .rounded(px(t.tokens.density.radius.xs))
                            .bg(t.tokens.colors.status.info),
                    ),
            )
            // counter
            .child(
                div()
                    .text_size(t.text_xs())
                    .text_color(t.tokens.colors.text.secondary)
                    .child(counter_text),
            )
            // detail (flex-grow to take remaining space)
            .child(
                div()
                    .flex_1()
                    .text_size(t.text_xs())
                    .text_color(t.tokens.colors.text.muted)
                    .child(detail_short),
            )
            // stop button
            .child(
                div()
                    .id("sync_stop_strip_btn")
                    .px_2()
                    .py_0p5()
                    .rounded(px(t.tokens.density.radius.sm))
                    .border_1()
                    .border_color(t.tokens.colors.status.error.opacity(0.6))
                    .bg(t.tokens.colors.status.error.opacity(0.10))
                    .text_size(t.text_xs())
                    .text_color(t.tokens.colors.status.error)
                    .cursor_pointer()
                    .hover(|h| h.bg(t.tokens.colors.status.error.opacity(0.20)))
                    .child("■ Detener")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request_stop_sync_worker();
                        cx.notify();
                    })),
            )
    }
}
/// Extrae el anio de un texto de fecha libre ("15 MAR 1935", "1935", etc.).
fn extract_year_from_text(text: &str) -> Option<i32> {
    familybook::domain::text::extract_year(text)
}
