use crate::config;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Must stay stable; Windows remembers this as the toast sender.
pub const AUMID: &str = "orset.app";

pub fn register() {
    #[cfg(windows)]
    {
        let _ = Command::new("reg")
            .args([
                "delete",
                r"HKCU\Software\Classes\AppUserModelId\com.deskkeeper.app",
                "/f",
            ])
            .output();
        let key = format!(r"HKCU\Software\Classes\AppUserModelId\{AUMID}");
        let _ = Command::new("reg")
            .args([
                "add",
                &key,
                "/v",
                "DisplayName",
                "/t",
                "REG_SZ",
                "/d",
                "orset.app",
                "/f",
            ])
            .output();
        if let Some(icon) = ensure_icon() {
            let _ = Command::new("reg")
                .args([
                    "add",
                    &key,
                    "/v",
                    "IconUri",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &icon,
                    "/f",
                ])
                .output();
        }
    }
}

pub fn icon_path() -> Option<PathBuf> {
    ensure_icon().map(PathBuf::from)
}

fn ensure_icon() -> Option<String> {
    let dir = config::data_dir();
    let path = dir.join("toast-icon.ico");
    if !path.exists() {
        fs::create_dir_all(&dir).ok()?;
        fs::write(&path, include_bytes!("../icons/icon.ico")).ok()?;
    }
    Some(path.to_string_lossy().to_string())
}
