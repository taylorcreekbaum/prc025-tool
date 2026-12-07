//! File access for the desktop shell, free of anything Tauri so that it can
//! be tested on its own.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Read a text file. A byte order mark at the start is not part of the text:
/// "UTF-8 with BOM" as written by Windows editors, or UTF-16 as written by
/// Windows PowerShell redirection and by "Unicode" in older editors.
pub fn read_text(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    decode_text(&bytes).map_err(|e| format!("{path}: {e}"))
}

/// The text in the bytes of a file: UTF-8 with or without a byte order mark,
/// or UTF-16 (either byte order) with one.
fn decode_text(bytes: &[u8]) -> Result<String, String> {
    fn utf16(rest: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, String> {
        let bad = || "the file is not valid UTF-16 text".to_string();
        if rest.len() % 2 != 0 {
            return Err(bad());
        }
        let units: Vec<u16> = rest.chunks_exact(2).map(|pair| unit([pair[0], pair[1]])).collect();
        String::from_utf16(&units).map_err(|_| bad())
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, u16::from_be_bytes);
    }
    let rest = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8(rest.to_vec()).map_err(|_| "the file is not text in UTF-8 or UTF-16".to_string())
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
    fn reads_utf16_text_with_a_byte_order_mark() {
        let folder = scratch("utf16");
        let text = "{\"name\":\"Sm\u{f8}la \u{1F50C}\"}";
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut little = vec![0xFF, 0xFE];
        little.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        let mut big = vec![0xFE, 0xFF];
        big.extend(units.iter().flat_map(|unit| unit.to_be_bytes()));
        let le = folder.join("le.json");
        let be = folder.join("be.json");
        fs::write(&le, &little).unwrap();
        fs::write(&be, &big).unwrap();
        assert_eq!(read_text(le.to_str().unwrap()).unwrap(), text);
        assert_eq!(read_text(be.to_str().unwrap()).unwrap(), text);

        // Half a character at the end, or bytes that are no text at all: an error that names the file.
        let cut = folder.join("cut.json");
        fs::write(&cut, &little[..little.len() - 1]).unwrap();
        let error = read_text(cut.to_str().unwrap()).unwrap_err();
        assert!(error.contains("cut.json") && error.contains("UTF-16"), "{error}");
        let binary = folder.join("binary.json");
        fs::write(&binary, [0x7B, 0xC3, 0x28, 0x7D]).unwrap();
        let error = read_text(binary.to_str().unwrap()).unwrap_err();
        assert!(error.contains("binary.json") && error.contains("UTF-8"), "{error}");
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
