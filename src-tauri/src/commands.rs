use crate::actions::{self, PerformError};
use crate::classify::{self, PreviewResult};
use crate::config::{self, AppConfig};
use crate::journal::{ActionEvent, JournalRecord, JournalView, RecordStatus};
use crate::watcher;
use crate::{lock_mutex, update_tray, AppState};
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub autostart_warning: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestPaths {
    pub downloads: String,
    pub library: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WatchChanged {
    enabled: bool,
}

#[tauri::command]
pub fn get_config(state: State<AppState>) -> AppConfig {
    lock_mutex(&state.config).clone()
}

#[tauri::command]
pub fn suggest_paths() -> SuggestPaths {
    SuggestPaths {
        downloads: config::default_downloads(),
        library: config::default_library(),
    }
}

#[tauri::command]
pub fn save_config(app: AppHandle, mut config: AppConfig) -> Result<SaveResult, String> {
    config.watch_folders.retain(|folder| !folder.trim().is_empty());
    config::validate(&config)?;
    config::ensure_others(&config);
    {
        let state = app.state::<AppState>();
        *lock_mutex(&state.config) = config.clone();
        config::save(&state.config_path, &config)?;
    }
    let autostart_warning = sync_autostart(&app, config.launch_at_login);
    if config.watch_enabled {
        if let Err(err) = watcher::start(&app) {
            let state = app.state::<AppState>();
            let mut stored = lock_mutex(&state.config);
            stored.watch_enabled = false;
            let _ = config::save(&state.config_path, &stored);
            update_tray(&app, false);
            let _ = app.emit("watch-changed", WatchChanged { enabled: false });
            return Err(err);
        }
    } else {
        watcher::stop(&app);
    }
    update_tray(&app, config.watch_enabled);
    let _ = app.emit(
        "watch-changed",
        WatchChanged {
            enabled: config.watch_enabled,
        },
    );
    Ok(SaveResult { autostart_warning })
}

#[tauri::command]
pub async fn preview(app: AppHandle) -> Result<PreviewResult, String> {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    tauri::async_runtime::spawn_blocking(move || classify::preview_inbox(&config))
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn apply(app: AppHandle, sources: Vec<String>) -> Result<Vec<JournalView>, String> {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    let produced = tauri::async_runtime::spawn_blocking(move || {
        sources
            .into_iter()
            .map(|source| match actions::perform(Path::new(&source), &config) {
                Ok(record) => record,
                Err(PerformError::Policy(message) | PerformError::Failed(message)) => {
                    JournalRecord::failed(Path::new(&source), message)
                }
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|err| err.to_string())?;

    store_records(&app, &produced)?;
    for record in &produced {
        emit_record(&app, record);
    }
    Ok(produced.iter().map(JournalView::from_record).collect())
}

#[tauri::command]
pub fn shelf(state: State<AppState>) -> Vec<classify::ShelfRoot> {
    let config = lock_mutex(&state.config).clone();
    classify::shelf(&config)
}

#[tauri::command]
pub fn reveal(path: String) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("Choose a folder first.".into());
    }
    let target = Path::new(path);
    if !target.exists() {
        return Err("That folder is not on the desk yet.".into());
    }
    std::process::Command::new("explorer")
        .arg(target)
        .spawn()
        .map_err(|err| format!("Couldn't open that folder. {err}"))?;
    Ok(())
}

#[tauri::command]
pub fn activity(state: State<AppState>) -> Vec<JournalView> {
    lock_mutex(&state.journal)
        .iter()
        .rev()
        .take(200)
        .map(JournalView::from_record)
        .collect()
}

#[tauri::command]
pub async fn undo(app: AppHandle, id: String) -> Result<JournalView, String> {
    let record = {
        let state = app.state::<AppState>();
        let found = lock_mutex(&state.journal)
            .iter()
            .find(|record| record.id == id)
            .cloned();
        found
    };
    let Some(record) = record else {
        return Err("That activity entry is gone.".into());
    };
    if record.status != RecordStatus::Done {
        return Err("That entry can't be undone.".into());
    }
    let updated = tauri::async_runtime::spawn_blocking(move || actions::undo(&record))
        .await
        .map_err(|err| err.to_string())??;
    {
        let state = app.state::<AppState>();
        let mut journal = lock_mutex(&state.journal);
        if let Some(slot) = journal.iter_mut().find(|record| record.id == updated.id) {
            *slot = updated.clone();
        }
        crate::journal::save(&state.journal_path, &journal)?;
    }
    Ok(JournalView::from_record(&updated))
}

fn store_records(app: &AppHandle, records: &[JournalRecord]) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut journal = lock_mutex(&state.journal);
    journal.extend(records.iter().cloned());
    crate::journal::save(&state.journal_path, &journal)
}

fn emit_record(app: &AppHandle, record: &JournalRecord) {
    let name = if record.status == RecordStatus::Done {
        "action-done"
    } else {
        "action-error"
    };
    let _ = app.emit(name, ActionEvent::from_record(record));
}

fn sync_autostart(app: &AppHandle, enabled: bool) -> Option<String> {
    use tauri_plugin_autostart::ManagerExt;
    let result = if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    };
    result
        .err()
        .map(|err| format!("Launch at login couldn't be updated. {err}"))
}
