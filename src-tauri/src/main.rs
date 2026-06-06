#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod capture;
mod commands;
mod db;
mod models;
mod source;
mod state;

use crate::state::AppState;
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Capture shortcut: ⌥C (Option + C).
    // Workflow:
    //   1. user presses ⌘C in any app (ChatGPT, Safari, anything) to
    //      put text on the clipboard — as many times as they want
    //   2. each press of ⌥C ships the clipboard into KnowledgeKeeper
    let capture_shortcut = Shortcut::new(Some(Modifiers::ALT), Code::KeyC);

    tauri::Builder::default()
        // Single-instance: if the user double-clicks the app a second time,
        // just surface the existing window instead of spawning another
        // process (which would create a duplicate menu-bar tray icon).
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if shortcut == &capture_shortcut {
                        let app = app.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let state = app.state::<Arc<AppState>>();
                            match commands::capture_now(app.clone(), state) {
                                Ok(Some(id)) => log::info!("captured clip #{id}"),
                                Ok(None) => log::info!("capture had no selection"),
                                Err(e) => log::error!("capture failed: {e}"),
                            }
                        });
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::list_notebooks,
            commands::create_notebook,
            commands::rename_notebook,
            commands::delete_notebook,
            commands::list_clips,
            commands::get_clip,
            commands::create_clip,
            commands::update_clip,
            commands::delete_clip,
            commands::move_clip,
            commands::list_tags,
            commands::related_clips,
            commands::reenqueue_ai,
            commands::open_main_window,
            commands::ollama_ping,
            commands::ask_clip,
            commands::get_settings,
            commands::set_ollama_model,
            commands::capture_now,
            commands::open_accessibility_settings,
        ])
        .setup(move |app| {
            // Hide from Dock on macOS — menu-bar app behaviour.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Open the DB under the app's data dir.
            let data_dir = app.path().app_data_dir().expect("app data dir");
            std::fs::create_dir_all(&data_dir).ok();
            let db_path = data_dir.join("knowledgekeeper.sqlite");
            log::info!("db at {}", db_path.display());
            let conn = db::open(&db_path).expect("open db");

            let stored_model = db::get_setting(&conn, "ollama_model")
                .ok()
                .flatten()
                .unwrap_or_else(|| ai::DEFAULT_MODEL.to_string());

            let state = Arc::new(AppState::new(conn, stored_model));
            app.manage(state.clone());

            // Register the global capture shortcut.
            if let Err(e) = app.global_shortcut().register(capture_shortcut) {
                log::error!("failed to register ⌥C shortcut: {e}");
            }

            // Build the tray menu.
            let open_item = MenuItem::with_id(app, "open", "Open Workspace", true, None::<&str>)?;
            let capture_item = MenuItem::with_id(
                app,
                "capture",
                "Save Clipboard  (⌥C)",
                true,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&open_item, &capture_item, &sep, &quit_item],
            )?;

            // Load the dedicated template tray icon (transparent bg + dark glyph,
            // macOS inverts it automatically for light/dark menu bars).
            let tray_icon_bytes = include_bytes!("../icons/tray@2x.png");
            let tray_image = tauri::image::Image::from_bytes(tray_icon_bytes)
                .unwrap_or_else(|_| tauri::image::Image::new_owned(vec![0, 0, 0, 0], 1, 1));

            let _tray = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("KnowledgeKeeper")
                .icon(tray_image)
                .icon_as_template(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "capture" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let state = app.state::<Arc<AppState>>();
                            let _ = commands::capture_now(app.clone(), state);
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(app)?;

            // Spawn AI worker.
            ai::spawn_worker(app.handle().clone(), state.clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            // Hide the window instead of closing it — the app keeps running in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
