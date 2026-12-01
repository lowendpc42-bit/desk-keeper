use crate::paths::{path_within, same_path};
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategorySetting {
    pub enabled: bool,
    pub subpath: String,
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
            code: drawer(true, "Code"),
            images: drawer(true, "Images"),
            documents: drawer(true, "Documents"),
            installers: drawer(true, "exe"),
            video: drawer(true, "Video"),
            audio: drawer(true, "Audio"),
            archives: drawer(true, "archive"),
            other: drawer(true, "others"),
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
}

fn drawer(enabled: bool, subpath: &str) -> CategorySetting {
    CategorySetting {
        enabled,
        subpath: subpath.to_string(),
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

pub const UNZIP_FOLDER: &str = "unzip";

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
    if name.eq_ignore_ascii_case(UNZIP_FOLDER) {
        return true;
    }
    Category::all().iter().any(|category| {
        config
            .categories
            .get(*category)
            .subpath
            .trim()
            .eq_ignore_ascii_case(name)
    })
}

fn settle_layout(config: &mut AppConfig) {
    if config.categories.archives.subpath == "Archives" {
        config.categories.archives.subpath = "archive".into();
        config.categories.archives.enabled = true;
    }
    if config.categories.installers.subpath == "Installers" {
        config.categories.installers.subpath = "exe".into();
        config.categories.installers.enabled = true;
    }
    let other_name = config.categories.other.subpath.trim().to_string();
    if other_name.eq_ignore_ascii_case("other") {
        config.categories.other.subpath = "others".into();
        config.categories.other.enabled = true;
    }
    if let Some(folder) = config
        .watch_folders
        .iter()
        .find(|folder| !folder.trim().is_empty())
    {
        config.library_root = folder.trim().to_string();
    }
}

pub fn data_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("DeskKeeper")
}

pub fn validate(config: &AppConfig) -> Result<(), String> {
    if config.watch_folders.iter().all(|folder| folder.trim().is_empty()) {
        return Err("Choose a folder to watch.".into());
    }
    if config.settle_seconds == 0 || config.settle_seconds > 300 {
        return Err("Settle time has to be between 1 and 300 seconds.".into());
    }
    for category in Category::all() {
        let subpath = config.categories.get(category).subpath.trim();
        let path = Path::new(subpath);
        if subpath.is_empty()
            || path.is_absolute()
            || subpath.contains("..")
            || subpath.contains('/')
            || subpath.contains('\\')
        {
            return Err(format!(
                "{} needs a single folder name inside the watched folder.",
                category.label()
            ));
        }
    }
    let mut names = Vec::new();
    for category in Category::all() {
        let name = config.categories.get(category).subpath.trim().to_lowercase();
        if name == UNZIP_FOLDER {
            return Err("unzip is reserved for unpacked zip and rar files.".into());
        }
        if names.contains(&name) {
            return Err("Each folder needs its own name.".into());
        }
        names.push(name);
    }
    Ok(())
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
                let _ = save(path, &config);
            }
            ensure_others(&config);
            Ok(config)
        }
        Err(err) => {
            let broken = path.with_extension("broken.json");
            let _ = fs::rename(path, broken);
            Err(format!(
                "Settings could not be read, so Desk Keeper is using a fresh desk. {err}"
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
        for legacy in ["Other", "other"] {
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
