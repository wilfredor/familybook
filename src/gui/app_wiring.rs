use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::OnceLock;

use anyhow::{Context as AnyhowContext, Result, anyhow};
#[cfg(target_os = "macos")]
use gpui::SystemMenuType;
use gpui::{
    App, Application, AssetSource, Bounds, Menu, MenuItem, SharedString, WindowBounds,
    WindowOptions, prelude::*, px, size,
};

use super::i18n::{self, Lang};
use super::messages::AppMessage;
use super::*;
use super::{
    MenuAbout, MenuEditCopy, MenuEditCut, MenuEditPaste, MenuEditRedo, MenuEditSelectAll,
    MenuEditUndo, MenuExportDnaAll, MenuExportDnaEthnicity, MenuExportDnaMatches,
    MenuExportDnaSegments, MenuExportDnaTraits, MenuExportGedcom, MenuExportSqlite,
    MenuExportTreePdf, MenuExportTreeSvg, MenuExportZip, MenuImportBackup, MenuImportFromFs,
    MenuGoAnniversaries, MenuImportGedcom, MenuVerifyDb,
};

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

        // Serve dynamically generated fan-chart label SVGs from the in-memory cache.
        if let Some(key_str) = relative.strip_prefix("fan-labels/") {
            if let Ok(key) = key_str.parse::<u64>() {
                if let Ok(cache) = crate::gui::views::tree_fan::FAN_LABEL_SVG_CACHE.lock() {
                    return Ok(cache.get(&key).map(|b| Cow::Owned(b.clone())));
                }
            }
            return Ok(None);
        }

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

fn dispatch_message(msg: AppMessage, cx: &mut App) {
    let target = cx
        .active_window()
        .or_else(|| cx.window_stack().and_then(|stack| stack.into_iter().next()))
        .or_else(|| cx.windows().into_iter().next());
    let Some(window_handle) = target else {
        return;
    };
    cx.defer(move |cx| {
        let _ = cx.update_window(window_handle, |root_view, _window, cx| {
            if let Ok(root) = root_view.downcast::<GpuiRoot>() {
                root.update(cx, |root, cx| {
                    root.handle_message(msg, cx);
                });
            }
        });
    });
}

/// Builds the native menu bar using the given language.
/// Call this at startup and again whenever the language changes.
pub(crate) fn build_menus(lang: Lang) -> Vec<Menu> {
    let t = i18n::t(lang);
    vec![
        Menu {
            name: "FamilyBook".into(),
            items: vec![
                MenuItem::action(t.menu_about, MenuAbout),
                MenuItem::separator(),
                MenuItem::action(t.menu_settings, MenuGoSettings),
                MenuItem::separator(),
                #[cfg(target_os = "macos")]
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                #[cfg(target_os = "macos")]
                MenuItem::separator(),
                MenuItem::action(t.menu_quit, MenuQuit),
            ],
        },
        Menu {
            name: t.menu_file.into(),
            items: vec![
                MenuItem::action(t.menu_new_project, MenuNewProject),
                MenuItem::separator(),
                MenuItem::action(t.menu_open_project, MenuOpenFbook),
                MenuItem::action(t.menu_recent_projects, MenuRecentFbooks),
                MenuItem::separator(),
                MenuItem::action(t.menu_save, MenuSaveProject),
                MenuItem::action(t.menu_save_as, MenuSaveFbook),
                MenuItem::separator(),
                MenuItem::submenu(Menu {
                    name: t.menu_import.into(),
                    items: vec![
                        MenuItem::action(t.menu_import_gedcom, MenuImportGedcom),
                        MenuItem::action(t.menu_import_backup, MenuImportBackup),
                        MenuItem::separator(),
                        MenuItem::action(t.menu_import_from_fs, MenuImportFromFs),
                    ],
                }),
                MenuItem::submenu(Menu {
                    name: t.menu_export.into(),
                    items: vec![
                        MenuItem::submenu(Menu {
                            name: t.menu_export_tree.into(),
                            items: vec![
                                MenuItem::action(t.menu_export_tree_svg, MenuExportTreeSvg),
                                MenuItem::action(t.menu_export_tree_pdf, MenuExportTreePdf),
                            ],
                        }),
                        MenuItem::submenu(Menu {
                            name: t.menu_export_dna.into(),
                            items: vec![
                                MenuItem::action(t.menu_export_dna_all, MenuExportDnaAll),
                                MenuItem::separator(),
                                MenuItem::action(t.menu_export_dna_matches, MenuExportDnaMatches),
                                MenuItem::action(t.menu_export_dna_segments, MenuExportDnaSegments),
                                MenuItem::action(t.menu_export_dna_traits, MenuExportDnaTraits),
                                MenuItem::action(t.menu_export_dna_ethnicity, MenuExportDnaEthnicity),
                            ],
                        }),
                        MenuItem::separator(),
                        MenuItem::action(t.menu_export_gedcom, MenuExportGedcom),
                        MenuItem::action(t.menu_export_sqlite, MenuExportSqlite),
                        MenuItem::action(t.menu_export_zip, MenuExportZip),
                    ],
                }),
                MenuItem::separator(),
                MenuItem::action(t.menu_close_project, MenuCloseProject),
            ],
        },
        Menu {
            name: t.menu_edit.into(),
            items: vec![
                MenuItem::action(t.menu_undo, MenuEditUndo),
                MenuItem::action(t.menu_redo, MenuEditRedo),
                MenuItem::separator(),
                MenuItem::action(t.menu_cut, MenuEditCut),
                MenuItem::action(t.menu_copy, MenuEditCopy),
                MenuItem::action(t.menu_paste, MenuEditPaste),
                MenuItem::separator(),
                MenuItem::action(t.menu_select_all, MenuEditSelectAll),
            ],
        },
        Menu {
            name: t.menu_goto.into(),
            items: vec![
                MenuItem::action(t.menu_people, MenuGoExplorer),
                MenuItem::action(t.menu_tree, MenuGoTree),
                MenuItem::action(t.menu_events, MenuGoHistorical),
                MenuItem::action(t.menu_map, MenuGoMap),
                MenuItem::action(t.menu_dna, MenuGoDna),
                MenuItem::action(t.menu_relationship, MenuGoConnections),
                MenuItem::separator(),
                MenuItem::action(t.menu_book, MenuGoBook),
                MenuItem::action(t.menu_data, MenuGoData),
                MenuItem::action(t.menu_anniversaries, MenuGoAnniversaries),
            ],
        },
        Menu {
            name: t.menu_tools.into(),
            items: vec![
                MenuItem::action(t.menu_sync, MenuGoSync),
                MenuItem::action(t.menu_duplicates, MenuGoDedupe),
                MenuItem::separator(),
                MenuItem::action(t.menu_verify_db, MenuVerifyDb),
            ],
        },
        Menu {
            name: t.menu_help.into(),
            items: vec![
                MenuItem::action(t.menu_report_bug, MenuReportBug),
                MenuItem::action(t.menu_request_feature, MenuRequestFeature),
                MenuItem::separator(),
                MenuItem::action(t.menu_info, MenuGoInfo),
            ],
        },
    ]
}

pub(crate) fn setup_native_app_menu(cx: &mut App, lang: Lang) {
    cx.on_action(|_: &MenuQuit, cx| dispatch_message(AppMessage::QuitApp, cx));
    cx.on_action(|_: &MenuGoExplorer, cx| navigate_active_window_to(View::Explorer, cx));
    cx.on_action(|_: &MenuGoTree, cx| navigate_active_window_to(View::Tree, cx));
    cx.on_action(|_: &MenuGoConnections, cx| navigate_active_window_to(View::Connections, cx));
    cx.on_action(|_: &MenuGoHistorical, cx| navigate_active_window_to(View::Historical, cx));
    cx.on_action(|_: &MenuGoMap, cx| navigate_active_window_to(View::Map, cx));
    cx.on_action(|_: &MenuGoDna, cx| navigate_active_window_to(View::Dna, cx));
    cx.on_action(|_: &MenuGoBook, cx| navigate_active_window_to(View::Book, cx));
    cx.on_action(|_: &MenuGoSync, cx| navigate_active_window_to(View::Sync, cx));
    cx.on_action(|_: &MenuGoData, cx| navigate_active_window_to(View::Data, cx));
    cx.on_action(|_: &MenuGoDedupe, cx| navigate_active_window_to(View::Dedupe, cx));
    cx.on_action(|_: &MenuGoAnniversaries, cx| navigate_active_window_to(View::Anniversaries, cx));
    cx.on_action(|_: &MenuGoInfo, cx| navigate_active_window_to(View::Info, cx));
    cx.on_action(|_: &MenuGoSettings, cx| navigate_active_window_to(View::Settings, cx));
    cx.on_action(|_: &MenuReportBug, cx| {
        cx.open_url("https://github.com/wilfredor/familybook/issues/new/choose");
    });
    cx.on_action(|_: &MenuRequestFeature, cx| {
        cx.open_url("https://github.com/wilfredor/familybook/issues/new?labels=enhancement&title=Feature%3A+");
    });
    cx.on_action(|_: &MenuAbout, cx| navigate_active_window_to(View::Info, cx));
    cx.on_action(|_: &MenuOpenFbook, cx| dispatch_message(AppMessage::OpenFbook, cx));
    cx.on_action(|_: &MenuSaveFbook, cx| dispatch_message(AppMessage::ExportFbook, cx));
    cx.on_action(|_: &MenuSaveProject, cx| dispatch_message(AppMessage::SaveProject, cx));
    cx.on_action(|_: &MenuNewProject, cx| dispatch_message(AppMessage::NewProject, cx));
    cx.on_action(|_: &MenuNewProjectFromGedcom, cx| {
        dispatch_message(AppMessage::ImportGedcom, cx)
    });
    cx.on_action(|_: &MenuNewProjectFromBackup, cx| {
        dispatch_message(AppMessage::ImportBackup, cx)
    });
    cx.on_action(|_: &MenuNewProjectFromFamilySearch, cx| {
        dispatch_message(AppMessage::StartFamilySearchProject, cx)
    });
    cx.on_action(|_: &MenuCloseProject, cx| dispatch_message(AppMessage::CloseProject, cx));
    cx.on_action(|_: &MenuRecentFbooks, cx| dispatch_message(AppMessage::ShowRecentFbooks, cx));
    // Edit menu — Undo/Redo for person edits; Cut/Copy/Paste/SelectAll delegated to text fields
    cx.on_action(|_: &MenuEditUndo, cx| dispatch_message(AppMessage::UndoPersonEdit, cx));
    cx.on_action(|_: &MenuEditRedo, cx| dispatch_message(AppMessage::RedoPersonEdit, cx));
    cx.on_action(|_: &MenuEditCut, _cx| {});
    cx.on_action(|_: &MenuEditCopy, _cx| {});
    cx.on_action(|_: &MenuEditPaste, _cx| {});
    cx.on_action(|_: &MenuEditSelectAll, _cx| {});
    // Import submenu
    cx.on_action(|_: &MenuImportGedcom, cx| dispatch_message(AppMessage::ImportGedcom, cx));
    cx.on_action(|_: &MenuImportBackup, cx| dispatch_message(AppMessage::ImportBackup, cx));
    cx.on_action(|_: &MenuImportFromFs, cx| dispatch_message(AppMessage::StartFamilySearchProject, cx));
    // Export → Tree
    cx.on_action(|_: &MenuExportTreeSvg, cx| dispatch_message(AppMessage::ExportTreeSvg, cx));
    cx.on_action(|_: &MenuExportTreePdf, cx| dispatch_message(AppMessage::ExportTreePdf, cx));
    // Export → DNA
    cx.on_action(|_: &MenuExportDnaAll, cx| dispatch_message(AppMessage::ExportDnaCsv, cx));
    cx.on_action(|_: &MenuExportDnaMatches, cx| dispatch_message(AppMessage::ExportDnaMatchesCsv, cx));
    cx.on_action(|_: &MenuExportDnaSegments, cx| dispatch_message(AppMessage::ExportDnaSegmentsCsv, cx));
    cx.on_action(|_: &MenuExportDnaTraits, cx| dispatch_message(AppMessage::ExportDnaTraitsCsv, cx));
    cx.on_action(|_: &MenuExportDnaEthnicity, cx| dispatch_message(AppMessage::ExportDnaEthnicityCsv, cx));
    // Export → other formats
    cx.on_action(|_: &MenuExportGedcom, cx| dispatch_message(AppMessage::ExportGedcom, cx));
    cx.on_action(|_: &MenuExportSqlite, cx| dispatch_message(AppMessage::BackupSqlite, cx));
    cx.on_action(|_: &MenuExportZip, cx| dispatch_message(AppMessage::BackupZip, cx));
    // Tools
    cx.on_action(|_: &MenuVerifyDb, cx| {
        dispatch_message(AppMessage::ReloadDbStatus, cx);
        navigate_active_window_to(View::Data, cx);
    });

    cx.set_menus(build_menus(lang));
}

fn run_inner(db_path: PathBuf, assets_path: PathBuf, startup_error: Option<String>) -> Result<()> {
    Application::new()
        .with_assets(FamilybookAssets {
            base: assets_path.clone(),
        })
        .run(move |cx: &mut App| {
            cx.bind_keys(super::actions::default_key_bindings());
            // Load language preference from DB before building the menu so
            // it appears in the correct language from the very first frame.
            let initial_lang = familybook::db::open_connection(&db_path)
                .ok()
                .and_then(|conn| {
                    familybook::db::metadata::get(&conn, "ui_lang")
                        .ok()
                        .flatten()
                })
                .map(|code| i18n::Lang::from_code(&code))
                .unwrap_or_default();
            setup_native_app_menu(cx, initial_lang);
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let db_for_window = db_path.clone();
            let assets_for_window = assets_path.clone();
            let startup_error = startup_error.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |window, cx| {
                    let db_path = db_for_window.clone();
                    let assets_path = assets_for_window.clone();
                    let startup_error = startup_error.clone();
                    let root = cx.new(move |cx| {
                        GpuiRoot::new(
                            db_path,
                            assets_path,
                            startup_error.clone(),
                            initial_lang,
                            cx,
                        )
                    });
                    let close_guard = root.clone();
                    window.on_window_should_close(cx, move |_, cx| {
                        close_guard.update(cx, |root, cx| root.should_allow_window_close(cx))
                    });
                    root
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
