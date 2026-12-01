use crate::paths::{path_within, same_path};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Code,
    Image,
    Document,
    Installer,
    Video,
    Audio,
    Archive,
    Other,
}

impl Category {
    pub fn all() -> [Category; 8] {
        [
            Category::Code,
            Category::Image,
            Category::Document,
            Category::Installer,
            Category::Video,
            Category::Audio,
            Category::Archive,
            Category::Other,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Code => "Code",
            Category::Image => "Images",
            Category::Document => "Documents",
            Category::Installer => "Exe",
            Category::Video => "Video",
            Category::Audio => "Audio",
            Category::Archive => "Zip and RAR",
            Category::Other => "Others",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NameMatch {
    Prefix,
    Suffix,
    Extension,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NameRule {
    pub id: String,
    pub kind: NameMatch,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomDrawer {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub rules: Vec<NameRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategorySetting {
    pub enabled: bool,
    pub subpath: String,
    #[serde(default)]
    pub rules: Vec<NameRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Categories {
    pub code: CategorySetting,
    pub images: CategorySetting,
    pub documents: CategorySetting,
    pub installers: CategorySetting,
    pub video: CategorySetting,
    pub audio: CategorySetting,
    pub archives: CategorySetting,
    pub other: CategorySetting,
}

impl Categories {
    pub fn preset() -> Self {
        Self {
            code: drawer(true, "5. Code"),
            images: drawer(true, "6. Images"),
            documents: drawer(true, "2. Documents"),
            installers: drawer(true, "1. Exe"),
            video: drawer(true, "7. Video"),
            audio: drawer(true, "8. Audio"),
            archives: drawer(true, "3. Archive"),
            other: drawer(true, "9. Others"),
        }
    }

    pub fn get(&self, category: Category) -> &CategorySetting {
        match category {
            Category::Code => &self.code,
            Category::Image => &self.images,
            Category::Document => &self.documents,
            Category::Installer => &self.installers,
            Category::Video => &self.video,
            Category::Audio => &self.audio,
            Category::Archive => &self.archives,
            Category::Other => &self.other,
        }
    }

    pub fn get_mut(&mut self, category: Category) -> &mut CategorySetting {
        match category {
            Category::Code => &mut self.code,
            Category::Image => &mut self.images,
            Category::Document => &mut self.documents,
            Category::Installer => &mut self.installers,
            Category::Video => &mut self.video,
            Category::Audio => &mut self.audio,
            Category::Archive => &mut self.archives,
            Category::Other => &mut self.other,
        }
    }
}

fn drawer(enabled: bool, subpath: &str) -> CategorySetting {
    CategorySetting {
        enabled,
        subpath: subpath.to_string(),
        rules: Vec::new(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub watch_folders: Vec<String>,
    pub library_root: String,
    pub categories: Categories,
    pub unzip_code_projects: bool,
    pub unzip_all_archives: bool,
    pub settle_seconds: u64,
    pub watch_enabled: bool,
    pub setup_complete: bool,
    pub launch_at_login: bool,
    #[serde(default)]
    pub custom_drawers: Vec<CustomDrawer>,
    /// File names or extensions that stay in the inbox and never enter a plan.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Paths the user left on the desk. Refresh and watch will not select them.
    #[serde(default)]
    pub left_files: Vec<String>,
    /// Login starts in the tray. The window stays closed until it is opened.
    #[serde(default)]
    pub start_in_tray: bool,
    /// Watching asks Accept/Decline before filing a new file.
    #[serde(default = "default_true")]
    pub ask_before_watch: bool,
    /// Folders opened in one click from Quick Path.
    #[serde(default)]
    pub quick_paths: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            watch_folders: vec![default_downloads()],
            library_root: default_library(),
            categories: Categories::preset(),
            unzip_code_projects: true,
            unzip_all_archives: false,
            settle_seconds: 5,
            watch_enabled: false,
            setup_complete: false,
            launch_at_login: false,
            custom_drawers: Vec::new(),
            ignore: Vec::new(),
            left_files: Vec::new(),
            start_in_tray: false,
            ask_before_watch: true,
            quick_paths: Vec::new(),
        }
    }
}

impl Default for Categories {
    fn default() -> Self {
        Self::preset()
    }
}

pub fn default_downloads() -> String {
    std::env::var("USERPROFILE")
        .map(|home| PathBuf::from(home).join("Downloads").to_string_lossy().to_string())
        .unwrap_or_else(|_| "Downloads".into())
}

pub fn default_library() -> String {
    default_downloads()
}

pub const UNZIP_FOLDER: &str = "4. Unzip";

pub fn organize_root(path: &Path, config: &AppConfig) -> PathBuf {
    if let Some(parent) = path.parent() {
        let inside = config.watch_folders.iter().any(|folder| {
            let folder = folder.trim();
            !folder.is_empty() && same_path(parent, Path::new(folder))
        });
        if inside {
            return parent.to_path_buf();
        }
    }
    PathBuf::from(config.library_root.trim())
}

pub fn drawer_dir(root: &Path, config: &AppConfig, category: Category) -> PathBuf {
    root.join(config.categories.get(category).subpath.trim())
}

pub fn unzip_dir(root: &Path) -> PathBuf {
    root.join(UNZIP_FOLDER)
}

pub fn is_kept_folder(name: &str, config: &AppConfig) -> bool {
    if is_unzip_name(name) {
        return true;
    }
    Category::all().iter().any(|category| {
        config
            .categories
            .get(*category)
            .subpath
            .trim()
            .eq_ignore_ascii_case(name)
    }) || config.custom_drawers.iter().any(|drawer| {
        drawer.name.trim().eq_ignore_ascii_case(name)
    })
}

fn settle_layout(config: &mut AppConfig) {
    let preset = Categories::preset();
    migrate_named(
        &mut config.categories.installers.subpath,
        &preset.installers.subpath,
        &["exe", "Exe", "Installers", "1. Exe"],
    );
    migrate_named(
        &mut config.categories.documents.subpath,
        &preset.documents.subpath,
        &["Documents", "2. Documents"],
    );
    migrate_named(
        &mut config.categories.archives.subpath,
        &preset.archives.subpath,
        &["archive", "Archive", "Archives", "3. Archive"],
    );
    migrate_named(
        &mut config.categories.code.subpath,
        &preset.code.subpath,
        &["Code", "5. Code"],
    );
    migrate_named(
        &mut config.categories.images.subpath,
        &preset.images.subpath,
        &["Images", "Pictures", "6. Images"],
    );
    migrate_named(
        &mut config.categories.video.subpath,
        &preset.video.subpath,
        &["Video", "7. Video"],
    );
    migrate_named(
        &mut config.categories.audio.subpath,
        &preset.audio.subpath,
        &["Audio", "8. Audio"],
    );
    migrate_named(
        &mut config.categories.other.subpath,
        &preset.other.subpath,
        &["others", "Other", "other", "Others", "9. Others"],
    );
    if config.categories.other.subpath.eq_ignore_ascii_case("other")
        || config.categories.other.subpath.eq_ignore_ascii_case("others")
    {
        config.categories.other.enabled = true;
    }
    for setting in [
        &mut config.categories.code,
        &mut config.categories.images,
        &mut config.categories.documents,
        &mut config.categories.installers,
        &mut config.categories.video,
        &mut config.categories.audio,
        &mut config.categories.archives,
        &mut config.categories.other,
    ] {
        setting.subpath = title_drawer_name(&setting.subpath);
    }
    for drawer in &mut config.custom_drawers {
        drawer.name = title_drawer_name(&drawer.name);
    }
    if let Some(folder) = config
        .watch_folders
        .iter()
        .find(|folder| !folder.trim().is_empty())
    {
        config.library_root = folder.trim().to_string();
    }
}

fn migrate_named(current: &mut String, target: &str, aliases: &[&str]) {
    let value = current.trim();
    if value.is_empty() {
        return;
    }
    if aliases.iter().any(|alias| value.eq_ignore_ascii_case(alias)) {
        *current = target.to_string();
    }
}

fn title_drawer_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let (prefix, rest) = match numbered_prefix(trimmed) {
        Some((number, rest)) => (format!("{number}. "), rest),
        None => (String::new(), trimmed),
    };
    let mut chars = rest.chars();
    let Some(first) = chars.next() else {
        return format!("{prefix}{rest}");
    };
    format!("{prefix}{}{}", first.to_uppercase(), chars.as_str())
}

pub fn is_unzip_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.eq_ignore_ascii_case(UNZIP_FOLDER) || trimmed.eq_ignore_ascii_case("unzip") {
        return true;
    }
    numbered_prefix(trimmed)
        .map(|(_, rest)| rest.eq_ignore_ascii_case("unzip"))
        .unwrap_or(false)
}

fn numbered_prefix(name: &str) -> Option<(u32, &str)> {
    let bytes = name.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }
    if index == 0 || index >= bytes.len() || bytes[index] != b'.' {
        return None;
    }
    let number = name[..index].parse().ok()?;
    let rest = name[index + 1..].trim_start();
    if rest.is_empty() {
        return None;
    }
    Some((number, rest))
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let next = base.join("Orset");
    let previous = base.join("DeskKeeper");
    if !next.exists() && previous.exists() {
        let _ = std::fs::rename(&previous, &next);
    }
    next
}

pub fn normalize(config: &mut AppConfig) {
    for category in Category::all() {
        let setting = config.categories.get_mut(category);
        setting.subpath = setting.subpath.trim().to_string();
        normalize_rules(&mut setting.rules);
    }
    for drawer in &mut config.custom_drawers {
        drawer.id = drawer.id.trim().to_string();
        drawer.name = drawer.name.trim().to_string();
        normalize_rules(&mut drawer.rules);
    }
    config.ignore = config
        .ignore
        .iter()
        .map(|item| ignore_token(item))
        .filter(|item| !item.is_empty())
        .collect();
    config.left_files = config
        .left_files
        .iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    config.quick_paths = config
        .quick_paths
        .iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    for category in Category::all() {
        let setting = config.categories.get_mut(category);
        setting.subpath = title_drawer_name(&setting.subpath);
    }
    for drawer in &mut config.custom_drawers {
        drawer.name = title_drawer_name(&drawer.name);
    }
}

fn ignore_token(value: &str) -> String {
    let trimmed = value.trim();
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

fn normalize_rules(rules: &mut [NameRule]) {
    for rule in rules {
        rule.id = rule.id.trim().to_string();
        rule.value = rule.value.trim().to_string();
    }
}

pub fn validate(config: &AppConfig) -> Result<(), String> {
    if config.watch_folders.iter().all(|folder| folder.trim().is_empty()) {
        return Err("Choose a folder to watch.".into());
    }
    if config.settle_seconds == 0 || config.settle_seconds > 300 {
        return Err("Settle time has to be between 1 and 300 seconds.".into());
    }
    let mut names = Vec::new();
    let mut patterns = HashSet::new();
    for category in Category::all() {
        let setting = config.categories.get(category);
        check_folder_name(category.label(), setting.subpath.trim(), &mut names)?;
        check_rules(category.label(), &setting.rules, &mut patterns)?;
    }
    let mut ids = HashSet::new();
    for drawer in &config.custom_drawers {
        if drawer.id.is_empty() || !ids.insert(drawer.id.clone()) {
            return Err("Each drawer needs its own id.".into());
        }
        let label = if drawer.name.is_empty() {
            "A drawer"
        } else {
            drawer.name.as_str()
        };
        check_folder_name(label, drawer.name.trim(), &mut names)?;
        check_rules(label, &drawer.rules, &mut patterns)?;
    }
    Ok(())
}

fn check_folder_name(label: &str, name: &str, names: &mut Vec<String>) -> Result<(), String> {
    if !single_folder_name(name) {
        return Err(format!(
            "{label} needs a single folder name inside the watched folder."
        ));
    }
    if is_unzip_name(name) {
        return Err("Unzip is reserved for unpacked zip and rar files.".into());
    }
    let key = name.to_lowercase();
    if names.iter().any(|existing| existing == &key) {
        return Err("Each folder needs its own name.".into());
    }
    names.push(key);
    Ok(())
}

fn single_folder_name(name: &str) -> bool {
    let path = Path::new(name);
    !name.is_empty()
        && !path.is_absolute()
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains(':')
        && !name.contains('*')
        && !name.contains('?')
        && !name.contains('"')
        && !name.contains('<')
        && !name.contains('>')
        && !name.contains('|')
        && !name.ends_with('.')
        && !name.ends_with(' ')
        && !name.starts_with(' ')
        && !reserved_windows_name(name)
}

fn reserved_windows_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name);
    matches!(
        base.to_ascii_lowercase().as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

fn check_rules(owner: &str, rules: &[NameRule], seen: &mut HashSet<String>) -> Result<(), String> {
    for rule in rules {
        if rule.id.is_empty() {
            return Err("Each rule needs an id.".into());
        }
        let value = rule.value.trim();
        if value.is_empty() {
            return Err(format!("{owner} has an empty name rule."));
        }
        if value.len() > 80 || value.contains('/') || value.contains('\\') {
            return Err(format!("{owner} has a name rule Orset can't use."));
        }
        let (kind, key_value) = match rule.kind {
            NameMatch::Prefix => ("prefix", value.to_lowercase()),
            NameMatch::Suffix => ("suffix", value.to_lowercase()),
            NameMatch::Extension => ("extension", value.trim_start_matches('.').to_lowercase()),
        };
        if kind == "extension" && (key_value.is_empty() || key_value.contains('/') || key_value.contains('\\')) {
            return Err(format!("{owner} has an extension rule Orset can't use."));
        }
        let key = format!("{kind}:{key_value}");
        if !seen.insert(key) {
            return Err(format!("The {kind} \"{value}\" is already used."));
        }
    }
    Ok(())
}

pub fn apply_folder_renames(previous: &AppConfig, next: &AppConfig) -> Result<(), String> {
    let pairs = renamed_pairs(previous, next);
    if pairs.is_empty() {
        return Ok(());
    }
    let mut roots = Vec::new();
    for folder in previous
        .watch_folders
        .iter()
        .chain(next.watch_folders.iter())
    {
        let folder = folder.trim();
        if folder.is_empty() {
            continue;
        }
        let path = PathBuf::from(folder);
        if path.is_dir() && !roots.iter().any(|root: &PathBuf| same_path(root, &path)) {
            roots.push(path);
        }
    }
    let mut done = Vec::new();
    for root in roots {
        match rename_in_root(&root, &pairs) {
            Ok(moves) => done.extend(moves),
            Err(err) => {
                for (current, original) in done.into_iter().rev() {
                    let _ = fs::rename(current, original);
                }
                return Err(err);
            }
        }
    }
    Ok(())
}

fn renamed_pairs(previous: &AppConfig, next: &AppConfig) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for category in Category::all() {
        let old = previous.categories.get(category).subpath.trim();
        let new = next.categories.get(category).subpath.trim();
        if !old.is_empty() && !new.is_empty() && old != new {
            pairs.push((old.to_string(), new.to_string()));
        }
    }
    for next_drawer in &next.custom_drawers {
        let Some(previous_drawer) = previous
            .custom_drawers
            .iter()
            .find(|drawer| drawer.id == next_drawer.id)
        else {
            continue;
        };
        let old = previous_drawer.name.trim();
        let new = next_drawer.name.trim();
        if !old.is_empty() && !new.is_empty() && old != new {
            pairs.push((old.to_string(), new.to_string()));
        }
    }
    pairs
}

fn rename_in_root(root: &Path, pairs: &[(String, String)]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut planned = Vec::new();
    for (old, new) in pairs {
        if old == new {
            continue;
        }
        let src = root.join(old);
        if !src.is_dir() {
            continue;
        }
        planned.push((src, root.join(new), new.clone()));
    }
    if planned.is_empty() {
        return Ok(Vec::new());
    }
    for (_, dest, new_name) in &planned {
        let dest_is_moving = planned.iter().any(|(src, _, _)| same_path(src, dest));
        if dest.exists() && !dest_is_moving {
            return Err(format!("{new_name} already exists in {}.", root.display()));
        }
    }
    let mut parked = Vec::new();
    for (index, (src, _, _)) in planned.iter().enumerate() {
        let temporary = root.join(format!(".desk-rename-{index}"));
        if temporary.exists() {
            restore_parked(&parked);
            return Err(format!("Couldn't rename a drawer inside {}.", root.display()));
        }
        if let Err(err) = fs::rename(src, &temporary) {
            restore_parked(&parked);
            return Err(format!("Couldn't rename a drawer. {err}"));
        }
        parked.push((temporary, src.clone()));
    }
    let mut finished = Vec::new();
    for (index, (_, dest, new_name)) in planned.iter().enumerate() {
        if let Err(err) = fs::rename(&parked[index].0, dest) {
            for (current, original) in finished.iter().rev() {
                let _ = fs::rename(current, original);
            }
            for (temporary, original) in parked.iter().skip(index) {
                if temporary.exists() {
                    let _ = fs::rename(temporary, original);
                }
            }
            return Err(format!("Couldn't rename a drawer to {new_name}. {err}"));
        }
        finished.push((dest.clone(), parked[index].1.clone()));
    }
    Ok(finished)
}

fn restore_parked(parked: &[(PathBuf, PathBuf)]) {
    for (temporary, original) in parked.iter().rev() {
        if temporary.exists() {
            let _ = fs::rename(temporary, original);
        }
    }
}

pub fn library_contains_watch(config: &AppConfig) -> bool {
    let library = Path::new(&config.library_root);
    config.watch_folders.iter().any(|folder| {
        let folder = folder.trim();
        !folder.is_empty() && path_within(library, Path::new(folder))
    })
}

pub fn load(path: &Path) -> Result<AppConfig, String> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let data = fs::read(path).map_err(|err| err.to_string())?;
    match serde_json::from_slice::<AppConfig>(&data) {
        Ok(mut config) => {
            let before = config.clone();
            settle_layout(&mut config);
            if config != before {
                let _ = apply_folder_renames(&before, &config);
                let _ = save(path, &config);
            }
            ensure_others(&config);
            ensure_custom(&config);
            Ok(config)
        }
        Err(err) => {
            let broken = path.with_extension("broken.json");
            let _ = fs::rename(path, broken);
            Err(format!(
                "Settings could not be read, so Orset is using a fresh desk. {err}"
            ))
        }
    }
}

pub fn ensure_others(config: &AppConfig) {
    if !config.categories.other.enabled {
        return;
    }
    let name = config.categories.other.subpath.trim();
    if name.is_empty() {
        return;
    }
    for folder in &config.watch_folders {
        let root = Path::new(folder.trim());
        if !root.is_dir() {
            continue;
        }
        let dest = root.join(name);
        for legacy in ["Other", "other", "others", "Others"] {
            if legacy.eq_ignore_ascii_case(name) {
                continue;
            }
            let legacy_path = root.join(legacy);
            if legacy_path.is_dir() && !dest.exists() {
                let _ = fs::rename(&legacy_path, &dest);
            }
        }
        let _ = fs::create_dir_all(&dest);
    }
}

pub fn ensure_custom(config: &AppConfig) {
    for drawer in &config.custom_drawers {
        if !drawer.enabled {
            continue;
        }
        let name = drawer.name.trim();
        if !single_folder_name(name) || is_unzip_name(name) {
            continue;
        }
        for folder in &config.watch_folders {
            let root = Path::new(folder.trim());
            if root.is_dir() {
                let _ = fs::create_dir_all(root.join(name));
            }
        }
    }
}

pub fn save(path: &Path, config: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let data = serde_json::to_vec_pretty(config).map_err(|err| err.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, data).map_err(|err| err.to_string())?;
    fs::rename(&temporary, path).map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(test)]
pub fn config_for(watch: &Path, library: &Path) -> AppConfig {
    let mut config = AppConfig::default();
    config.watch_folders = vec![watch.to_string_lossy().to_string()];
    config.library_root = library.to_string_lossy().to_string();
    config.setup_complete = true;
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_gains_empty_custom_drawers() {
        let json = r#"{
            "watchFolders": ["C:\\Downloads"],
            "libraryRoot": "C:\\Downloads",
            "categories": {
                "code": {"enabled": true, "subpath": "Code"},
                "images": {"enabled": true, "subpath": "Images"},
                "documents": {"enabled": true, "subpath": "Documents"},
                "installers": {"enabled": true, "subpath": "exe"},
                "video": {"enabled": true, "subpath": "Video"},
                "audio": {"enabled": true, "subpath": "Audio"},
                "archives": {"enabled": true, "subpath": "archive"},
                "other": {"enabled": true, "subpath": "others"}
            },
            "unzipCodeProjects": true,
            "unzipAllArchives": false,
            "settleSeconds": 5,
            "watchEnabled": false,
            "setupComplete": true,
            "launchAtLogin": false
        }"#;
        let config: AppConfig = serde_json::from_str(json).unwrap();
        assert!(config.custom_drawers.is_empty());
        assert!(config.categories.images.rules.is_empty());
    }

    #[test]
    fn rejects_a_repeated_prefix() {
        let mut config = AppConfig::default();
        config.custom_drawers.push(CustomDrawer {
            id: "invoices".into(),
            name: "Invoices".into(),
            enabled: true,
            rules: vec![NameRule {
                id: "r1".into(),
                kind: NameMatch::Prefix,
                value: "invoice".into(),
            }],
        });
        config.categories.documents.rules.push(NameRule {
            id: "r2".into(),
            kind: NameMatch::Prefix,
            value: "invoice".into(),
        });
        assert!(validate(&config).unwrap_err().contains("already used"));
    }

    #[test]
    fn rename_moves_the_folder() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("desk-keeper-rename-{nanos}"));
        fs::create_dir_all(root.join("6. Images")).unwrap();
        fs::write(root.join("6. Images").join("a.png"), b"x").unwrap();
        let mut previous = config_for(&root, &root);
        previous.categories.images.subpath = "6. Images".into();
        let mut next = previous.clone();
        next.categories.images.subpath = "6. Pictures".into();
        apply_folder_renames(&previous, &next).unwrap();
        assert!(root.join("6. Pictures").join("a.png").is_file());
        assert!(!root.join("6. Images").exists());
        previous.categories.images.subpath = "6. Pictures".into();
        next.categories.images.subpath = "6. Images".into();
        apply_folder_renames(&previous, &next).unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
