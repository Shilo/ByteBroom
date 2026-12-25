//! Asks Windows about drives.

use std::ffi::{OsStr, c_void};
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use crate::model::Drive;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetDevicePowerState(device: *mut c_void, is_on: *mut i32) -> i32;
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
    letters().filter(|root| is_own(root)).collect()
}

fn letters() -> impl Iterator<Item = PathBuf> {
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: takes no arguments and returns one bit per drive letter.
    let present = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(move |letter| present & (1 << letter) != 0)
        .map(|letter| format!("{}:\\", char::from(b'A' + letter)))
        // SAFETY: the text ends with a zero and outlives the call.
        .filter(|root| unsafe { GetDriveTypeW(wide(root.as_ref()).as_ptr()) } == DRIVE_FIXED)
        .map(PathBuf::from)
}

/// `subst` shows a folder as a drive. Its files are found under their real drive.
fn is_own(root: &Path) -> bool {
    real_path(root).is_none_or(|real| real == root)
}

/// Drives whose free space Windows does not tell are left out.
pub fn free_space() -> Vec<Drive> {
    fixed().iter().filter_map(|root| space(root)).collect()
}

fn space(root: &Path) -> Option<Drive> {
    let (mut free, mut total, mut all_free) = (0, 0, 0);
    let path = wide(root.as_ref());
    // SAFETY: the text ends with a zero, and all pointers outlive the call.
    let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, &mut all_free) };
    (ok != 0).then(|| Drive {
        name: name(root),
        free,
        total,
    })
}

fn name(root: &Path) -> String {
    root.to_string_lossy().trim_end_matches('\\').to_owned()
}

/// Asks for the free space again and again.
#[derive(Default)]
pub struct Live {
    last: Vec<Drive>,
}

impl Live {
    /// A disk that sleeps keeps its last answer, because the question could wake it up.
    pub fn now(&mut self) -> Vec<Drive> {
        let ask = |root: PathBuf| {
            let known = self.last.iter().find(|drive| drive.name == name(&root));
            match known {
                Some(known) if !is_awake(&root) => Some(known.clone()),
                _ => is_own(&root).then(|| space(&root))?,
            }
        };
        self.last = letters().filter_map(ask).collect();
        self.last.clone()
    }
}

/// Also when Windows does not tell.
fn is_awake(root: &Path) -> bool {
    const SHARE_ALL: u32 = 7;
    // Asks for no right to read, so that opening the drive wakes nothing either.
    let drive = File::options()
        .access_mode(0)
        .share_mode(SHARE_ALL)
        .open(format!(r"\\.\{}", name(root)));
    let Ok(drive) = drive else {
        return true;
    };
    let mut is_on = 1;
    // SAFETY: the drive is open, and the number outlives the call.
    let ok = unsafe { GetDevicePowerState(drive.as_raw_handle(), &mut is_on) };
    ok == 0 || is_on != 0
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
        assert!(drives.iter().all(|drive| drive.free <= drive.total));
    }

    #[test]
    fn follows_the_drives_without_waking_one_up() {
        let mut live = Live::default();
        let names = |drives: Vec<Drive>| drives.into_iter().map(|drive| drive.name);
        assert!(names(live.now()).eq(names(free_space())));
        // An old answer is asked again as long as the disk runs, and Windows runs from this one.
        let windows = std::env::var("SystemDrive").unwrap();
        assert!(is_awake(format!("{windows}\\").as_ref()));
        for drive in &mut live.last {
            drive.free = 1;
        }
        let now = live.now();
        assert!(
            now.iter()
                .any(|drive| drive.name == windows && drive.free > 1)
        );
    }
}
