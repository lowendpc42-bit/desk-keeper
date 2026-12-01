use crate::paths::path_within;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const FOLDER_TYPE: &str = "FOLDER";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFile {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub modified: u64,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub id: String,
    pub file_type: String,
    pub hash: String,
    pub size: u64,
    pub files: Vec<DuplicateFile>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateScan {
    pub folder: String,
    pub groups: Vec<DuplicateGroup>,
    pub scanned: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteResult {
    pub deleted: Vec<String>,
    pub failed: Vec<DeleteFailure>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFailure {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub phase: String,
    pub current: u32,
    pub total: u32,
    pub path: String,
}

#[derive(Clone)]
struct FileEntry {
    path: PathBuf,
    file_name: String,
    file_type: String,
    size: u64,
    modified: u64,
}

#[derive(Clone)]
struct DirEntry {
    path: PathBuf,
    file_name: String,
    modified: u64,
}

type ProgressFn<'a> = dyn Fn(ScanProgress) + Send + Sync + 'a;

#[derive(Clone)]
pub struct ScanSkip {
    pub anywhere: Vec<String>,
    pub top: Vec<String>,
}

impl Default for ScanSkip {
    fn default() -> Self {
        Self {
            anywhere: vec![
                "node_modules".into(),
                ".git".into(),
                "unzip".into(),
                crate::config::UNZIP_FOLDER.into(),
            ],
            top: Vec::new(),
        }
    }
}

pub fn scan(folder: &str) -> Result<DuplicateScan, String> {
    scan_with_progress(folder, &ScanSkip::default(), &|_| {})
}

pub fn scan_with_progress(
    folder: &str,
    skip: &ScanSkip,
    on_progress: &ProgressFn<'_>,
) -> Result<DuplicateScan, String> {
    let folder = normalize_input(folder);
    if folder.is_empty() {
        return Err("Choose a folder first.".into());
    }
    let root = PathBuf::from(&folder);
    if !root.is_dir() {
        return Err(format!("That folder isn't available: {folder}"));
    }

    let mut warnings = Vec::new();
    let mut files = Vec::new();
    let mut dirs = Vec::new();

    on_progress(ScanProgress {
        phase: "listing".into(),
        current: 0,
        total: 0,
        path: root.display().to_string(),
    });

    walk(
        &root,
        &root,
        skip,
        &mut files,
        &mut dirs,
        &mut warnings,
        on_progress,
        0,
    );

    let scanned = (files.len() + dirs.len()) as u32;
    on_progress(ScanProgress {
        phase: "hashing".into(),
        current: 0,
        total: scanned,
        path: String::new(),
    });

    // Only hash files that can possibly be duplicates (same type + same size, 2+).
    let mut need_hash: HashMap<PathBuf, ()> = HashMap::new();
    {
        let mut by_type_size: HashMap<(String, u64), Vec<&FileEntry>> = HashMap::new();
        for file in &files {
            by_type_size
                .entry((file.file_type.clone(), file.size))
                .or_default()
                .push(file);
        }
        for bucket in by_type_size.values() {
            if bucket.len() < 2 {
                continue;
            }
            for file in bucket {
                need_hash.insert(file.path.clone(), ());
            }
        }
    }

    // Folder candidates: same child file count + total size first.
    let dir_stats = accumulate_dir_stats(&root, &files);
    {
        let mut by_stat: HashMap<(u32, u64), Vec<&DirEntry>> = HashMap::new();
        for dir in &dirs {
            let stats = dir_stats.get(&dir.path).copied().unwrap_or((0, 0));
            by_stat.entry(stats).or_default().push(dir);
        }
        for bucket in by_stat.values() {
            if bucket.len() < 2 {
                continue;
            }
            for dir in bucket {
                for file in &files {
                    if path_within(&file.path, &dir.path) && file.path != dir.path {
                        need_hash.insert(file.path.clone(), ());
                    }
                }
            }
        }
    }

    let hash_total = need_hash.len() as u32;
    let mut file_hashes: HashMap<PathBuf, String> = HashMap::new();
    let mut hashed = 0u32;
    for path in need_hash.keys() {
        hashed += 1;
        if hashed == 1 || hashed == hash_total || hashed % 25 == 0 {
            on_progress(ScanProgress {
                phase: "hashing".into(),
                current: hashed,
                total: hash_total,
                path: path.display().to_string(),
            });
        }
        match content_hash(path) {
            Ok(hash) => {
                file_hashes.insert(path.clone(), hash);
            }
            Err(err) => warnings.push(format!("Can't read {}. {err}", path.display())),
        }
    }

    on_progress(ScanProgress {
        phase: "grouping".into(),
        current: hash_total,
        total: hash_total,
        path: String::new(),
    });

    let mut groups = Vec::new();
    groups.extend(find_file_groups(&files, &file_hashes));
    groups.extend(find_folder_groups(&dirs, &files, &file_hashes, &dir_stats));

    groups.sort_by(|left, right| {
        type_rank(&left.file_type)
            .cmp(&type_rank(&right.file_type))
            .then_with(|| {
                left.file_type
                    .to_lowercase()
                    .cmp(&right.file_type.to_lowercase())
            })
            .then_with(|| right.size.cmp(&left.size))
            .then_with(|| left.files[0].file_name.cmp(&right.files[0].file_name))
    });

    // Keep the warning list usable in the UI.
    if warnings.len() > 40 {
        let extra = warnings.len() - 40;
        warnings.truncate(40);
        warnings.push(format!("…and {extra} more warnings"));
    }

    Ok(DuplicateScan {
        folder: root.display().to_string(),
        groups,
        scanned,
        warnings,
    })
}

pub fn delete_paths(paths: Vec<String>) -> DeleteResult {
    let mut deleted = Vec::new();
    let mut failed = Vec::new();

    let mut ordered = paths;
    ordered.sort_by(|left, right| right.len().cmp(&left.len()));

    for path in ordered {
        let trimmed = normalize_input(&path);
        if trimmed.is_empty() {
            continue;
        }
        if deleted.iter().any(|done| path_within(Path::new(&trimmed), Path::new(done))) {
            deleted.push(trimmed);
            continue;
        }
        let target = Path::new(&trimmed);
        if !target.is_file() && !target.is_dir() {
            failed.push(DeleteFailure {
                path: trimmed,
                message: "That path is already gone.".into(),
            });
            continue;
        }
        match trash::delete(openable(target)) {
            Ok(()) => deleted.push(trimmed),
            Err(err) => failed.push(DeleteFailure {
                path: trimmed,
                message: err.to_string(),
            }),
        }
    }
    DeleteResult { deleted, failed }
}

fn walk(
    root: &Path,
    dir: &Path,
    skip: &ScanSkip,
    files: &mut Vec<FileEntry>,
    dirs: &mut Vec<DirEntry>,
    warnings: &mut Vec<String>,
    on_progress: &ProgressFn<'_>,
    depth: u32,
) {
    let entries = match std::fs::read_dir(openable(dir)) {
        Ok(entries) => entries,
        Err(err) => {
            warnings.push(format!("Can't read {}. {err}", dir.display()));
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };

        // Don't follow junctions/symlinks — they hang scans on other drives.
        if file_type.is_symlink() || is_reparse_point(&path) {
            continue;
        }

        let Some(file_name) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let lower = file_name.to_lowercase();
        if lower.starts_with('.') || matches!(lower.as_str(), "desktop.ini" | "thumbs.db" | ".ds_store")
        {
            continue;
        }

        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|time| time.as_millis() as u64)
            .unwrap_or(0);

        if file_type.is_dir() {
            if skip_dir(&file_name, depth, skip) {
                continue;
            }
            if !same_entry(&path, root) {
                dirs.push(DirEntry {
                    path: path.clone(),
                    file_name: file_name.clone(),
                    modified,
                });
            }
            if depth < 64 {
                if (files.len() + dirs.len()) % 200 == 0 {
                    on_progress(ScanProgress {
                        phase: "listing".into(),
                        current: (files.len() + dirs.len()) as u32,
                        total: 0,
                        path: path.display().to_string(),
                    });
                }
                walk(
                    root,
                    &path,
                    skip,
                    files,
                    dirs,
                    warnings,
                    on_progress,
                    depth + 1,
                );
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let kind = file_type_of(&file_name);
        files.push(FileEntry {
            path,
            file_name,
            file_type: kind,
            size: meta.len(),
            modified,
        });
    }
}

fn find_file_groups(
    files: &[FileEntry],
    file_hashes: &HashMap<PathBuf, String>,
) -> Vec<DuplicateGroup> {
    let mut by_type: HashMap<String, Vec<&FileEntry>> = HashMap::new();
    for file in files {
        by_type.entry(file.file_type.clone()).or_default().push(file);
    }

    let mut groups = Vec::new();
    for (file_type, typed) in by_type {
        let mut by_size: HashMap<u64, Vec<&FileEntry>> = HashMap::new();
        for file in typed {
            by_size.entry(file.size).or_default().push(file);
        }
        for (size, bucket) in by_size {
            if bucket.len() < 2 {
                continue;
            }
            let mut by_hash: HashMap<String, Vec<&FileEntry>> = HashMap::new();
            for file in bucket {
                if let Some(hash) = file_hashes.get(&file.path) {
                    by_hash.entry(hash.clone()).or_default().push(file);
                }
            }
            for (hash, mut matches) in by_hash {
                if matches.len() < 2 {
                    continue;
                }
                matches.sort_by(|left, right| {
                    left.modified
                        .cmp(&right.modified)
                        .then_with(|| left.file_name.cmp(&right.file_name))
                });
                groups.push(DuplicateGroup {
                    id: format!("file:{file_type}:{hash}"),
                    file_type: file_type.clone(),
                    hash,
                    size,
                    files: matches
                        .into_iter()
                        .map(|file| DuplicateFile {
                            path: file.path.display().to_string(),
                            file_name: file.file_name.clone(),
                            size: file.size,
                            modified: file.modified,
                            kind: "file".into(),
                        })
                        .collect(),
                });
            }
        }
    }
    groups
}

fn find_folder_groups(
    dirs: &[DirEntry],
    files: &[FileEntry],
    file_hashes: &HashMap<PathBuf, String>,
    dir_stats: &HashMap<PathBuf, (u32, u64)>,
) -> Vec<DuplicateGroup> {
    if dirs.len() < 2 {
        return Vec::new();
    }

    let mut by_stat: HashMap<(u32, u64), Vec<&DirEntry>> = HashMap::new();
    for dir in dirs {
        let stats = dir_stats.get(&dir.path).copied().unwrap_or((0, 0));
        by_stat.entry(stats).or_default().push(dir);
    }

    let mut groups = Vec::new();
    for ((_, size), bucket) in by_stat {
        if bucket.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<String, Vec<&DirEntry>> = HashMap::new();
        for dir in bucket {
            let hash = folder_fingerprint(&dir.path, files, file_hashes);
            by_hash.entry(hash).or_default().push(dir);
        }
        for (hash, mut matches) in by_hash {
            if matches.len() < 2 {
                continue;
            }
            let nested_paths: Vec<PathBuf> = matches
                .iter()
                .filter(|dir| {
                    matches.iter().any(|other| {
                        other.path != dir.path && path_within(&dir.path, &other.path)
                    })
                })
                .map(|dir| dir.path.clone())
                .collect();
            matches.retain(|dir| !nested_paths.iter().any(|path| path == &dir.path));
            if matches.len() < 2 {
                continue;
            }
            matches.sort_by(|left, right| {
                left.modified
                    .cmp(&right.modified)
                    .then_with(|| left.file_name.cmp(&right.file_name))
            });
            groups.push(DuplicateGroup {
                id: format!("folder:{hash}"),
                file_type: FOLDER_TYPE.into(),
                hash,
                size,
                files: matches
                    .into_iter()
                    .map(|dir| DuplicateFile {
                        path: dir.path.display().to_string(),
                        file_name: dir.file_name.clone(),
                        size,
                        modified: dir.modified,
                        kind: "folder".into(),
                    })
                    .collect(),
            });
        }
    }

    groups.sort_by_key(|group| {
        group
            .files
            .iter()
            .map(|file| Path::new(&file.path).components().count())
            .min()
            .unwrap_or(0)
    });
    let mut kept: Vec<DuplicateGroup> = Vec::new();
    for group in groups {
        let covered = group.files.iter().all(|file| {
            let path = Path::new(&file.path);
            kept.iter().any(|outer| {
                outer.files.iter().any(|parent| {
                    let parent = Path::new(&parent.path);
                    path_within(path, parent) && path != parent
                })
            })
        });
        if !covered {
            kept.push(group);
        }
    }
    kept
}

fn accumulate_dir_stats(root: &Path, files: &[FileEntry]) -> HashMap<PathBuf, (u32, u64)> {
    let mut stats: HashMap<PathBuf, (u32, u64)> = HashMap::new();
    for file in files {
        let mut parent = file.path.parent().map(Path::to_path_buf);
        while let Some(dir) = parent {
            if same_entry(&dir, root) || !path_within(&dir, root) {
                break;
            }
            let entry = stats.entry(dir.clone()).or_insert((0, 0));
            entry.0 = entry.0.saturating_add(1);
            entry.1 = entry.1.saturating_add(file.size);
            parent = dir.parent().map(Path::to_path_buf);
        }
    }
    stats
}

fn folder_fingerprint(
    dir: &Path,
    files: &[FileEntry],
    file_hashes: &HashMap<PathBuf, String>,
) -> String {
    let mut parts = Vec::new();
    for file in files {
        if !path_within(&file.path, dir) || file.path == dir {
            continue;
        }
        let Ok(relative) = file.path.strip_prefix(dir) else {
            // Case-insensitive fallback for Windows drive letter casing.
            let dir_norm = crate::paths::normalize(dir);
            let file_norm = crate::paths::normalize(&file.path);
            let prefix = format!("{dir_norm}\\");
            if let Some(rest) = file_norm.strip_prefix(&prefix) {
                if let Some(hash) = file_hashes.get(&file.path) {
                    parts.push(format!("{rest}:{hash}"));
                }
            }
            continue;
        };
        let Some(hash) = file_hashes.get(&file.path) else {
            continue;
        };
        let rel = relative.to_string_lossy().replace('\\', "/").to_lowercase();
        parts.push(format!("{rel}:{hash}"));
    }
    parts.sort();
    let mut hasher = Sha256::new();
    if parts.is_empty() {
        hasher.update(b"empty-folder");
    } else {
        for part in parts {
            hasher.update(part.as_bytes());
            hasher.update([0]);
        }
    }
    hex_digest(hasher)
}

fn content_hash(path: &Path) -> Result<String, String> {
    let mut file = File::open(openable(path)).map_err(|err| err.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).map_err(|err| err.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_digest(hasher))
}

fn hex_digest(hasher: Sha256) -> String {
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn file_type_of(file_name: &str) -> String {
    let lower = file_name.to_lowercase();
    for compound in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst"] {
        if lower.ends_with(compound) {
            return compound[1..].to_uppercase();
        }
    }
    Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_uppercase())
        .filter(|extension| !extension.is_empty())
        .unwrap_or_else(|| "NO EXT".into())
}

fn type_rank(file_type: &str) -> u8 {
    if file_type == FOLDER_TYPE {
        0
    } else {
        1
    }
}

fn normalize_input(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return String::new();
    }
    let without_long = trimmed
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .or_else(|| trimmed.strip_prefix(r"\\?\").map(|rest| rest.to_string()))
        .unwrap_or_else(|| trimmed.to_string());
    let path = PathBuf::from(without_long);
    // Keep a stable absolute-looking path; don't canonicalize (breaks some drives).
    path.to_string_lossy().trim_end_matches(['/', '\\']).to_string()
}

fn openable(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if text.starts_with(r"\\?\") || text.starts_with(r"\\.\") {
            return path.to_path_buf();
        }
        if text.starts_with(r"\\") {
            return PathBuf::from(format!(r"\\?\UNC\{}", text.trim_start_matches(r"\\")));
        }
        if text.len() >= 240 {
            return PathBuf::from(format!(r"\\?\{text}"));
        }
    }
    path.to_path_buf()
}

fn skip_dir(name: &str, depth: u32, skip: &ScanSkip) -> bool {
    if skip
        .anywhere
        .iter()
        .any(|item| item.eq_ignore_ascii_case(name))
    {
        return true;
    }
    depth == 0 && skip.top.iter().any(|item| item.eq_ignore_ascii_case(name))
}

fn same_entry(left: &Path, right: &Path) -> bool {
    crate::paths::same_path(left, right)
}

fn is_reparse_point(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        return std::fs::symlink_metadata(path)
            .map(|meta| meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
            .unwrap_or(false);
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("desk-keeper-dup-{label}-{nanos}"));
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
    fn finds_duplicates_per_type_only() {
        let root = Temp(scratch("types"));
        fs::write(root.0.join("a.png"), b"same-bytes").unwrap();
        fs::write(root.0.join("b.png"), b"same-bytes").unwrap();
        fs::write(root.0.join("c.txt"), b"same-bytes").unwrap();
        fs::write(root.0.join("d.txt"), b"same-bytes").unwrap();
        fs::write(root.0.join("alone.jpg"), b"same-bytes").unwrap();

        let scan = scan(root.0.to_str().unwrap()).unwrap();
        let file_groups: Vec<_> = scan
            .groups
            .iter()
            .filter(|group| group.file_type != FOLDER_TYPE)
            .collect();
        assert_eq!(file_groups.len(), 2);
    }

    #[test]
    fn finds_duplicate_zips_and_images() {
        let root = Temp(scratch("zip-img"));
        fs::write(root.0.join("one.zip"), b"zip-payload").unwrap();
        fs::write(root.0.join("two.zip"), b"zip-payload").unwrap();
        fs::write(root.0.join("a.jpg"), b"photo").unwrap();
        fs::write(root.0.join("b.jpg"), b"photo").unwrap();

        let scan = scan(root.0.to_str().unwrap()).unwrap();
        let mut types: Vec<_> = scan
            .groups
            .iter()
            .map(|group| group.file_type.as_str())
            .collect();
        types.sort();
        assert_eq!(types, vec!["JPG", "ZIP"]);
    }

    #[test]
    fn finds_duplicate_folders() {
        let root = Temp(scratch("folders"));
        for name in ["copy-a", "copy-b"] {
            let dir = root.0.join(name);
            fs::create_dir_all(dir.join("docs")).unwrap();
            fs::write(dir.join("readme.txt"), b"hello").unwrap();
            fs::write(dir.join("docs").join("note.txt"), b"world").unwrap();
        }
        fs::create_dir_all(root.0.join("other")).unwrap();
        fs::write(root.0.join("other").join("readme.txt"), b"different").unwrap();

        let scan = scan(root.0.to_str().unwrap()).unwrap();
        let folders: Vec<_> = scan
            .groups
            .iter()
            .filter(|group| group.file_type == FOLDER_TYPE)
            .collect();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].files.len(), 2);
    }

    #[test]
    fn different_content_same_type_is_not_duplicate() {
        let root = Temp(scratch("diff"));
        fs::write(root.0.join("a.pdf"), b"one").unwrap();
        fs::write(root.0.join("b.pdf"), b"two").unwrap();
        let scan = scan(root.0.to_str().unwrap()).unwrap();
        assert!(scan.groups.is_empty());
    }

    #[test]
    fn skips_drawers_modules_and_git() {
        let root = Temp(scratch("skip"));
        fs::write(root.0.join("keep.txt"), b"same").unwrap();
        fs::write(root.0.join("keep-copy.txt"), b"same").unwrap();
        fs::create_dir_all(root.0.join("node_modules")).unwrap();
        fs::write(root.0.join("node_modules").join("keep.txt"), b"same").unwrap();
        fs::create_dir_all(root.0.join(".git")).unwrap();
        fs::write(root.0.join(".git").join("keep.txt"), b"same").unwrap();
        fs::create_dir_all(root.0.join("4. Unzip")).unwrap();
        fs::write(root.0.join("4. Unzip").join("keep.txt"), b"same").unwrap();
        fs::create_dir_all(root.0.join("Images")).unwrap();
        fs::write(root.0.join("Images").join("keep.txt"), b"same").unwrap();
        let mut skip = ScanSkip::default();
        skip.top.push("Images".into());
        let scan = scan_with_progress(root.0.to_str().unwrap(), &skip, &|_| {}).unwrap();
        assert_eq!(scan.scanned, 2);
        assert!(scan.groups.iter().all(|group| {
            group
                .files
                .iter()
                .all(|file| !file.path.contains("node_modules") && !file.path.contains("Images"))
        }));
    }

    #[test]
    fn delete_removes_files_and_folders() {
        let root = Temp(scratch("del"));
        let file = root.0.join("gone.bin");
        let dir = root.0.join("gone-dir");
        fs::write(&file, b"x").unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("inside.txt"), b"y").unwrap();

        let result = delete_paths(vec![file.display().to_string(), dir.display().to_string()]);
        assert_eq!(result.deleted.len(), 2);
        assert!(!file.exists());
        assert!(!dir.exists());
    }

    #[test]
    fn accepts_drive_style_paths() {
        let root = Temp(scratch("drive-style"));
        fs::write(root.0.join("a.bin"), b"dup").unwrap();
        fs::write(root.0.join("b.bin"), b"dup").unwrap();
        let mixed = root.0.to_string_lossy().to_string();
        let scan = scan(&mixed).unwrap();
        assert_eq!(scan.scanned, 2);
        assert_eq!(scan.groups.len(), 1);
    }
}
