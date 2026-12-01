use crate::actions::{self, PerformError};
use crate::classify::{self, PreviewResult};
use crate::config::{self, AppConfig};
use crate::duplicates::{self, DeleteResult, DuplicateScan};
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

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileProgress {
    current: u32,
    total: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoFailure {
    pub id: String,
    pub message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoLastResult {
    pub records: Vec<JournalView>,
    pub failed: Vec<UndoFailure>,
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
    config::normalize(&mut config);
    config::validate(&config)?;
    {
        let state = app.state::<AppState>();
        let mut stored = lock_mutex(&state.config);
        config::apply_folder_renames(&stored, &config)?;
        config::ensure_others(&config);
        config::ensure_custom(&config);
        if let Err(err) = config::save(&state.config_path, &config) {
            let _ = config::apply_folder_renames(&config, &stored);
            return Err(err);
        }
        *stored = config.clone();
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
pub async fn preview_paths(app: AppHandle, paths: Vec<String>) -> Result<PreviewResult, String> {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    tauri::async_runtime::spawn_blocking(move || classify::preview_paths(&config, &paths))
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn apply(app: AppHandle, sources: Vec<String>) -> Result<Vec<JournalView>, String> {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    let batch = crate::journal::new_id();
    let total = sources.len() as u32;
    let app_work = app.clone();
    let produced = tauri::async_runtime::spawn_blocking(move || {
        let mut produced = Vec::new();
        for (index, source) in sources.into_iter().enumerate() {
            let _ = app_work.emit(
                "file-progress",
                FileProgress {
                    current: (index as u32) + 1,
                    total,
                },
            );
            let mut record = match actions::perform(Path::new(&source), &config) {
                Ok(record) => record,
                Err(PerformError::Policy(message) | PerformError::Failed(message)) => {
                    JournalRecord::failed(Path::new(&source), message)
                }
            };
            record.batch = batch.clone();
            produced.push(record);
        }
        produced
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
    let mut command = std::process::Command::new("explorer");
    if target.is_file() {
        command.arg(format!("/select,{}", target.display()));
    } else {
        command.arg(target);
    }
    command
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
pub fn task_count(state: State<AppState>) -> u32 {
    let moves = lock_mutex(&state.journal).len() as u32;
    let deleted = lock_mutex(&state.stats).deleted;
    moves.saturating_add(deleted)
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

#[tauri::command]
pub async fn undo_last(app: AppHandle) -> Result<UndoLastResult, String> {
    let targets = {
        let state = app.state::<AppState>();
        let journal = lock_mutex(&state.journal);
        let Some(latest) = journal.iter().rev().find(|record| {
            record.status == RecordStatus::Done || record.status == RecordStatus::Failed
        }) else {
            return Err("Nothing to undo.".into());
        };
        let batch = latest.batch.clone();
        if batch.is_empty() {
            journal
                .iter()
                .rev()
                .find(|record| record.status == RecordStatus::Done)
                .cloned()
                .into_iter()
                .collect::<Vec<_>>()
        } else {
            journal
                .iter()
                .filter(|record| record.batch == batch && record.status == RecordStatus::Done)
                .cloned()
                .collect::<Vec<_>>()
        }
    };
    if targets.is_empty() {
        return Err("Nothing to undo.".into());
    }
    let mut records = Vec::new();
    let mut failed = Vec::new();
    for record in targets.into_iter().rev() {
        let id = record.id.clone();
        match tauri::async_runtime::spawn_blocking(move || actions::undo(&record)).await {
            Ok(Ok(updated)) => {
                let state = app.state::<AppState>();
                let mut journal = lock_mutex(&state.journal);
                if let Some(slot) = journal.iter_mut().find(|item| item.id == updated.id) {
                    *slot = updated.clone();
                }
                if let Err(err) = crate::journal::save(&state.journal_path, &journal) {
                    failed.push(UndoFailure { id, message: err });
                } else {
                    records.push(JournalView::from_record(&updated));
                }
            }
            Ok(Err(message)) => failed.push(UndoFailure { id, message }),
            Err(err) => failed.push(UndoFailure {
                id,
                message: err.to_string(),
            }),
        }
    }
    Ok(UndoLastResult { records, failed })
}

#[tauri::command]
pub fn set_waiting(app: AppHandle, count: u32) {
    crate::update_waiting(&app, count);
}

#[tauri::command]
pub fn take_launch_file(state: State<AppState>) -> Option<String> {
    lock_mutex(&state.launch_file).take()
}

#[tauri::command]
pub async fn find_duplicates(app: AppHandle, folder: String) -> Result<DuplicateScan, String> {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    let skip = scan_skip(&folder, &config);
    tauri::async_runtime::spawn_blocking(move || {
        duplicates::scan_with_progress(&folder, &skip, &move |progress| {
            let _ = app.emit("dup-scan-progress", progress);
        })
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
pub async fn delete_duplicates(app: AppHandle, paths: Vec<String>) -> Result<DeleteResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || duplicates::delete_paths(paths))
        .await
        .map_err(|err| err.to_string())?;
    if !result.deleted.is_empty() {
        let state = app.state::<AppState>();
        {
            let mut stats = lock_mutex(&state.stats);
            stats.deleted = stats
                .deleted
                .saturating_add(result.deleted.len() as u32);
            crate::journal::save_stats(&state.stats_path, &stats)?;
        }
        let _ = app.emit("tasks-changed", ());
    }
    Ok(result)
}

fn scan_skip(folder: &str, config: &AppConfig) -> duplicates::ScanSkip {
    use crate::config::Category;
    use crate::paths::same_path;
    let mut skip = duplicates::ScanSkip::default();
    let root = Path::new(folder.trim());
    let watched = config.watch_folders.iter().any(|folder| {
        let folder = folder.trim();
        !folder.is_empty() && same_path(Path::new(folder), root)
    });
    if watched {
        for category in Category::all() {
            skip.top.push(config.categories.get(category).subpath.clone());
        }
        for drawer in &config.custom_drawers {
            skip.top.push(drawer.name.clone());
        }
        skip.top.push(crate::config::UNZIP_FOLDER.to_string());
    }
    skip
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
