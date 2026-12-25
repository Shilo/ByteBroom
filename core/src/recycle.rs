//! Moves files and folders to the Recycle Bin, and lists what is in there. Never deletes anything for good,
//! not even when that is all Windows would offer. Only `clean` does, and only what a person chose.

pub mod held;
mod room;
mod shell;
#[cfg(test)]
pub(crate) mod tests;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::walk::drives;

// Windows has it, but the library to link with does not name it.
#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    fn SHUpdateRecycleBinIcon();
}

pub(crate) use shell::text as text_of;

/// Why something is still where it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMoved {
    /// Older things would have to leave the bin for it.
    Full,
    /// It does not even fit in an empty bin.
    TooBig,
    InUse,
    /// The bin of this drive is turned off, or there is none that ByteBroom can be sure of.
    NoBin,
    Failed,
}

/// Tests use a bin of their own, so that they leave the real one alone.
pub trait Bin: Sync {
    /// Whether something of this size fits in the bin of the drive that `path` is on.
    fn check_room(&self, path: &Path, bytes: u64) -> Result<(), NotMoved>;

    /// Moves one file, or one folder with everything in it. `bytes` is its size.
    fn take(&self, path: &Path, bytes: u64) -> Result<(), NotMoved>;
}

/// The one Windows has on every drive.
pub struct RecycleBin;

impl Bin for RecycleBin {
    fn check_room(&self, path: &Path, bytes: u64) -> Result<(), NotMoved> {
        let path = ordinary_path(path).ok_or(NotMoved::Failed)?;
        room::check(&path, bytes)
    }

    fn take(&self, path: &Path, bytes: u64) -> Result<(), NotMoved> {
        let path = ordinary_path(path).ok_or(NotMoved::Failed)?;
        room::check(&path, bytes)?;
        shell::recycle(&path)
    }
}

/// Makes Windows look whether the bin on the desktop has to show as empty now.
pub fn refresh_icon() {
    // SAFETY: takes nothing and answers nothing.
    unsafe { SHUpdateRecycleBinIcon() };
}

/// The real path of a file or folder, or `None` when Windows could take it for another one.
fn ordinary_path(path: &Path) -> Option<PathBuf> {
    // Not for a link: it would be resolved to its target, and the target would be moved.
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_dir() && !meta.is_file() {
        return None;
    }
    let real = drives::real_path(path)?;
    // The shell drops dots and spaces at the end of a name, so "work." would mean "work".
    let ordinary = real.components().all(|part| {
        let name = part.as_os_str().as_encoded_bytes();
        !name.ends_with(b".") && !name.ends_with(b" ")
    });
    ordinary.then_some(real)
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}
