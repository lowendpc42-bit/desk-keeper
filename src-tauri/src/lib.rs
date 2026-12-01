mod actions;
mod archive;
mod classify;
mod commands;
mod config;
mod duplicates;
mod journal;
mod paths;
mod toast;
mod watcher;

use std::sync::{Mutex, MutexGuard};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent, Wry};

pub struct AppState {
    pub config: Mutex<config::AppConfig>,
    pub journal: Mutex<Vec<journal::JournalRecord>>,
    pub stats: Mutex<journal::TaskStats>,
    pub config_path: std::path::PathBuf,
    pub journal_path: std::path::PathBuf,
    pub stats_path: std::path::PathBuf,
    pub watch: Mutex<Option<watcher::WatchRuntime>>,
    pub tray_toggle: Mutex<Option<MenuItem<Wry>>>,
    pub tray_status: Mutex<Option<MenuItem<Wry>>>,
    pub tray_icon: Mutex<Option<TrayIcon>>,
    pub launch_file: Mutex<Option<String>>,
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

pub fn update_waiting(app: &tauri::AppHandle, count: u32) {
    let state = app.state::<AppState>();
    let tooltip = if count == 0 {
        "Orset".to_string()
    } else {
        format!("Orset · {count} waiting")
    };
    let label = if count == 0 {
        "Orset".to_string()
    } else {
        format!("{count} waiting")
    };
    {
        let icons = lock_mutex(&state.tray_icon);
        if let Some(icon) = icons.as_ref() {
            let _ = icon.set_tooltip(Some(&tooltip));
        }
    }
    {
        let status = lock_mutex(&state.tray_status);
        if let Some(item) = status.as_ref() {
            let _ = item.set_text(&label);
        }
    }
}

impl AppState {
    fn load() -> Result<Self, String> {
        let dir = config::data_dir();
        std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        let config_path = dir.join("config.json");
        let journal_path = dir.join("journal.json");
        let stats_path = dir.join("stats.json");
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
        let stats = match journal::load_stats(&stats_path) {
            Ok(stats) => stats,
            Err(err) => {
                eprintln!("desk keeper stats: {err}");
                journal::TaskStats::default()
            }
        };
        Ok(Self {
            config: Mutex::new(config),
            journal: Mutex::new(journal),
            stats: Mutex::new(stats),
            config_path,
            journal_path,
            stats_path,
            watch: Mutex::new(None),
            tray_toggle: Mutex::new(None),
            tray_status: Mutex::new(None),
            tray_icon: Mutex::new(None),
            launch_file: Mutex::new(None),
        })
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = file_arg(args) {
                let _ = app.emit("open-file", path);
            }
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let state = AppState::load().map_err(std::io::Error::other)?;
            let watching = lock_mutex(&state.config).watch_enabled;
            let start_in_tray = lock_mutex(&state.config).start_in_tray;
            let setup_complete = lock_mutex(&state.config).setup_complete;
            app.manage(state);
            let launch = file_arg(std::env::args());
            *lock_mutex(&app.state::<AppState>().launch_file) = launch.clone();
            setup_tray(app.handle())?;
            install_context_menu();
            toast::register();
            if watching {
                if let Err(err) = watcher::start(app.handle()) {
                    eprintln!("desk keeper watch: {err}");
                    lock_mutex(&app.state::<AppState>().config).watch_enabled = false;
                }
            }
            let show = launch.is_some() || !start_in_tray || !setup_complete;
            if show {
                show_main(app.handle());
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
            commands::preview_paths,
            commands::apply,
            commands::shelf,
            commands::reveal,
            commands::activity,
            commands::task_count,
            commands::undo,
            commands::undo_last,
            commands::set_waiting,
            commands::take_launch_file,
            commands::find_duplicates,
            commands::delete_duplicates,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Orset")
        .run(|_app, _event| {});
}

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let watching = lock_mutex(&app.state::<AppState>().config).watch_enabled;
    let status = MenuItem::with_id(app, "waiting", "Orset", false, None::<&str>)?;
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
    let menu = Menu::with_items(app, &[&status, &open, &toggle, &quit])?;
    *lock_mutex(&app.state::<AppState>().tray_toggle) = Some(toggle.clone());
    *lock_mutex(&app.state::<AppState>().tray_status) = Some(status);

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Orset")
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
    let icon = builder.build(app)?;
    *lock_mutex(&app.state::<AppState>().tray_icon) = Some(icon);
    Ok(())
}

fn file_arg<I>(args: I) -> Option<String>
where
    I: IntoIterator<Item = String>,
{
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--file" {
            return args.next().filter(|path| !path.trim().is_empty());
        }
        if let Some(path) = arg.strip_prefix("--file=") {
            let path = path.trim();
            if !path.is_empty() {
                return Some(path.to_string());
            }
        }
    }
    None
}

fn install_context_menu() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let command = format!("\"{}\" --file \"%1\"", exe.display());
    let _ = std::process::Command::new("reg")
        .args(["delete", r"HKCU\Software\Classes\*\shell\DeskKeeper", "/f"])
        .output();
    let _ = std::process::Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Classes\*\shell\Orset",
            "/ve",
            "/d",
            "File with Orset",
            "/f",
        ])
        .output();
    let _ = std::process::Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Classes\*\shell\Orset\command",
            "/ve",
            "/d",
            &command,
            "/f",
        ])
        .output();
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
