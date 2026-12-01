use crate::archive::{self, PackKind};
use crate::config::{
    self, drawer_dir, organize_root, unzip_dir, AppConfig, Category, CustomDrawer, NameMatch,
    NameRule, UNZIP_FOLDER,
};
use crate::paths::same_path;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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
    pub size: u64,
    pub modified: i64,
    pub renamed: bool,
    pub folder: bool,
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
    in_inbox(path, config)
        && !is_ignored_name(path)
        && !is_partial(path)
        && !is_user_ignored(path, config)
        && !is_left(path, config)
}

pub fn is_user_ignored(path: &Path, config: &AppConfig) -> bool {
    let name = file_name_of(path);
    !name.is_empty() && config.ignore.iter().any(|pattern| ignore_matches(&name, pattern))
}

pub fn is_left(path: &Path, config: &AppConfig) -> bool {
    config.left_files.iter().any(|item| {
        let item = item.trim();
        !item.is_empty() && same_path(Path::new(item), path)
    })
}

fn ignore_matches(file_name: &str, pattern: &str) -> bool {
    let pattern = pattern.trim().to_lowercase();
    if pattern.is_empty() {
        return false;
    }
    let file = file_name.to_lowercase();
    if file == pattern {
        return true;
    }
    let token = pattern
        .trim_start_matches('*')
        .trim_start_matches('.')
        .to_string();
    if token.is_empty() {
        return false;
    }
    let ext = extension_of(file_name);
    if ext.is_empty() {
        return false;
    }
    let extension_pattern = pattern.starts_with('.')
        || pattern.starts_with("*.")
        || !pattern.contains('.')
        || pattern == ext
        || pattern == format!(".{ext}");
    extension_pattern && (ext == token || format!(".{ext}") == pattern)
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
    sort_rows(&mut rows);
    PreviewResult { rows, warnings }
}

pub fn preview_paths(config: &AppConfig, paths: &[String]) -> PreviewResult {
    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    for raw in paths {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let path = PathBuf::from(raw);
        if !path.exists() {
            warnings.push(format!("Can't read {raw}."));
            continue;
        }
        match plan_file(&path, config) {
            Scan::Item(row) => rows.push(row),
            Scan::Ignore => warnings.push(format!("{raw} stays put.")),
        }
    }
    sort_rows(&mut rows);
    PreviewResult { rows, warnings }
}

fn sort_rows(rows: &mut [PreviewRow]) {
    rows.sort_by(|left, right| {
        right
            .ready
            .cmp(&left.ready)
            .then_with(|| left.file_name.to_lowercase().cmp(&right.file_name.to_lowercase()))
    });
}

pub fn plan_file(path: &Path, config: &AppConfig) -> Scan {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(_) => return Scan::Ignore,
    };
    if meta.file_type().is_symlink() {
        return Scan::Ignore;
    }
    if is_ignored_name(path) || is_user_ignored(path, config) {
        return Scan::Ignore;
    }
    if is_partial(path) {
        return finish_row(path, &meta, config, Scan::Item(partial_row(path)));
    }
    let planned = if meta.is_dir() {
        plan_directory(path, config)
    } else if meta.is_file() {
        plan_regular_file(path, config)
    } else {
        Scan::Ignore
    };
    finish_row(path, &meta, config, planned)
}

fn plan_regular_file(path: &Path, config: &AppConfig) -> Scan {
    let file_name = file_name_of(path);
    if let Some(route) = name_route(&file_name, config) {
        return Scan::Item(plan_route(path, route, config));
    }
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
    if let Some(route) = name_route(&name, config) {
        return Scan::Item(plan_route(path, route, config));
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
    let code_project =
        archive::is_github_archive(file_name) || archive::marker_name(&listing.names).is_some();
    let unpack = config.unzip_all_archives || (config.unzip_code_projects && code_project);
    if !unpack {
        return plan_move(path, Category::Archive, "Packed archive", config);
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
        let reason = format!("The {} drawer is off", setting.subpath.trim());
        return held_row(path, &destination, &reason, category);
    }
    ready_row(path, &destination, reason, category, PlanAction::Move)
}

enum NameRoute<'a> {
    Custom(&'a CustomDrawer, &'a NameRule),
    Builtin(Category, &'a NameRule),
}

fn plan_route(path: &Path, route: NameRoute<'_>, config: &AppConfig) -> PreviewRow {
    match route {
        NameRoute::Builtin(category, rule) => plan_move(path, category, &rule_reason(rule), config),
        NameRoute::Custom(drawer, rule) => plan_custom(path, drawer, &rule_reason(rule), config),
    }
}

fn plan_custom(path: &Path, drawer: &CustomDrawer, reason: &str, config: &AppConfig) -> PreviewRow {
    let name = drawer.name.trim();
    let destination = unique_destination(&organize_root(path, config).join(name).join(file_name_of(path)));
    if !drawer.enabled {
        return row_named(
            path,
            &destination,
            &format!("The {name} drawer is off"),
            name,
            PlanAction::Skip,
            false,
        );
    }
    row_named(path, &destination, reason, name, PlanAction::Move, true)
}

fn name_route<'a>(file_name: &str, config: &'a AppConfig) -> Option<NameRoute<'a>> {
    for drawer in &config.custom_drawers {
        if let Some(rule) = first_rule(file_name, &drawer.rules) {
            return Some(NameRoute::Custom(drawer, rule));
        }
    }
    for category in Category::all() {
        let setting = config.categories.get(category);
        if let Some(rule) = first_rule(file_name, &setting.rules) {
            return Some(NameRoute::Builtin(category, rule));
        }
    }
    None
}

fn first_rule<'a>(file_name: &str, rules: &'a [NameRule]) -> Option<&'a NameRule> {
    rules.iter().find(|rule| rule_matches(file_name, rule))
}

fn rule_matches(file_name: &str, rule: &NameRule) -> bool {
    let pattern = rule.value.trim();
    if pattern.is_empty() {
        return false;
    }
    let pattern = pattern.to_lowercase();
    let full = file_name.to_lowercase();
    let stem = file_stem(file_name).to_lowercase();
    match rule.kind {
        NameMatch::Prefix => full.starts_with(&pattern),
        NameMatch::Suffix => stem.ends_with(&pattern) || full.ends_with(&pattern),
        NameMatch::Extension => {
            let wanted = pattern.trim_start_matches('.');
            !wanted.is_empty() && extension_of(file_name) == wanted
        }
    }
}

fn extension_of(file_name: &str) -> String {
    let lower = file_name.to_lowercase();
    if let Some(stem) = lower.strip_suffix(".tar.gz") {
        if !stem.is_empty() {
            return "tar.gz".into();
        }
    }
    match lower.rfind('.') {
        Some(dot) if dot > 0 => lower[dot + 1..].to_string(),
        _ => String::new(),
    }
}

fn file_stem(file_name: &str) -> &str {
    let lower = file_name.to_lowercase();
    for suffix in [".tar.gz", ".tgz"] {
        if lower.ends_with(suffix) && file_name.len() > suffix.len() {
            return &file_name[..file_name.len() - suffix.len()];
        }
    }
    if let Some(dot) = file_name.rfind('.') {
        if dot > 0 {
            return &file_name[..dot];
        }
    }
    file_name
}

fn rule_reason(rule: &NameRule) -> String {
    let value = rule.value.trim();
    match rule.kind {
        NameMatch::Prefix => format!("Name starts with {value}"),
        NameMatch::Suffix => format!("Name ends with {value}"),
        NameMatch::Extension => {
            let value = value.trim_start_matches('.');
            format!("Extension .{value}")
        }
    }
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
    row_named(path, destination, reason, category.label(), action, ready)
}

fn row_named(
    path: &Path,
    destination: &Path,
    reason: &str,
    category: &str,
    action: PlanAction,
    ready: bool,
) -> PreviewRow {
    let file_name = file_name_of(path);
    let (size, modified, folder) = file_facts(path);
    let dest_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let renamed = action == PlanAction::Move
        && ready
        && !dest_name.is_empty()
        && !dest_name.eq_ignore_ascii_case(&file_name);
    let source = path.display().to_string();
    PreviewRow {
        id: source.clone(),
        source,
        file_name,
        destination: destination.display().to_string(),
        reason: reason.to_string(),
        category: category.to_string(),
        action,
        ready,
        size,
        modified,
        renamed,
        folder,
    }
}

fn file_facts(path: &Path) -> (u64, i64, bool) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return (0, 0, false);
    };
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|time| time.as_millis() as i64)
        .unwrap_or(0);
    (meta.len(), modified, meta.is_dir())
}

fn partial_row(path: &Path) -> PreviewRow {
    let stripped = strip_partial(&file_name_of(path));
    let category = loose_category(&stripped).unwrap_or(Category::Other);
    row(
        path,
        Path::new(""),
        "Still downloading",
        category,
        PlanAction::Skip,
        false,
    )
}

fn strip_partial(name: &str) -> String {
    let lower = name.to_lowercase();
    for extension in PARTIAL_EXTENSIONS {
        let suffix = format!(".{extension}");
        if lower.ends_with(&suffix) && name.len() > suffix.len() {
            return name[..name.len() - suffix.len()].to_string();
        }
    }
    name.to_string()
}

fn finish_row(path: &Path, meta: &std::fs::Metadata, config: &AppConfig, planned: Scan) -> Scan {
    match planned {
        Scan::Item(mut row) => {
            if is_left(path, config) {
                row.ready = false;
                row.action = PlanAction::Skip;
                row.reason = "Left".into();
                row.renamed = false;
            } else if row.ready && meta.is_file() && is_locked(path) {
                row.ready = false;
                row.action = PlanAction::Skip;
                row.reason = "Still in use".into();
                row.renamed = false;
            }
            Scan::Item(row)
        }
        other => other,
    }
}

fn is_locked(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        match std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1 | 2 | 4)
            .open(path)
        {
            Err(err) => matches!(err.raw_os_error(), Some(32) | Some(33)),
            Ok(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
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
pub struct DrawerEntry {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub modified: u64,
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
    pub names: Vec<String>,
    pub entries: Vec<DrawerEntry>,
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
            "Unzip",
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
    ];
    for drawer in &config.custom_drawers {
        let name = drawer.name.trim();
        if name.is_empty() {
            continue;
        }
        drawers.push(shelf_drawer(
            root,
            &format!("custom:{}", drawer.id),
            name,
            &rule_blurb(&drawer.rules),
            name,
            drawer.enabled,
        ));
    }
    drawers.push(shelf_drawer(
        root,
        "other",
        "Others",
        "Anything without a folder of its own",
        &config.categories.other.subpath,
        config.categories.other.enabled,
    ));
    drawers.retain(|drawer| !drawer.folder_name.trim().is_empty());
    drawers
}

fn rule_blurb(rules: &[NameRule]) -> String {
    if rules.is_empty() {
        return "Custom drawer".into();
    }
    rules
        .iter()
        .map(|rule| {
            let kind = match rule.kind {
                NameMatch::Prefix => "Prefix",
                NameMatch::Suffix => "Suffix",
                NameMatch::Extension => "Extension",
            };
            format!("{kind} {}", rule.value.trim())
        })
        .collect::<Vec<_>>()
        .join(" · ")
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
    let (exists, files, folders, newest, names, entries) = census(&path);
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
        names,
        entries,
    }
}

fn census(path: &Path) -> (bool, u32, u32, Vec<String>, Vec<String>, Vec<DrawerEntry>) {
    if !path.is_dir() {
        return (false, 0, 0, Vec::new(), Vec::new(), Vec::new());
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return (true, 0, 0, Vec::new(), Vec::new(), Vec::new());
    };
    let mut files = 0u32;
    let mut folders = 0u32;
    let mut newest = Vec::new();
    let mut names = Vec::new();
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if lower.starts_with('.') || lower == "desktop.ini" || lower == "thumbs.db" {
            continue;
        }
        let meta = entry.metadata().ok();
        let modified = meta
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_millis() as u64)
            .unwrap_or(0);
        let size = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
        let is_folder = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if is_folder {
            folders += 1;
        } else {
            files += 1;
        }
        let full = entry.path().display().to_string();
        names.push(name.clone());
        newest.push((modified, name.clone()));
        items.push(DrawerEntry {
            name,
            path: full,
            folder: is_folder,
            size,
            modified,
        });
    }
    newest.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    let newest = newest.into_iter().take(3).map(|(_, name)| name).collect();
    names.sort_by(|left, right| left.to_lowercase().cmp(&right.to_lowercase()));
    items.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    if items.len() > 2000 {
        items.truncate(2000);
    }
    (true, files, folders, newest, names, items)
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
                    row.destination.ends_with("4. Unzip\\repo")
                        || row.destination.ends_with("4. Unzip/repo"),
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
                    row.destination.ends_with("1. Exe\\setup.exe")
                        || row.destination.ends_with("1. Exe/setup.exe"),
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
        fs::create_dir_all(inbox.join("3. Archive")).unwrap();
        fs::create_dir_all(inbox.join("4. Unzip")).unwrap();
        let config = config_for(&inbox, &inbox);
        match plan_file(&inbox.join("project"), &config) {
            Scan::Item(row) => {
                assert!(row.ready);
                assert_eq!(row.action, PlanAction::Move);
                assert!(
                    row.destination.ends_with("4. Unzip\\project")
                        || row.destination.ends_with("4. Unzip/project"),
                    "{}",
                    row.destination
                );
            }
            Scan::Ignore => panic!("folder was ignored"),
        }
        assert!(matches!(plan_file(&inbox.join("3. Archive"), &config), Scan::Ignore));
        assert!(matches!(plan_file(&inbox.join("4. Unzip"), &config), Scan::Ignore));
        fs::create_dir_all(inbox.join("9. Others")).unwrap();
        assert!(matches!(plan_file(&inbox.join("9. Others"), &config), Scan::Ignore));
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
                        row.destination.ends_with(&format!("9. Others\\{name}"))
                            || row.destination.ends_with(&format!("9. Others/{name}")),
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
        match plan_file(&path, &config) {
            Scan::Item(row) => {
                assert!(!row.ready);
                assert_eq!(row.reason, "Still downloading");
            }
            Scan::Ignore => panic!("partial download should stay on the desk"),
        }
    }

    #[test]
    fn collision_adds_numeric_suffix() {
        let root = Temp(scratch("collision"));
        let desired = root.0.join("photo.png");
        fs::write(&desired, b"a").unwrap();
        let next = unique_destination(&desired);
        assert_eq!(next.file_name().unwrap(), "photo (2).png");
    }

    #[test]
    fn name_rules_file_into_that_drawer() {
        let root = Temp(scratch("names"));
        let inbox = root.0.join("in");
        fs::create_dir_all(&inbox).unwrap();
        let mut config = config_for(&inbox, &inbox);
        config.custom_drawers.push(crate::config::CustomDrawer {
            id: "shots".into(),
            name: "Shots".into(),
            enabled: true,
            rules: vec![
                crate::config::NameRule {
                    id: "prefix".into(),
                    kind: crate::config::NameMatch::Prefix,
                    value: "shot".into(),
                },
                crate::config::NameRule {
                    id: "suffix".into(),
                    kind: crate::config::NameMatch::Suffix,
                    value: "_final".into(),
                },
            ],
        });
        fs::create_dir_all(inbox.join("Shots")).unwrap();
        for name in ["shot-1.png", "report_final.pdf"] {
            let path = inbox.join(name);
            fs::write(&path, b"x").unwrap();
            match plan_file(&path, &config) {
                Scan::Item(row) => {
                    assert!(row.ready, "{name}");
                    assert_eq!(row.action, PlanAction::Move);
                    assert!(
                        row.destination.ends_with(&format!("Shots\\{name}"))
                            || row.destination.ends_with(&format!("Shots/{name}")),
                        "{name} -> {}",
                        row.destination
                    );
                }
                Scan::Ignore => panic!("{name} was ignored"),
            }
        }
        fs::write(inbox.join("notes.pdf"), b"x").unwrap();
        config.categories.documents.rules.push(crate::config::NameRule {
            id: "pdf".into(),
            kind: crate::config::NameMatch::Extension,
            value: ".pdf".into(),
        });
        match plan_file(&inbox.join("notes.pdf"), &config) {
            Scan::Item(row) => {
                assert!(row.ready);
                assert_eq!(row.reason, "Extension .pdf");
                assert!(
                    row.destination.ends_with("Documents\\notes.pdf")
                        || row.destination.ends_with("Documents/notes.pdf"),
                    "{}",
                    row.destination
                );
            }
            Scan::Ignore => panic!("pdf was ignored"),
        }
        assert!(matches!(plan_file(&inbox.join("Shots"), &config), Scan::Ignore));
        let plain = inbox.join("photo.png");
        fs::write(&plain, b"x").unwrap();
        match plan_file(&plain, &config) {
            Scan::Item(row) => assert!(
                row.destination.ends_with("Images\\photo.png")
                    || row.destination.ends_with("Images/photo.png"),
                "{}",
                row.destination
            ),
            Scan::Ignore => panic!("photo was ignored"),
        }
        config.ignore.push(".png".into());
        assert!(matches!(plan_file(&plain, &config), Scan::Ignore));
        config.ignore.clear();
        config.left_files.push(plain.display().to_string());
        match plan_file(&plain, &config) {
            Scan::Item(row) => {
                assert!(!row.ready);
                assert_eq!(row.reason, "Left");
            }
            Scan::Ignore => panic!("left file disappeared"),
        }
    }
}
