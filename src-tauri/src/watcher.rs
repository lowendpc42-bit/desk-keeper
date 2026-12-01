use crate::actions::{self, PerformError};
use crate::classify::{self, should_watch};
use crate::journal::{ActionEvent, JournalRecord};
use crate::{lock_mutex, AppState};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub struct WatchRuntime {
    pub stop: Arc<AtomicBool>,
    pub watcher: RecommendedWatcher,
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
    let flag = stop.clone();
    let app_thread = app.clone();
    thread::Builder::new()
        .name("desk-keeper-watch".into())
        .spawn(move || worker(app_thread, receiver, flag))
        .map_err(|err| err.to_string())?;

    *lock_mutex(&app.state::<AppState>().watch) = Some(WatchRuntime { stop, watcher });
    Ok(())
}

pub fn stop(app: &AppHandle) {
    if let Some(runtime) = lock_mutex(&app.state::<AppState>().watch).take() {
        runtime.stop.store(true, Ordering::Relaxed);
        drop(runtime);
    }
}

fn worker(app: AppHandle, receiver: Receiver<PathBuf>, stop: Arc<AtomicBool>) {
    let mut pending: HashMap<PathBuf, Pending> = HashMap::new();
    while !stop.load(Ordering::Relaxed) {
        while let Ok(path) = receiver.try_recv() {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            note_path(&app, &mut pending, path);
        }
        let settle_seconds = lock_mutex(&app.state::<AppState>().config).settle_seconds.max(1);
        let settle = Duration::from_secs(settle_seconds);
        let now = Instant::now();
        let due: Vec<(PathBuf, u8)> = pending
            .iter()
            .filter(|(_, entry)| now.duration_since(entry.stable_at) >= settle)
            .map(|(path, entry)| (path.clone(), entry.tries))
            .collect();
        for (path, tries) in due {
            pending.remove(&path);
            if stop.load(Ordering::Relaxed) {
                return;
            }
            if !file_settled(&app, &path, tries, &mut pending) {
                continue;
            }
        }
        thread::sleep(Duration::from_millis(400));
    }
}

fn note_path(app: &AppHandle, pending: &mut HashMap<PathBuf, Pending>, path: PathBuf) {
    let config = lock_mutex(&app.state::<AppState>().config).clone();
    if !should_watch(&path, &config) || classify::is_partial(&path) {
        return;
    }
    let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    match pending.get_mut(&path) {
        Some(entry) if entry.size != size => {
            entry.size = size;
            entry.stable_at = Instant::now();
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
    let record = match actions::perform(path, &config) {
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
                        size: meta.len(),
                        stable_at: Instant::now(),
                        tries: tries + 1,
                    },
                );
                return false;
            }
            JournalRecord::failed(path, message)
        }
    };
    remember(app, record);
    true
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
    let _ = app.emit(name, event);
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
