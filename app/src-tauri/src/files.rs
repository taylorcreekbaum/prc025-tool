//! File access for the desktop shell, free of anything Tauri so that it can
//! be tested on its own.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Read a text file. A UTF-8 byte order mark at the start (as written by
/// "UTF-8 with BOM" in Windows editors) is not part of the text.
pub fn read_text(path: &str) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    })
}

/// True when something exists at the path.
pub fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

/// Write a file so that it is either the old content or the new content,
/// never a part of the new: the bytes go to a temporary file in the same
/// folder, which then takes the place of the target in one step. A crash, a
/// full disk or a pulled network drive in the middle leaves the previous
/// file as it was.
///
/// Where a temporary file cannot be made beside the target (a folder that
/// allows changing the file but not adding files), the file is written in
/// place.
pub fn write_atomic(path: &str, contents: &[u8]) -> Result<(), String> {
    let describe = |e: std::io::Error| format!("{path}: {e}");
    // Write through a link to the file it points at, as a plain write would.
    let target: PathBuf = fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let folder = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temporary = folder.join(format!(".{name}.{}.{stamp}.tmp", std::process::id()));

    let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
        Ok(file) => file,
        // No temporary file beside the target: write in place.
        Err(_) => return fs::write(&target, contents).map_err(describe),
    };
    let written = file
        .write_all(contents)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            // The new file keeps the permissions of the one it replaces.
            match fs::metadata(&target) {
                Ok(existing) => fs::set_permissions(&temporary, existing.permissions()),
                Err(_) => Ok(()),
            }
        });
    drop(file);
    if let Err(e) = written {
        let _ = fs::remove_file(&temporary);
        return Err(describe(e));
    }
    if let Err(rename_error) = fs::rename(&temporary, &target) {
        // The target cannot be replaced (held open by another program, for
        // example). Try to write into it; report the first error if that
        // fails too.
        let _ = fs::remove_file(&temporary);
        return fs::write(&target, contents).map_err(|_| describe(rename_error));
    }
    Ok(())
}

/// Decode the base64 text a binary file arrives as.
pub fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|e| format!("the file contents could not be decoded: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("prc025-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn entries(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn reads_text_without_a_byte_order_mark() {
        let folder = scratch("bom");
        let with = folder.join("with.json");
        let without = folder.join("without.json");
        fs::write(&with, b"\xEF\xBB\xBF{\"a\":1}").unwrap();
        fs::write(&without, b"{\"a\":1}").unwrap();
        assert_eq!(read_text(with.to_str().unwrap()).unwrap(), "{\"a\":1}");
        assert_eq!(read_text(without.to_str().unwrap()).unwrap(), "{\"a\":1}");
        // Only at the very start.
        let inside = folder.join("inside.json");
        fs::write(&inside, "a\u{feff}b").unwrap();
        assert_eq!(read_text(inside.to_str().unwrap()).unwrap(), "a\u{feff}b");
        let missing = read_text(folder.join("missing.json").to_str().unwrap()).unwrap_err();
        assert!(missing.contains("missing.json"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn writes_new_files_and_replaces_existing_ones_leaving_nothing_behind() {
        let folder = scratch("write");
        let target = folder.join("plant.prc025.json");
        let path = target.to_str().unwrap();
        assert!(!exists(path));
        write_atomic(path, b"first").unwrap();
        assert!(exists(path));
        assert_eq!(fs::read(&target).unwrap(), b"first");
        write_atomic(path, b"second, longer than the first").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second, longer than the first");
        write_atomic(path, b"").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"");
        assert_eq!(entries(&folder), vec!["plant.prc025.json".to_string()]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn reports_the_path_when_the_folder_does_not_exist() {
        let folder = scratch("missing");
        let target = folder.join("nowhere").join("plant.prc025.json");
        let error = write_atomic(target.to_str().unwrap(), b"x").unwrap_err();
        assert!(error.contains("plant.prc025.json"), "{error}");
        fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions_and_writes_through_links() {
        use std::os::unix::fs::PermissionsExt;
        let folder = scratch("links");
        let real = folder.join("real.json");
        let link = folder.join("link.json");
        fs::write(&real, b"old").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_atomic(link.to_str().unwrap(), b"new").unwrap();
        assert_eq!(fs::read(&real).unwrap(), b"new");
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o640);
        fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn writes_in_place_where_no_file_can_be_added_to_the_folder() {
        use std::os::unix::fs::PermissionsExt;
        let folder = scratch("readonly");
        let target = folder.join("plant.json");
        fs::write(&target, b"old").unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        let outcome = write_atomic(target.to_str().unwrap(), b"new");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        // (Running as root, the temporary file can be made anyway; either way the file is written.)
        outcome.unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(entries(&folder), vec!["plant.json".to_string()]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn decodes_base64() {
        assert_eq!(decode_base64("JVBERg==").unwrap(), b"%PDF");
        assert_eq!(decode_base64("").unwrap(), b"");
        assert!(decode_base64("not base64!").is_err());
    }
}
