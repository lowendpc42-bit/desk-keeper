use std::path::{Component, Path};

pub fn normalize(path: &Path) -> String {
    let mut out = String::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                out.push_str(&prefix.as_os_str().to_string_lossy());
            }
            Component::RootDir => {
                if !out.ends_with('\\') {
                    out.push('\\');
                }
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(index) = out.rfind('\\') {
                    out.truncate(index);
                }
            }
            Component::Normal(part) => {
                if !out.is_empty() && !out.ends_with('\\') {
                    out.push('\\');
                }
                out.push_str(&part.to_string_lossy());
            }
        }
    }
    while out.ends_with('\\') && out.len() > 3 {
        out.pop();
    }
    out.to_lowercase()
}

pub fn same_path(left: &Path, right: &Path) -> bool {
    normalize(left) == normalize(right)
}

pub fn path_within(path: &Path, root: &Path) -> bool {
    let path = normalize(path);
    let root = normalize(root);
    if root.is_empty() {
        return false;
    }
    path == root || path.starts_with(&(root + "\\"))
}
