mod actions;
mod archive;
mod classify;
mod commands;
mod config;
mod journal;
mod paths;
mod watcher;

use std::sync::{Mutex, MutexGuard};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent, Wry};

pub struct AppState {
    pub config: Mutex<config::AppConfig>,
    pub journal: Mutex<Vec<journal::JournalRecord>>,
    pub config_path: std::path::PathBuf,
    pub journal_path: std::path::PathBuf,
    pub watch: Mutex<Option<watcher::WatchRuntime>>,
    pub tray_toggle: Mutex<Option<MenuItem<Wry>>>,
}

pub fn lock_mutex<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn update_tray(app: &tauri::AppHandle, watching: bool) {
    let state = app.state::<AppState>();
    let item = lock_mutex(&state.tray_toggle).clone();
    if let Some(item) = item {
        let label = if watching {
            "Pause watching"
        } else {
            "Resume watching"
        };
        let _ = item.set_text(label);
    }
}

impl AppState {
    fn load() -> Result<Self, String> {
        let dir = config::data_dir();
        std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        let config_path = dir.join("config.json");
        let journal_path = dir.join("journal.json");
        let config = match config::load(&config_path) {
            Ok(config) => config,
            Err(err) => {
                eprintln!("desk keeper config: {err}");
                config::AppConfig::default()
            }
        };
        let journal = match journal::load(&journal_path) {
            Ok(records) => records,
            Err(err) => {
                eprintln!("desk keeper journal: {err}");
                Vec::new()
            }
        };
        Ok(Self {
            config: Mutex::new(config),
            journal: Mutex::new(journal),
            config_path,
            journal_path,
            watch: Mutex::new(None),
            tray_toggle: Mutex::new(None),
        })
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let state = AppState::load().map_err(std::io::Error::other)?;
            let watching = lock_mutex(&state.config).watch_enabled;
            app.manage(state);
            setup_tray(app.handle())?;
            if watching {
                if let Err(err) = watcher::start(app.handle()) {
                    eprintln!("desk keeper watch: {err}");
                    lock_mutex(&app.state::<AppState>().config).watch_enabled = false;
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::suggest_paths,
            commands::save_config,
            commands::preview,
            commands::apply,
            commands::shelf,
            commands::reveal,
            commands::activity,
            commands::undo,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Desk Keeper")
        .run(|_app, _event| {});
}

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let watching = lock_mutex(&app.state::<AppState>().config).watch_enabled;
    let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
    let toggle = MenuItem::with_id(
        app,
        "toggle-watch",
        if watching {
            "Pause watching"
        } else {
            "Resume watching"
        },
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &quit])?;
    *lock_mutex(&app.state::<AppState>().tray_toggle) = Some(toggle.clone());

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Desk Keeper")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "toggle-watch" => toggle_from_tray(app),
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
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn toggle_from_tray(app: &tauri::AppHandle) {
    let mut config = lock_mutex(&app.state::<AppState>().config).clone();
    config.watch_enabled = !config.watch_enabled;
    if let Err(err) = commands::save_config(app.clone(), config) {
        eprintln!("desk keeper tray: {err}");
    }
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
