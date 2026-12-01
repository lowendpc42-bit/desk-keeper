use crate::archive::{self, PackKind};
use crate::config::{self, drawer_dir, organize_root, unzip_dir, AppConfig, Category, UNZIP_FOLDER};
use crate::paths::same_path;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanAction {
    Move,
    Extract,
    Skip,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    pub id: String,
    pub source: String,
    pub file_name: String,
    pub destination: String,
    pub reason: String,
    pub category: String,
    pub action: PlanAction,
    pub ready: bool,
}

pub enum Scan {
    Ignore,
    Item(PreviewRow),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub rows: Vec<PreviewRow>,
    pub warnings: Vec<String>,
}

const PARTIAL_EXTENSIONS: &[&str] = &["crdownload", "part", "partial", "tmp", "download"];

const SOURCE_EXTENSIONS: &[&str] = &[
    "py", "js", "jsx", "ts", "tsx", "rs", "go", "java", "cs", "cpp", "c", "h", "hpp", "php", "rb",
    "vue",
];

pub fn is_partial(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| PARTIAL_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn is_ignored_name(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return true;
    };
    let lower = name.to_lowercase();
    lower.starts_with('.')
        || matches!(lower.as_str(), "desktop.ini" | "thumbs.db" | ".ds_store")
}

pub fn in_inbox(path: &Path, config: &AppConfig) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    config.watch_folders.iter().any(|folder| {
        let folder = folder.trim();
        !folder.is_empty() && same_path(parent, Path::new(folder))
    })
}

pub fn should_watch(path: &Path, config: &AppConfig) -> bool {
    in_inbox(path, config) && !is_ignored_name(path) && !is_partial(path)
}

pub fn preview_inbox(config: &AppConfig) -> PreviewResult {
    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    for folder in &config.watch_folders {
        let folder = folder.trim();
        if folder.is_empty() {
            continue;
        }
        let dir = PathBuf::from(folder);
        if !dir.is_dir() {
            warnings.push(format!("Can't read {folder}."));
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                warnings.push(format!("Can't read {folder}. {err}"));
                continue;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                continue;
            };
            if let Scan::Item(row) = plan_file(&entry.path(), config) {
                rows.push(row);
            }
        }
    }
    rows.sort_by(|left, right| {
        right
            .ready
            .cmp(&left.ready)
            .then_with(|| left.file_name.to_lowercase().cmp(&right.file_name.to_lowercase()))
    });
    PreviewResult { rows, warnings }
}

pub fn plan_file(path: &Path, config: &AppConfig) -> Scan {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(_) => return Scan::Ignore,
    };
    if meta.file_type().is_symlink() {
        return Scan::Ignore;
    }
    if is_ignored_name(path) || is_partial(path) {
        return Scan::Ignore;
    }
    if meta.is_dir() {
        return plan_directory(path, config);
    }
    if !meta.is_file() {
        return Scan::Ignore;
    }
    let file_name = file_name_of(path);
    if let Some(kind) = archive::pack_kind(&file_name) {
        return Scan::Item(plan_archive(path, &file_name, kind, config));
    }
    if is_manifest_name(&file_name) {
        return Scan::Item(plan_move(
            path,
            Category::Code,
            "Project manifest",
            config,
        ));
    }
    if let Some(category) = loose_category(&file_name) {
        let reason = match category {
            Category::Code => "Source file",
            Category::Image => "Image",
            Category::Document => "Document",
            Category::Installer => "Installer",
            Category::Video => "Video",
            Category::Audio => "Audio",
            Category::Archive => "Archive",
            Category::Other => "Other",
        };
        return Scan::Item(plan_move(path, category, reason, config));
    }
    Scan::Item(plan_move(
        path,
        Category::Other,
        "Left over",
        config,
    ))
}

fn plan_directory(path: &Path, config: &AppConfig) -> Scan {
    let name = file_name_of(path);
    if name.is_empty() || config::is_kept_folder(&name, config) {
        return Scan::Ignore;
    }
    let destination = unique_destination(&unzip_dir(&organize_root(path, config)).join(&name));
    Scan::Item(ready_row(
        path,
        &destination,
        "Unpacked folder",
        Category::Archive,
        PlanAction::Move,
    ))
}

fn plan_archive(path: &Path, file_name: &str, kind: PackKind, config: &AppConfig) -> PreviewRow {
    if kind == PackKind::Opaque {
        return plan_move(path, Category::Archive, "Packed archive", config);
    }
    let root = organize_root(path, config);
    let packed = drawer_dir(&root, config, Category::Archive).join(file_name);
    if !config.categories.get(Category::Archive).enabled {
        return held_row(path, &packed, "The Zip and RAR folder is off", Category::Archive);
    }
    let listing = match archive::inspect(path, kind) {
        Ok(listing) => listing,
        Err(err) => return skip_row(path, Category::Archive, &err),
    };
    if listing.encrypted {
        return skip_row(path, Category::Archive, "Password-protected archive");
    }
    if listing.too_big {
        return plan_move(path, Category::Archive, "Too large to unpack", config);
    }
    let folder_name = archive::project_name(file_name);
    let destination = unique_destination(&unzip_dir(&root).join(folder_name));
    let reason = match kind {
        PackKind::Rar => "RAR archive",
        PackKind::Zip => "Zip archive",
        PackKind::Tar | PackKind::TarGz => "Archive",
        PackKind::Opaque => "Packed archive",
    };
    ready_row(path, &destination, reason, Category::Archive, PlanAction::Extract)
}

fn plan_move(path: &Path, category: Category, reason: &str, config: &AppConfig) -> PreviewRow {
    let setting = config.categories.get(category);
    let destination = unique_destination(
        &drawer_dir(&organize_root(path, config), config, category).join(file_name_of(path)),
    );
    if !setting.enabled {
        let reason = if category == Category::Other {
            "The others folder is off".to_string()
        } else {
            format!("The {} drawer is off", category.label())
        };
        return held_row(path, &destination, &reason, category);
    }
    if category == Category::Other {
        return ready_row(
            path,
            &destination,
            "Left over",
            category,
            PlanAction::Move,
        );
    }
    ready_row(path, &destination, reason, category, PlanAction::Move)
}

fn ready_row(
    path: &Path,
    destination: &Path,
    reason: &str,
    category: Category,
    action: PlanAction,
) -> PreviewRow {
    row(path, destination, reason, category, action, true)
}

fn held_row(path: &Path, destination: &Path, reason: &str, category: Category) -> PreviewRow {
    row(path, destination, reason, category, PlanAction::Skip, false)
}

fn skip_row(path: &Path, category: Category, reason: &str) -> PreviewRow {
    row(path, Path::new(""), reason, category, PlanAction::Skip, false)
}

fn row(
    path: &Path,
    destination: &Path,
    reason: &str,
    category: Category,
    action: PlanAction,
    ready: bool,
) -> PreviewRow {
    let source = path.display().to_string();
    PreviewRow {
        id: source.clone(),
        source,
        file_name: file_name_of(path),
        destination: destination.display().to_string(),
        reason: reason.to_string(),
        category: category.label().to_string(),
        action,
        ready,
    }
}

pub fn unique_destination(desired: &Path) -> PathBuf {
    if !desired.exists() {
        return desired.to_path_buf();
    }
    let parent = desired.parent().unwrap_or_else(|| Path::new("."));
    let name = desired
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let (stem, suffix) = split_name(&name);
    for number in 2..10_000 {
        let candidate = parent.join(format!("{stem} ({number}){suffix}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{stem}-{}", std::process::id()))
}

fn split_name(name: &str) -> (String, String) {
    let lower = name.to_lowercase();
    for suffix in [".tar.gz", ".tgz"] {
        if lower.ends_with(suffix) {
            return (
                name[..name.len() - suffix.len()].to_string(),
                name[name.len() - suffix.len()..].to_string(),
            );
        }
    }
    if let Some(dot) = name.rfind('.') {
        if dot > 0 {
            return (name[..dot].to_string(), name[dot..].to_string());
        }
    }
    (name.to_string(), String::new())
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfDrawer {
    pub key: String,
    pub label: String,
    pub hint: String,
    pub folder_name: String,
    pub path: String,
    pub enabled: bool,
    pub exists: bool,
    pub files: u32,
    pub folders: u32,
    pub newest: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfRoot {
    pub path: String,
    pub drawers: Vec<ShelfDrawer>,
}

pub fn shelf(config: &AppConfig) -> Vec<ShelfRoot> {
    config
        .watch_folders
        .iter()
        .filter_map(|folder| {
            let folder = folder.trim();
            if folder.is_empty() {
                return None;
            }
            Some(ShelfRoot {
                path: folder.to_string(),
                drawers: shelf_drawers(Path::new(folder), config),
            })
        })
        .collect()
}

fn shelf_drawers(root: &Path, config: &AppConfig) -> Vec<ShelfDrawer> {
    let mut drawers = vec![
        shelf_drawer(
            root,
            "installers",
            "Exe",
            "Programs, .exe only",
            &config.categories.installers.subpath,
            config.categories.installers.enabled,
        ),
        shelf_drawer(
            root,
            "documents",
            "Documents",
            "PDFs, notes, and office files",
            &config.categories.documents.subpath,
            config.categories.documents.enabled,
        ),
        shelf_drawer(
            root,
            "archives",
            "Zip and RAR",
            "The packed files, after they are unpacked",
            &config.categories.archives.subpath,
            config.categories.archives.enabled,
        ),
        shelf_drawer(
            root,
            "unzip",
            "unzip",
            "Unpacked archives and loose folders",
            UNZIP_FOLDER,
            true,
        ),
        shelf_drawer(
            root,
            "code",
            "Code",
            "Source files and unpacked projects",
            &config.categories.code.subpath,
            config.categories.code.enabled,
        ),
        shelf_drawer(
            root,
            "images",
            "Images",
            "Pictures and design files",
            &config.categories.images.subpath,
            config.categories.images.enabled,
        ),
        shelf_drawer(
            root,
            "video",
            "Video",
            "Clips and screen recordings",
            &config.categories.video.subpath,
            config.categories.video.enabled,
        ),
        shelf_drawer(
            root,
            "audio",
            "Audio",
            "Music and sound files",
            &config.categories.audio.subpath,
            config.categories.audio.enabled,
        ),
        shelf_drawer(
            root,
            "other",
            "Others",
            "Anything without a folder of its own",
            &config.categories.other.subpath,
            config.categories.other.enabled,
        ),
    ];
    drawers.retain(|drawer| !drawer.folder_name.trim().is_empty());
    drawers
}

fn shelf_drawer(
    root: &Path,
    key: &str,
    label: &str,
    hint: &str,
    folder_name: &str,
    enabled: bool,
) -> ShelfDrawer {
    let folder_name = folder_name.trim().to_string();
    let path = root.join(&folder_name);
    let (exists, files, folders, newest) = census(&path);
    ShelfDrawer {
        key: key.to_string(),
        label: label.to_string(),
        hint: hint.to_string(),
        folder_name,
        path: path.display().to_string(),
        enabled,
        exists,
        files,
        folders,
        newest,
    }
}

fn census(path: &Path) -> (bool, u32, u32, Vec<String>) {
    if !path.is_dir() {
        return (false, 0, 0, Vec::new());
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return (true, 0, 0, Vec::new());
    };
    let mut files = 0u32;
    let mut folders = 0u32;
    let mut newest = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if lower.starts_with('.') || lower == "desktop.ini" || lower == "thumbs.db" {
            continue;
        }
        let modified = entry
            .metadata()
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_millis() as u64)
            .unwrap_or(0);
        if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            folders += 1;
        } else {
            files += 1;
        }
        newest.push((modified, name));
    }
    newest.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    let newest = newest.into_iter().take(3).map(|(_, name)| name).collect();
    (true, files, folders, newest)
}

fn is_manifest_name(file_name: &str) -> bool {
    archive::marker_name(&[file_name.to_string()]).is_some()
}

fn loose_category(file_name: &str) -> Option<Category> {
    let extension = file_name.rsplit('.').next()?.to_lowercase();
    if extension == file_name.to_lowercase() {
        return None;
    }
    if SOURCE_EXTENSIONS.contains(&extension.as_str()) {
        return Some(Category::Code);
    }
    if matches!(
        extension.as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" | "avif" | "tif"
            | "tiff" | "psd" | "ai"
    ) {
        return Some(Category::Image);
    }
    if matches!(
        extension.as_str(),
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "csv" | "md"
    ) {
        return Some(Category::Document);
    }
    if extension == "exe" {
        return Some(Category::Installer);
    }
    if matches!(
        extension.as_str(),
        "mp4" | "mkv" | "mov" | "webm" | "avi" | "wmv"
    ) {
        return Some(Category::Video);
    }
    if matches!(
        extension.as_str(),
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a"
    ) {
        return Some(Category::Audio);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::write_stored_zip;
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
    fn classifies_github_project_zip() {
        let root = Temp(scratch("github"));
        let inbox = root.0.join("in");
        fs::create_dir_all(&inbox).unwrap();
        let zip_path = inbox.join("repo-main.zip");
        write_stored_zip(
            &zip_path,
            &[
                ("repo-main/package.json", br#"{"name":"repo"}"#),
                ("repo-main/src/index.js", b"console.log(1)"),
            ],
        );
        let config = config_for(&inbox, &root.0.join("lib"));
        match plan_file(&zip_path, &config) {
            Scan::Item(row) => {
                assert!(row.ready);
                assert_eq!(row.action, PlanAction::Extract);
                assert_eq!(row.reason, "Zip archive");
                assert!(
                    row.destination.ends_with("unzip\\repo")
                        || row.destination.ends_with("unzip/repo"),
                    "{}",
                    row.destination
                );
            }
            Scan::Ignore => panic!("github zip was ignored"),
        }
    }

    #[test]
    fn exe_stays_inside_the_download_folder() {
        let root = Temp(scratch("exe"));
        let inbox = root.0.join("in");
        fs::create_dir_all(&inbox).unwrap();
        let path = inbox.join("setup.exe");
        fs::write(&path, b"MZ").unwrap();
        let config = config_for(&inbox, &inbox);
        match plan_file(&path, &config) {
            Scan::Item(row) => {
                assert!(row.ready);
                assert_eq!(row.action, PlanAction::Move);
                assert!(
                    row.destination.ends_with("exe\\setup.exe")
                        || row.destination.ends_with("exe/setup.exe"),
                    "{}",
                    row.destination
                );
            }
            Scan::Ignore => panic!("exe was ignored"),
        }
    }

    #[test]
    fn loose_folder_moves_into_unzip() {
        let root = Temp(scratch("folder"));
        let inbox = root.0.join("in");
        fs::create_dir_all(inbox.join("project")).unwrap();
        fs::create_dir_all(inbox.join("archive")).unwrap();
        fs::create_dir_all(inbox.join("unzip")).unwrap();
        let config = config_for(&inbox, &inbox);
        match plan_file(&inbox.join("project"), &config) {
            Scan::Item(row) => {
                assert!(row.ready);
                assert_eq!(row.action, PlanAction::Move);
                assert!(
                    row.destination.ends_with("unzip\\project")
                        || row.destination.ends_with("unzip/project"),
                    "{}",
                    row.destination
                );
            }
            Scan::Ignore => panic!("folder was ignored"),
        }
        assert!(matches!(plan_file(&inbox.join("archive"), &config), Scan::Ignore));
        assert!(matches!(plan_file(&inbox.join("unzip"), &config), Scan::Ignore));
        fs::create_dir_all(inbox.join("others")).unwrap();
        assert!(matches!(plan_file(&inbox.join("others"), &config), Scan::Ignore));
    }

    #[test]
    fn leftovers_land_in_others() {
        let root = Temp(scratch("others"));
        let inbox = root.0.join("in");
        fs::create_dir_all(&inbox).unwrap();
        let config = config_for(&inbox, &inbox);
        for name in ["disc.iso", "driver.sys", "setup.msi", "notes.log"] {
            let path = inbox.join(name);
            fs::write(&path, b"x").unwrap();
            match plan_file(&path, &config) {
                Scan::Item(row) => {
                    assert!(row.ready, "{name} was held: {}", row.reason);
                    assert_eq!(row.action, PlanAction::Move);
                    assert_eq!(row.reason, "Left over");
                    assert!(
                        row.destination.ends_with(&format!("others\\{name}"))
                            || row.destination.ends_with(&format!("others/{name}")),
                        "{name} -> {}",
                        row.destination
                    );
                }
                Scan::Ignore => panic!("{name} was ignored"),
            }
        }
    }

    #[test]
    fn skips_partial_downloads() {
        let root = Temp(scratch("partial"));
        let inbox = root.0.join("in");
        fs::create_dir_all(&inbox).unwrap();
        let path = inbox.join("repo.zip.crdownload");
        fs::write(&path, b"partial").unwrap();
        let config = config_for(&inbox, &root.0.join("lib"));
        assert!(matches!(plan_file(&path, &config), Scan::Ignore));
    }

    #[test]
    fn collision_adds_numeric_suffix() {
        let root = Temp(scratch("collision"));
        let desired = root.0.join("photo.png");
        fs::write(&desired, b"a").unwrap();
        let next = unique_destination(&desired);
        assert_eq!(next.file_name().unwrap(), "photo (2).png");
    }
}
