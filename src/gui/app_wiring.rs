use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::OnceLock;

use anyhow::{Context as AnyhowContext, Result, anyhow};
use gpui::{
    App, Application, AssetSource, Bounds, Menu, MenuItem, SharedString, SystemMenuType,
    WindowBounds, WindowOptions, prelude::*, px, size,
};

use super::*;

/// Asset source that maps `/assets/<rel>` virtual paths to real files under `assets_path`.
/// Used by GPUI's `img()` to load local portrait and media images.
pub(crate) struct FamilybookAssets {
    pub(crate) base: PathBuf,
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

pub(crate) fn shared_worker_runtime() -> Result<&'static tokio::runtime::Runtime> {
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

pub(crate) fn setup_native_app_menu(cx: &mut App) {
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
