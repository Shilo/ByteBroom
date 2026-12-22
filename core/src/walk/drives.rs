//! Asks Windows about drives.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::model::Drive;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(
        folder: *const u16,
        free_to_caller: *mut u64,
        total: *mut u64,
        free: *mut u64,
    ) -> i32;
}

/// Whether a drive letter stands for a folder on another computer. Does not ask that computer.
pub fn is_network(letter: char) -> bool {
    const DRIVE_REMOTE: u32 = 4;
    let root = wide(format!("{letter}:\\").as_ref());
    // SAFETY: the text ends with a zero and outlives the call.
    unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
}

/// The roots of all built-in drives, such as `C:\`.
pub fn fixed() -> Vec<PathBuf> {
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: takes no arguments and returns one bit per drive letter.
    let present = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|letter| present & (1 << letter) != 0)
        .map(|letter| format!("{}:\\", char::from(b'A' + letter)))
        // SAFETY: the text ends with a zero and outlives the call.
        .filter(|root| unsafe { GetDriveTypeW(wide(root.as_ref()).as_ptr()) } == DRIVE_FIXED)
        .map(PathBuf::from)
        // `subst` shows a folder as a drive. Its files are found under their real drive.
        .filter(|root| real_path(root).is_none_or(|real| real == *root))
        .collect()
}

/// Drives whose free space Windows does not tell are left out.
pub fn free_space() -> Vec<Drive> {
    fixed()
        .iter()
        .filter_map(|root| {
            let mut free = 0;
            let mut ignored = [0; 2];
            let [total, all_free] = &mut ignored;
            // SAFETY: the text ends with a zero, and all pointers outlive the call.
            let ok = unsafe {
                GetDiskFreeSpaceExW(wide(root.as_ref()).as_ptr(), &mut free, total, all_free)
            };
            (ok != 0).then(|| Drive {
                name: root.to_string_lossy().trim_end_matches('\\').to_owned(),
                free,
            })
        })
        .collect()
}

/// The path with links, short names, and letter case resolved, in the everyday `C:\` form.
pub fn real_path(path: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(path).ok()?;
    let short = real
        .to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"))
        .filter(|text| text.as_bytes().get(1) == Some(&b':'))
        .map(PathBuf::from);
    Some(short.unwrap_or(real))
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_drive_windows_runs_from() {
        let drives = free_space();
        assert!(drives.iter().any(|drive| drive.free > 0));
        assert_eq!(drives.len(), fixed().len());
    }
}
