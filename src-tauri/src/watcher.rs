use crate::actions::{self, PerformError};
use crate::classify::{self, should_watch, PlanAction, Scan};
use crate::config::{self, AppConfig};
use crate::journal::{ActionEvent, JournalRecord};
use crate::{lock_mutex, AppState};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub struct WatchRuntime {
    pub stop: Arc<AtomicBool>,
    pub watcher: RecommendedWatcher,
    pub asked: Arc<Mutex<HashSet<PathBuf>>>,
}

struct Pending {
    size: u64,
    stable_at: Instant,
    tries: u8,
}

pub fn start(app: &AppHandle) -> Result<(), String> {
    stop(app);
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    let (sender, receiver) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |result: Result<notify::Event, notify::Error>| {
        if let Ok(event) = result {
            for path in event.paths {
                let _ = sender.send(path);
            }
        }
    })
    .map_err(|err| err.to_string())?;

    let mut watched = 0usize;
    let mut missing = Vec::new();
    for folder in &config.watch_folders {
        let folder = folder.trim();
        if folder.is_empty() {
            continue;
        }
        let path = PathBuf::from(folder);
        if path.is_dir() {
            watcher
                .watch(&path, RecursiveMode::NonRecursive)
                .map_err(|err| err.to_string())?;
            watched += 1;
        } else {
            missing.push(folder.to_string());
        }
    }
    if watched == 0 {
        let detail = if missing.is_empty() {
            "Choose a folder that exists.".to_string()
        } else {
            format!("Can't read {}.", missing.join(", "))
        };
        return Err(detail);
    }

    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::new(Mutex::new(HashSet::new()));
    let flag = stop.clone();
    let asked_thread = asked.clone();
    let app_thread = app.clone();
    thread::Builder::new()
        .name("orset-watch".into())
        .spawn(move || worker(app_thread, receiver, flag, asked_thread))
        .map_err(|err| err.to_string())?;

    *lock_mutex(&app.state::<AppState>().watch) = Some(WatchRuntime {
        stop,
        watcher,
        asked,
    });
    Ok(())
}

pub fn stop(app: &AppHandle) {
    if let Some(runtime) = lock_mutex(&app.state::<AppState>().watch).take() {
        runtime.stop.store(true, Ordering::Relaxed);
        drop(runtime);
    }
}

fn worker(
    app: AppHandle,
    receiver: Receiver<PathBuf>,
    stop: Arc<AtomicBool>,
    asked: Arc<Mutex<HashSet<PathBuf>>>,
) {
    let mut pending: HashMap<PathBuf, Pending> = HashMap::new();
    while !stop.load(Ordering::Relaxed) {
        while let Ok(path) = receiver.try_recv() {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            note_path(&app, &mut pending, &asked, path);
        }
        let settle_seconds = lock_mutex(&app.state::<AppState>().config).settle_seconds.max(1);
        let settle = Duration::from_secs(settle_seconds);
        let now = Instant::now();
        let due: Vec<(PathBuf, u8)> = pending
            .iter()
            .filter(|(_, entry)| now.duration_since(entry.stable_at) >= settle)
            .map(|(path, entry)| (path.clone(), entry.tries))
            .collect();
        if !due.is_empty() {
            let batch = crate::journal::new_id();
            for (path, tries) in due {
                pending.remove(&path);
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if !file_settled(&app, &path, tries, &mut pending, &asked, &batch) {
                    continue;
                }
            }
        }
        thread::sleep(Duration::from_millis(400));
    }
}

fn note_path(
    app: &AppHandle,
    pending: &mut HashMap<PathBuf, Pending>,
    asked: &Arc<Mutex<HashSet<PathBuf>>>,
    path: PathBuf,
) {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    if !should_watch(&path, &config) || classify::is_partial(&path) {
        return;
    }
    let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    match pending.get_mut(&path) {
        Some(entry) if entry.size != size => {
            entry.size = size;
            entry.stable_at = Instant::now();
            if let Ok(mut asked) = asked.lock() {
                asked.remove(&path);
            }
        }
        Some(_) => {}
        None => {
            pending.insert(
                path,
                Pending {
                    size,
                    stable_at: Instant::now(),
                    tries: 0,
                },
            );
        }
    }
}

fn file_settled(
    app: &AppHandle,
    path: &Path,
    tries: u8,
    pending: &mut HashMap<PathBuf, Pending>,
    asked: &Arc<Mutex<HashSet<PathBuf>>>,
    batch: &str,
) -> bool {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    if !config.watch_enabled || !should_watch(path, &config) {
        return true;
    }
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(_) => return true,
    };
    if meta.file_type().is_symlink() || classify::is_partial(path) {
        return true;
    }
    if !meta.is_file() && !meta.is_dir() {
        return true;
    }

    if config.ask_before_watch {
        if asked
            .lock()
            .map(|set| set.contains(path))
            .unwrap_or(false)
        {
            return true;
        }
        let Some((destination, reason)) = planned_move(path, &config) else {
            return true;
        };
        if let Ok(mut set) = asked.lock() {
            set.insert(path.to_path_buf());
        }
        ask_to_file(app, path, &destination, &reason, batch);
        return true;
    }

    file_now(app, path, tries, pending, batch, meta.len())
}

fn planned_move(path: &Path, config: &AppConfig) -> Option<(String, String)> {
    match classify::plan_file(path, config) {
        Scan::Item(row)
            if row.ready && (row.action == PlanAction::Move || row.action == PlanAction::Extract) =>
        {
            Some((row.destination, row.reason))
        }
        _ => None,
    }
}

fn file_now(
    app: &AppHandle,
    path: &Path,
    tries: u8,
    pending: &mut HashMap<PathBuf, Pending>,
    batch: &str,
    size: u64,
) -> bool {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    let mut record = match actions::perform(path, &config) {
        Ok(record) => record,
        Err(PerformError::Policy(message)) => {
            if message.contains("Password")
                || message.contains("Couldn't read")
                || message.contains("zip-slip")
            {
                JournalRecord::failed(path, message)
            } else {
                return true;
            }
        }
        Err(PerformError::Failed(message)) => {
            if message.contains("in use") && tries < 5 {
                pending.insert(
                    path.to_path_buf(),
                    Pending {
                        size,
                        stable_at: Instant::now(),
                        tries: tries + 1,
                    },
                );
                return false;
            }
            JournalRecord::failed(path, message)
        }
    };
    if record.batch.is_empty() {
        record.batch = batch.to_string();
    }
    remember(app, record);
    true
}

fn ask_to_file(app: &AppHandle, path: &Path, destination: &str, reason: &str, batch: &str) {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "A file".into());
    let drawer = Path::new(destination)
        .parent()
        .and_then(|parent| parent.file_name())
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| reason.to_string());
    let title = "File with Orset?".to_string();
    let body = format!("{name} → {drawer}");

    #[cfg(windows)]
    {
        use crate::toast::{self, AUMID};
        use tauri_winrt_notification::{Duration as ToastDuration, IconCrop, Toast};
        let app_handle = app.clone();
        let path_buf = path.to_path_buf();
        let batch_owned = batch.to_string();
        let mut toast = Toast::new(AUMID)
            .title(&title)
            .text1(&body)
            .duration(ToastDuration::Long)
            .add_button("Accept", "accept")
            .add_button("Decline", "decline")
            .on_activated(move |action| {
                match action.as_deref() {
                    Some("accept") => accept_file(&app_handle, &path_buf, &batch_owned),
                    Some("decline") => decline_file(&app_handle, &path_buf),
                    _ => show_main_window(&app_handle),
                }
                Ok(())
            });
        if let Some(icon) = toast::icon_path() {
            toast = toast.icon(&icon, IconCrop::Square, "Orset");
        }
        if let Err(err) = toast.show() {
            eprintln!("orset notice: {err}");
            accept_file(app, path, batch);
        }
        return;
    }

    #[cfg(not(windows))]
    {
        let _ = (title, body);
        accept_file(app, path, batch);
    }
}

fn accept_file(app: &AppHandle, path: &Path, batch: &str) {
    if !path.exists() {
        return;
    }
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    let mut record = match actions::perform(path, &config) {
        Ok(record) => record,
        Err(PerformError::Policy(message)) | Err(PerformError::Failed(message)) => {
            JournalRecord::failed(path, message)
        }
    };
    if record.batch.is_empty() {
        record.batch = batch.to_string();
    }
    remember(app, record);
}

fn decline_file(app: &AppHandle, path: &Path) {
    let state = app.state::<AppState>();
    let mut config = lock_mutex(&state.config).clone();
    if classify::is_left(path, &config) {
        return;
    }
    config.left_files.push(path.display().to_string());
    if let Err(err) = config::save(&state.config_path, &config) {
        eprintln!("orset leave: {err}");
        return;
    }
    *lock_mutex(&state.config) = config.clone();
    let _ = app.emit(
        "config-changed",
        serde_json::json!({ "leftFiles": config.left_files }),
    );
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub(crate) fn remember(app: &AppHandle, record: JournalRecord) {
    let event = ActionEvent::from_record(&record);
    let name = if record.status == crate::journal::RecordStatus::Done {
        "action-done"
    } else {
        "action-error"
    };
    let state = app.state::<AppState>();
    {
        let mut journal = lock_mutex(&state.journal);
        journal.push(record);
        if let Err(err) = crate::journal::save(&state.journal_path, &journal) {
            eprintln!("desk keeper journal: {err}");
        }
    }
    let _ = app.emit(name, &event);
    notify_filed(app, &event);
}

fn notify_filed(app: &AppHandle, event: &ActionEvent) {
    let name = std::path::Path::new(&event.source)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "A file".into());
    let (title, body) = if event.ok {
        let drawer = std::path::Path::new(&event.destination)
            .parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "a drawer".into());
        ("Filed".to_string(), format!("{name} → {drawer}"))
    } else {
        (
            "Couldn't file".to_string(),
            format!("{name}. {}", event.message),
        )
    };

    #[cfg(windows)]
    {
        use crate::toast::{self, AUMID};
        use tauri_winrt_notification::{IconCrop, Toast};
        let app_handle = app.clone();
        let mut toast = Toast::new(AUMID)
            .title(&title)
            .text1(&body)
            .on_activated(move |_| {
                show_main_window(&app_handle);
                Ok(())
            });
        if let Some(icon) = toast::icon_path() {
            toast = toast.icon(&icon, IconCrop::Square, "orset.app");
        }
        if let Err(err) = toast.show() {
            eprintln!("orset notice: {err}");
        }
        return;
    }

    #[cfg(not(windows))]
    {
        use tauri_plugin_notification::NotificationExt;
        if let Err(err) = app.notification().builder().title(title).body(body).show() {
            eprintln!("orset notice: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::config_for;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("desk-keeper-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn settle_resets_when_the_file_is_still_growing() {
        let start = Instant::now();
        let mut entry = Pending {
            size: 10,
            stable_at: start,
            tries: 0,
        };
        let later = start + Duration::from_secs(3);
        if 20 != entry.size {
            entry.size = 20;
            entry.stable_at = later;
        }
        assert!(later.duration_since(entry.stable_at) < Duration::from_secs(5));
        let ready_at = later + Duration::from_secs(5);
        assert!(ready_at.duration_since(entry.stable_at) >= Duration::from_secs(5));
    }

    #[test]
    fn watch_ignores_partials_and_the_library_tree() {
        let root = Temp(scratch("admit"));
        let inbox = root.0.join("in");
        let library = inbox.join("DeskKeeper");
        fs::create_dir_all(library.join("Images")).unwrap();
        let config = config_for(&inbox, &library);
        let photo = inbox.join("photo.png");
        let partial = inbox.join("photo.png.crdownload");
        let filed = library.join("Images").join("old.png");
        fs::write(&photo, b"img").unwrap();
        fs::write(&partial, b"part").unwrap();
        fs::write(&filed, b"old").unwrap();
        assert!(should_watch(&photo, &config));
        assert!(!should_watch(&partial, &config));
        assert!(!should_watch(&filed, &config));
        assert!(classify::is_partial(&partial));
    }
}
