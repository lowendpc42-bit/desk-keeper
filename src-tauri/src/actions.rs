use crate::archive;
use crate::classify::{self, PlanAction, Scan};
use crate::config::{drawer_dir, organize_root, AppConfig, Category};
use crate::journal::{new_id, now_millis, FileMark, JournalRecord, RecordKind, RecordStatus};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum PerformError {
    Policy(String),
    Failed(String),
}

impl PerformError {
    pub fn message(&self) -> &str {
        match self {
            PerformError::Policy(message) | PerformError::Failed(message) => message,
        }
    }
}

pub fn perform(path: &Path, config: &AppConfig) -> Result<JournalRecord, PerformError> {
    if !classify::in_inbox(path, config) {
        return Err(PerformError::Policy(
            "That file is outside the watched folders.".into(),
        ));
    }
    if classify::is_partial(path) || classify::is_ignored_name(path) {
        return Err(PerformError::Policy(
            "That file is not ready to file.".into(),
        ));
    }
    let row = match classify::plan_file(path, config) {
        Scan::Ignore => {
            return Err(PerformError::Policy(
                "That file is not ready to file.".into(),
            ));
        }
        Scan::Item(row) => row,
    };
    if !row.ready {
        return Err(PerformError::Policy(row.reason));
    }
    match row.action {
        PlanAction::Move => move_into(path, Path::new(&row.destination), &row.reason),
        PlanAction::Extract => extract_into(path, config, &row),
        PlanAction::Skip => Err(PerformError::Policy(row.reason)),
    }
}

fn move_into(src: &Path, dest: &Path, reason: &str) -> Result<JournalRecord, PerformError> {
    let destination = relocate_file(src, dest).map_err(PerformError::Failed)?;
    Ok(done_record(
        RecordKind::Move,
        src,
        &destination,
        None,
        Vec::new(),
        reason,
    ))
}

fn extract_into(
    src: &Path,
    config: &AppConfig,
    row: &classify::PreviewRow,
) -> Result<JournalRecord, PerformError> {
    let file_name = src
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let kind = archive::pack_kind(&file_name).ok_or_else(|| {
        PerformError::Failed("That file is not an archive.".into())
    })?;
    let dest = PathBuf::from(&row.destination);
    if dest.exists() {
        return Err(PerformError::Failed(format!(
            "{} already exists.",
            dest.display()
        )));
    }
    let manifest = archive::extract(src, &dest, kind).map_err(PerformError::Failed)?;
    let archive_folder = drawer_dir(&organize_root(src, config), config, Category::Archive);
    let archive_desired = archive_folder.join(&file_name);
    let archive_destination = match relocate_file(src, &archive_desired) {
        Ok(path) => path,
        Err(err) => {
            let _ = fs::remove_dir_all(&dest);
            return Err(PerformError::Failed(err));
        }
    };
    Ok(done_record(
        RecordKind::Extract,
        src,
        &dest,
        Some(archive_destination),
        manifest,
        &row.reason,
    ))
}

pub fn undo(record: &JournalRecord) -> Result<JournalRecord, String> {
    if record.status != RecordStatus::Done {
        return Err("That entry can't be undone.".into());
    }
    match record.kind {
        RecordKind::Move => undo_move(record),
        RecordKind::Extract => undo_extract(record),
    }
}

fn undo_move(record: &JournalRecord) -> Result<JournalRecord, String> {
    let destination = PathBuf::from(&record.destination);
    let source = PathBuf::from(&record.source);
    if !destination.exists() {
        return Err("The filed copy is missing.".into());
    }
    if source.exists() {
        return Err("The original path is occupied.".into());
    }
    if let Some(parent) = source.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    relocate(&destination, &source)?;
    let mut updated = record.clone();
    updated.status = RecordStatus::Undone;
    updated.message = format!("Returned {}", file_label(&source));
    Ok(updated)
}

fn undo_extract(record: &JournalRecord) -> Result<JournalRecord, String> {
    let project = PathBuf::from(&record.destination);
    let archive_now = PathBuf::from(
        record
            .archive_destination
            .as_deref()
            .ok_or("The original archive location was not recorded.")?,
    );
    let original = PathBuf::from(&record.source);
    if !project.is_dir() {
        return Err("The unpacked folder is missing.".into());
    }
    if !archive_now.is_file() {
        return Err("The archive is missing, so the unpack can't be undone.".into());
    }
    let current = archive::collect_files(&project)?;
    if current != record.manifest {
        return Err("Can't undo — the unpacked folder has changed.".into());
    }
    if original.exists() {
        return Err("The original path is occupied.".into());
    }
    if let Some(parent) = original.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    relocate(&archive_now, &original)?;
    if let Err(err) = fs::remove_dir_all(&project) {
        let _ = relocate(&original, &archive_now);
        return Err(format!("Couldn't remove the unpacked folder. {err}"));
    }
    let mut updated = record.clone();
    updated.status = RecordStatus::Undone;
    updated.message = format!("Restored {}", file_label(&original));
    Ok(updated)
}

pub fn relocate_file(src: &Path, dest: &Path) -> Result<PathBuf, String> {
    let dest = if dest.exists() {
        classify::unique_destination(dest)
    } else {
        dest.to_path_buf()
    };
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    relocate(src, &dest)?;
    Ok(dest)
}

fn relocate(src: &Path, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        return Err(format!("{} already exists.", dest.display()));
    }
    match fs::rename(src, dest) {
        Ok(()) => Ok(()),
        Err(err) => {
            if src.is_dir() {
                return Err(io_message(&err));
            }
            fs::copy(src, dest).map_err(|copy_err| io_message(&copy_err))?;
            fs::remove_file(src).map_err(|remove_err| {
                format!(
                    "Copied to {} but the original is still in place. {}",
                    dest.display(),
                    io_message(&remove_err)
                )
            })?;
            let _ = err;
            Ok(())
        }
    }
}

fn io_message(err: &io::Error) -> String {
    if err.raw_os_error() == Some(32) {
        "The file is still in use.".into()
    } else {
        err.to_string()
    }
}

fn done_record(
    kind: RecordKind,
    source: &Path,
    destination: &Path,
    archive_destination: Option<PathBuf>,
    manifest: Vec<FileMark>,
    message: &str,
) -> JournalRecord {
    JournalRecord {
        id: new_id(),
        at: now_millis(),
        kind,
        source: source.display().to_string(),
        destination: destination.display().to_string(),
        archive_destination: archive_destination.map(|path| path.display().to_string()),
        manifest,
        status: RecordStatus::Done,
        message: message.to_string(),
        batch: String::new(),
    }
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::write_stored_zip;
    use crate::config::config_for;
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
    fn move_and_undo_round_trip() {
        let root = Temp(scratch("move"));
        let inbox = root.0.join("in");
        let library = root.0.join("lib");
        fs::create_dir_all(&inbox).unwrap();
        let source = inbox.join("notes.txt");
        fs::write(&source, b"hello").unwrap();
        let config = config_for(&inbox, &library);
        let record = perform(&source, &config).unwrap();
        let filed = inbox.join("2. Documents").join("notes.txt");
        assert!(filed.is_file());
        assert!(!source.exists());
        assert_eq!(fs::read(&filed).unwrap(), b"hello");
        undo(&record).unwrap();
        assert!(source.is_file());
        assert_eq!(fs::read(&source).unwrap(), b"hello");
        assert!(!filed.exists());
    }

    #[test]
    fn move_renames_when_destination_exists() {
        let root = Temp(scratch("rename"));
        let inbox = root.0.join("in");
        let library = root.0.join("lib");
        fs::create_dir_all(inbox.join("2. Documents")).unwrap();
        fs::write(inbox.join("2. Documents").join("notes.txt"), b"old").unwrap();
        let source = inbox.join("notes.txt");
        fs::write(&source, b"new").unwrap();
        let config = config_for(&inbox, &library);
        let record = perform(&source, &config).unwrap();
        assert!(inbox.join("2. Documents").join("notes (2).txt").is_file());
        assert!(record.destination.ends_with("notes (2).txt"));
        assert_eq!(
            fs::read(inbox.join("2. Documents").join("notes (2).txt")).unwrap(),
            b"new"
        );
    }

    #[test]
    fn undo_extract_refuses_when_folder_changes() {
        let root = Temp(scratch("extract"));
        let inbox = root.0.join("in");
        let library = root.0.join("lib");
        fs::create_dir_all(&inbox).unwrap();
        let zip_path = inbox.join("repo-main.zip");
        write_stored_zip(
            &zip_path,
            &[
                ("repo-main/package.json", br#"{"name":"repo"}"#),
                ("repo-main/src/index.js", b"console.log(1)"),
            ],
        );
        let config = config_for(&inbox, &library);
        let record = perform(&zip_path, &config).unwrap();
        let project = inbox.join("4. Unzip").join("repo");
        assert!(project.join("package.json").is_file());
        assert!(!project.join("repo-main").exists());
        assert!(inbox.join("3. Archive").join("repo-main.zip").is_file());
        fs::write(project.join("package.json"), b"xxxxxxxxxxxxxxx").unwrap();
        let err = undo(&record).unwrap_err();
        assert!(err.contains("changed"), "{err}");
        assert!(project.join("package.json").is_file());
        assert!(inbox.join("3. Archive").join("repo-main.zip").is_file());
        assert!(!zip_path.exists());
    }

    #[test]
    fn unpacks_and_undo_restores_archive() {
        let root = Temp(scratch("restore"));
        let inbox = root.0.join("in");
        let library = root.0.join("lib");
        fs::create_dir_all(&inbox).unwrap();
        let zip_path = inbox.join("repo-main.zip");
        let bytes = br#"{"name":"repo"}"#;
        write_stored_zip(&zip_path, &[("repo-main/package.json", bytes)]);
        let config = config_for(&inbox, &library);
        let record = perform(&zip_path, &config).unwrap();
        assert_eq!(record.kind, RecordKind::Extract);
        undo(&record).unwrap();
        assert!(zip_path.is_file());
        assert!(!inbox.join("4. Unzip").join("repo").exists());
    }
}
