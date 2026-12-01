use crate::journal::FileMark;
use crate::paths::{path_within, same_path};
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use tar::Archive;
use zip::ZipArchive;

pub const MAX_ENTRIES: usize = 20_000;
pub const MAX_UNCOMPRESSED: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackKind {
    Zip,
    Tar,
    TarGz,
    Rar,
    Opaque,
}

#[derive(Debug, Clone)]
pub struct Listing {
    pub names: Vec<String>,
    pub uncompressed: u64,
    pub too_big: bool,
    pub encrypted: bool,
}

pub fn pack_kind(file_name: &str) -> Option<PackKind> {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some(PackKind::TarGz)
    } else if lower.ends_with(".tar") {
        Some(PackKind::Tar)
    } else if lower.ends_with(".zip") {
        Some(PackKind::Zip)
    } else if lower.ends_with(".rar") {
        Some(PackKind::Rar)
    } else if lower.ends_with(".7z") {
        Some(PackKind::Opaque)
    } else {
        None
    }
}

pub fn project_name(file_name: &str) -> String {
    let lower = file_name.to_lowercase();
    let stem = if lower.ends_with(".tar.gz") {
        &file_name[..file_name.len() - ".tar.gz".len()]
    } else if lower.ends_with(".tgz") {
        &file_name[..file_name.len() - ".tgz".len()]
    } else if let Some(dot) = file_name.rfind('.') {
        if dot > 0 {
            &file_name[..dot]
        } else {
            file_name
        }
    } else {
        file_name
    };
    let lower_stem = stem.to_lowercase();
    let trimmed = if lower_stem.ends_with("-main") && stem.len() > "-main".len() {
        &stem[..stem.len() - "-main".len()]
    } else if lower_stem.ends_with("-master") && stem.len() > "-master".len() {
        &stem[..stem.len() - "-master".len()]
    } else {
        stem
    };
    let cleaned: String = trimmed
        .chars()
        .map(|ch| match ch {
            '\\' | '/' | ':' => '-',
            _ => ch,
        })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "project".to_string()
    } else {
        cleaned.to_string()
    }
}

pub fn is_github_archive(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    for extension in [".tar.gz", ".tgz", ".zip", ".tar"] {
        if let Some(stem) = lower.strip_suffix(extension) {
            return stem.ends_with("-main") || stem.ends_with("-master");
        }
    }
    false
}

pub fn marker_name(entries: &[String]) -> Option<String> {
    for entry in entries {
        let file_name = entry
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(entry);
        if is_marker(file_name) {
            return Some(file_name.to_string());
        }
    }
    None
}

fn is_marker(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    matches!(
        lower.as_str(),
        "package.json"
            | "cargo.toml"
            | "go.mod"
            | "pyproject.toml"
            | "requirements.txt"
            | "composer.json"
            | "pom.xml"
            | "build.gradle"
            | "cmakelists.txt"
            | "makefile"
            | "gemfile"
            | "pubspec.yaml"
    ) || lower.ends_with(".csproj")
        || lower.ends_with(".sln")
}

pub fn inspect(path: &Path, kind: PackKind) -> Result<Listing, String> {
    match kind {
        PackKind::Zip => inspect_zip(path),
        PackKind::TarGz => inspect_tar(path, true),
        PackKind::Tar => inspect_tar(path, false),
        PackKind::Rar => inspect_rar(path),
        PackKind::Opaque => Err("This archive is left packed.".into()),
    }
}

pub fn extract(path: &Path, dest: &Path, kind: PackKind) -> Result<Vec<FileMark>, String> {
    match kind {
        PackKind::Zip => extract_zip(path, dest),
        PackKind::TarGz => extract_tar(path, dest, true),
        PackKind::Tar => extract_tar(path, dest, false),
        PackKind::Rar => extract_rar(path, dest),
        PackKind::Opaque => Err("This archive can't be unpacked.".into()),
    }
}

pub fn safe_relative(name: &str) -> Result<PathBuf, String> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.contains(':') {
        return Err("Refused a zip-slip path".into());
    }
    let mut relative = PathBuf::new();
    for part in name.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains('\0') {
            return Err("Refused a zip-slip path".into());
        }
        relative.push(part);
    }
    Ok(relative)
}

fn inspect_zip(path: &Path) -> Result<Listing, String> {
    let file = File::open(path).map_err(|err| err.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|err| format!("Couldn't read the archive. {err}"))?;
    let mut listing = Listing {
        names: Vec::new(),
        uncompressed: 0,
        too_big: false,
        encrypted: false,
    };
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|err| format!("Couldn't read the archive. {err}"))?;
        let name = entry.name().to_string();
        safe_relative(&name)?;
        if entry.encrypted() {
            listing.encrypted = true;
        }
        listing.uncompressed = listing.uncompressed.saturating_add(entry.size());
        listing.names.push(name);
        if listing.names.len() > MAX_ENTRIES || listing.uncompressed > MAX_UNCOMPRESSED {
            listing.too_big = true;
            break;
        }
    }
    Ok(listing)
}

fn inspect_tar(path: &Path, gzip: bool) -> Result<Listing, String> {
    let file = File::open(path).map_err(|err| err.to_string())?;
    if gzip {
        read_tar(Archive::new(GzDecoder::new(file)))
    } else {
        read_tar(Archive::new(file))
    }
}

fn read_tar<R: Read>(mut archive: Archive<R>) -> Result<Listing, String> {
    let mut listing = Listing {
        names: Vec::new(),
        uncompressed: 0,
        too_big: false,
        encrypted: false,
    };
    let entries = archive
        .entries()
        .map_err(|err| format!("Couldn't read the archive. {err}"))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("Couldn't read the archive. {err}"))?;
        let name = entry
            .path()
            .map_err(|err| format!("Couldn't read the archive. {err}"))?
            .to_string_lossy()
            .to_string();
        safe_relative(&name)?;
        listing.uncompressed = listing.uncompressed.saturating_add(entry.size());
        listing.names.push(name);
        if listing.names.len() > MAX_ENTRIES || listing.uncompressed > MAX_UNCOMPRESSED {
            listing.too_big = true;
            break;
        }
    }
    Ok(listing)
}

fn inspect_rar(path: &Path) -> Result<Listing, String> {
    let archive = unrar::Archive::new(path)
        .open_for_listing()
        .map_err(|err| format!("Couldn't read the archive. {err}"))?;
    let mut listing = Listing {
        names: Vec::new(),
        uncompressed: 0,
        too_big: false,
        encrypted: false,
    };
    for entry in archive {
        let entry = entry.map_err(|err| format!("Couldn't read the archive. {err}"))?;
        let name = entry.filename.to_string_lossy().replace('\\', "/");
        safe_relative(&name)?;
        if entry.is_encrypted() {
            listing.encrypted = true;
        }
        listing.uncompressed = listing.uncompressed.saturating_add(entry.unpacked_size);
        listing.names.push(name);
        if listing.names.len() > MAX_ENTRIES || listing.uncompressed > MAX_UNCOMPRESSED {
            listing.too_big = true;
            break;
        }
    }
    Ok(listing)
}

fn extract_rar(src: &Path, dest: &Path) -> Result<Vec<FileMark>, String> {
    let listing = inspect_rar(src)?;
    refuse_unreadable(&listing)?;
    let wrapper = wrapper_dir(&listing.names);
    if dest.exists() {
        return Err(format!("{} already exists.", dest.display()));
    }
    fs::create_dir_all(dest).map_err(|err| err.to_string())?;
    let result = (|| {
        let mut archive = unrar::Archive::new(src)
            .open_for_processing()
            .map_err(|err| format!("Couldn't read the archive. {err}"))?;
        loop {
            let header = match archive.read_header() {
                Ok(Some(header)) => header,
                Ok(None) => break,
                Err(err) => return Err(format!("Couldn't read the archive. {err}")),
            };
            let raw = header
                .entry()
                .filename
                .to_string_lossy()
                .replace('\\', "/");
            let is_dir = header.entry().is_directory();
            let relative = safe_relative(&raw)?;
            let relative = strip_wrapper(&relative, wrapper.as_deref());
            if relative.as_os_str().is_empty() {
                archive = header
                    .skip()
                    .map_err(|err| format!("Couldn't read the archive. {err}"))?;
                continue;
            }
            let target = dest.join(&relative);
            ensure_inside(dest, &target)?;
            if is_dir {
                fs::create_dir_all(&target).map_err(|err| err.to_string())?;
                archive = header
                    .skip()
                    .map_err(|err| format!("Couldn't read the archive. {err}"))?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|err| err.to_string())?;
            }
            archive = header
                .extract_to(&target)
                .map_err(|err| format!("Couldn't unpack the archive. {err}"))?;
        }
        collect_files(dest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(dest);
    }
    result
}

pub fn extract_zip(src: &Path, dest: &Path) -> Result<Vec<FileMark>, String> {
    let listing = inspect_zip(src)?;
    refuse_unreadable(&listing)?;
    let wrapper = wrapper_dir(&listing.names);
    if dest.exists() {
        return Err(format!("{} already exists.", dest.display()));
    }
    fs::create_dir_all(dest).map_err(|err| err.to_string())?;
    let result = (|| {
        let file = File::open(src).map_err(|err| err.to_string())?;
        let mut archive =
            ZipArchive::new(file).map_err(|err| format!("Couldn't read the archive. {err}"))?;
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|err| format!("Couldn't read the archive. {err}"))?;
            if entry.encrypted() {
                return Err("Password-protected archive".into());
            }
            let raw = entry.name().to_string();
            let is_dir = entry.is_dir() || raw.ends_with('/') || raw.ends_with('\\');
            write_entry(dest, &raw, wrapper.as_deref(), is_dir, &mut entry)?;
        }
        collect_files(dest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(dest);
    }
    result
}

pub fn extract_tar(src: &Path, dest: &Path, gzip: bool) -> Result<Vec<FileMark>, String> {
    let listing = inspect_tar(src, gzip)?;
    refuse_unreadable(&listing)?;
    let wrapper = wrapper_dir(&listing.names);
    if dest.exists() {
        return Err(format!("{} already exists.", dest.display()));
    }
    fs::create_dir_all(dest).map_err(|err| err.to_string())?;
    let result = (|| {
        let file = File::open(src).map_err(|err| err.to_string())?;
        if gzip {
            write_tar(Archive::new(GzDecoder::new(file)), dest, wrapper.as_deref())
        } else {
            write_tar(Archive::new(file), dest, wrapper.as_deref())
        }
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(dest);
    }
    result
}

fn write_tar<R: Read>(
    mut archive: Archive<R>,
    dest: &Path,
    wrapper: Option<&str>,
) -> Result<Vec<FileMark>, String> {
    let entries = archive
        .entries()
        .map_err(|err| format!("Couldn't read the archive. {err}"))?;
    for entry in entries {
        let mut entry = entry.map_err(|err| format!("Couldn't read the archive. {err}"))?;
        let raw = entry
            .path()
            .map_err(|err| format!("Couldn't read the archive. {err}"))?
            .to_string_lossy()
            .to_string();
        let is_dir = entry.header().entry_type().is_dir() || raw.ends_with('/');
        write_entry(dest, &raw, wrapper, is_dir, &mut entry)?;
    }
    collect_files(dest)
}

fn write_entry<R: Read>(
    dest: &Path,
    raw: &str,
    wrapper: Option<&str>,
    is_dir: bool,
    reader: &mut R,
) -> Result<(), String> {
    let relative = safe_relative(raw)?;
    let relative = strip_wrapper(&relative, wrapper);
    if relative.as_os_str().is_empty() {
        return Ok(());
    }
    let target = dest.join(&relative);
    ensure_inside(dest, &target)?;
    if is_dir {
        fs::create_dir_all(&target).map_err(|err| err.to_string())?;
        return Ok(());
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let mut output = File::create(&target).map_err(|err| err.to_string())?;
    io::copy(reader, &mut output).map_err(|err| err.to_string())?;
    Ok(())
}

fn refuse_unreadable(listing: &Listing) -> Result<(), String> {
    if listing.encrypted {
        return Err("Password-protected archive".into());
    }
    if listing.too_big {
        return Err("Archive is too large to unpack.".into());
    }
    Ok(())
}

fn wrapper_dir(names: &[String]) -> Option<String> {
    let mut root: Option<String> = None;
    let mut nested = false;
    for name in names {
        let relative = safe_relative(name).ok()?;
        if relative.as_os_str().is_empty() {
            continue;
        }
        let mut parts = relative.components();
        let first = parts.next()?.as_os_str().to_string_lossy().to_string();
        if parts.next().is_some() || name.ends_with('/') || name.ends_with('\\') {
            nested = true;
        }
        match &root {
            None => root = Some(first),
            Some(existing) if existing == &first => {}
            _ => return None,
        }
    }
    if nested { root } else { None }
}

fn strip_wrapper(relative: &Path, wrapper: Option<&str>) -> PathBuf {
    let Some(wrapper) = wrapper else {
        return relative.to_path_buf();
    };
    let mut parts = relative.components();
    if let Some(std::path::Component::Normal(first)) = parts.next() {
        if first.to_string_lossy() == wrapper {
            return parts.collect();
        }
    }
    relative.to_path_buf()
}

fn ensure_inside(root: &Path, candidate: &Path) -> Result<(), String> {
    if path_within(candidate, root) || same_path(candidate, root) {
        Ok(())
    } else {
        Err("Refused a zip-slip path".into())
    }
}

pub fn collect_files(root: &Path) -> Result<Vec<FileMark>, String> {
    let mut marks = Vec::new();
    walk_files(root, root, &mut marks)?;
    marks.sort_by(|left, right| left.rel.cmp(&right.rel));
    Ok(marks)
}

fn walk_files(root: &Path, dir: &Path, marks: &mut Vec<FileMark>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|err| err.to_string())? {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        let meta = entry.metadata().map_err(|err| err.to_string())?;
        if meta.is_dir() {
            walk_files(root, &path, marks)?;
            continue;
        }
        let relative = path.strip_prefix(root).map_err(|err| err.to_string())?;
        let rel = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/");
        marks.push(FileMark {
            rel,
            len: meta.len(),
            hash: file_hash(&path)?,
        });
    }
    Ok(())
}

#[cfg(test)]
pub fn write_stored_zip(path: &Path, files: &[(&str, &[u8])]) {
    use std::io::Write;
    let mut locals = Vec::new();
    let mut central = Vec::new();
    let mut offset: u32 = 0;
    for (name, data) in files {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        let mut local = Vec::new();
        push_u32(&mut local, 0x0403_4b50);
        push_u16(&mut local, 20);
        push_u16(&mut local, 0);
        push_u16(&mut local, 0);
        push_u16(&mut local, 0);
        push_u16(&mut local, 0);
        push_u32(&mut local, crc);
        push_u32(&mut local, size);
        push_u32(&mut local, size);
        push_u16(&mut local, name_bytes.len() as u16);
        push_u16(&mut local, 0);
        local.extend_from_slice(name_bytes);
        local.extend_from_slice(data);

        let mut header = Vec::new();
        push_u32(&mut header, 0x0201_4b50);
        push_u16(&mut header, 20);
        push_u16(&mut header, 20);
        push_u16(&mut header, 0);
        push_u16(&mut header, 0);
        push_u16(&mut header, 0);
        push_u16(&mut header, 0);
        push_u32(&mut header, crc);
        push_u32(&mut header, size);
        push_u32(&mut header, size);
        push_u16(&mut header, name_bytes.len() as u16);
        push_u16(&mut header, 0);
        push_u16(&mut header, 0);
        push_u16(&mut header, 0);
        push_u16(&mut header, 0);
        push_u32(&mut header, 0);
        push_u32(&mut header, offset);
        header.extend_from_slice(name_bytes);

        offset += local.len() as u32;
        locals.extend_from_slice(&local);
        central.extend_from_slice(&header);
    }
    let mut end = Vec::new();
    push_u32(&mut end, 0x0605_4b50);
    push_u16(&mut end, 0);
    push_u16(&mut end, 0);
    push_u16(&mut end, files.len() as u16);
    push_u16(&mut end, files.len() as u16);
    push_u32(&mut end, central.len() as u32);
    push_u32(&mut end, locals.len() as u32);
    push_u16(&mut end, 0);

    let mut output = File::create(path).unwrap();
    output.write_all(&locals).unwrap();
    output.write_all(&central).unwrap();
    output.write_all(&end).unwrap();
}

#[cfg(test)]
fn push_u16(buffer: &mut Vec<u8>, value: u16) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
fn push_u32(buffer: &mut Vec<u8>, value: u32) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

fn file_hash(path: &Path) -> Result<u32, String> {
    let mut file = File::open(path).map_err(|err| err.to_string())?;
    let mut crc: u32 = 0xFFFF_FFFF;
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).map_err(|err| err.to_string())?;
        if read == 0 {
            break;
        }
        crc = crc32_update(crc, &buffer[..read]);
    }
    Ok(!crc)
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            if crc & 1 == 1 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

#[cfg(test)]
fn crc32(data: &[u8]) -> u32 {
    !crc32_update(0xFFFF_FFFF, data)
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn safe_relative_refuses_parent_segments() {
        let err = safe_relative("../../outside.txt").unwrap_err();
        assert!(err.contains("zip-slip"), "{err}");
    }

    #[test]
    fn extract_refuses_zip_slip_and_writes_nothing_outside() {
        let root = Temp(scratch("slip"));
        let zip_path = root.0.join("bad.zip");
        write_stored_zip(&zip_path, &[("../../outside.txt", b"nope")]);
        let dest = root.0.join("extract");
        let err = extract_zip(&zip_path, &dest).unwrap_err();
        assert!(
            err.to_lowercase().contains("slip") || err.to_lowercase().contains("couldn"),
            "{err}"
        );
        assert!(!dest.exists());
        assert!(!root.0.join("outside.txt").exists());
        assert!(!root.0.parent().unwrap().join("outside.txt").exists());
    }
}
