use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileMark {
    pub rel: String,
    pub len: u64,
    pub hash: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RecordKind {
    Move,
    Extract,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RecordStatus {
    Done,
    Failed,
    Undone,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JournalRecord {
    pub id: String,
    pub at: i64,
    pub kind: RecordKind,
    pub source: String,
    pub destination: String,
    pub archive_destination: Option<String>,
    pub manifest: Vec<FileMark>,
    pub status: RecordStatus,
    pub message: String,
    /// Files from one File click, or one watch filing, share a batch.
    #[serde(default)]
    pub batch: String,
}

impl JournalRecord {
    pub fn failed(source: &Path, message: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            at: now_millis(),
            kind: RecordKind::Move,
            source: source.display().to_string(),
            destination: String::new(),
            archive_destination: None,
            manifest: Vec::new(),
            status: RecordStatus::Failed,
            message: message.into(),
            batch: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalView {
    pub id: String,
    pub at: i64,
    pub kind: RecordKind,
    pub source: String,
    pub destination: String,
    pub archive_destination: Option<String>,
    pub status: RecordStatus,
    pub message: String,
    pub can_undo: bool,
}

impl JournalView {
    pub fn from_record(record: &JournalRecord) -> Self {
        Self {
            id: record.id.clone(),
            at: record.at,
            kind: record.kind,
            source: record.source.clone(),
            destination: record.destination.clone(),
            archive_destination: record.archive_destination.clone(),
            status: record.status,
            message: record.message.clone(),
            can_undo: record.status == RecordStatus::Done,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionEvent {
    pub ok: bool,
    pub source: String,
    pub destination: String,
    pub message: String,
    pub record_id: String,
}

impl ActionEvent {
    pub fn from_record(record: &JournalRecord) -> Self {
        Self {
            ok: record.status == RecordStatus::Done,
            source: record.source.clone(),
            destination: record.destination.clone(),
            message: record.message.clone(),
            record_id: record.id.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskStats {
    #[serde(default)]
    pub deleted: u32,
}

pub fn load_stats(path: &Path) -> Result<TaskStats, String> {
    if !path.exists() {
        return Ok(TaskStats::default());
    }
    let data = fs::read(path).map_err(|err| err.to_string())?;
    serde_json::from_slice(&data).map_err(|err| err.to_string())
}

pub fn save_stats(path: &Path, stats: &TaskStats) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let data = serde_json::to_vec_pretty(stats).map_err(|err| err.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, data).map_err(|err| err.to_string())?;
    fs::rename(&temporary, path).map_err(|err| err.to_string())?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Vec<JournalRecord>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let data = fs::read(path).map_err(|err| err.to_string())?;
    match serde_json::from_slice(&data) {
        Ok(records) => Ok(records),
        Err(err) => {
            let broken = path.with_extension("broken.json");
            let _ = fs::rename(path, broken);
            Err(format!("Activity log could not be read. {err}"))
        }
    }
}

pub fn save(path: &Path, records: &[JournalRecord]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let data = serde_json::to_vec_pretty(records).map_err(|err| err.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, data).map_err(|err| err.to_string())?;
    fs::rename(&temporary, path).map_err(|err| err.to_string())?;
    Ok(())
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub fn new_id() -> String {
    static TICK: AtomicU64 = AtomicU64::new(1);
    let tick = TICK.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}", now_millis(), tick)
}
