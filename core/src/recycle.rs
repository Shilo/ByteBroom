//! Moves folders to the Recycle Bin. Never deletes anything for good, not even when that is all
//! Windows would offer.

mod room;
mod shell;
#[cfg(test)]
pub(crate) mod tests;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::walk::drives;

/// Why a folder is still where it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMoved {
    /// It does not fit, or older things would have to leave the bin for it.
    Full,
    InUse,
    Failed,
}

/// Tests use a bin of their own, so that they leave the real one alone.
pub trait Bin: Sync {
    /// Whether a folder of this size fits in the bin of the drive that `folder` is on.
    fn has_room(&self, folder: &Path, bytes: u64) -> bool;

    /// Moves one folder with everything in it. `bytes` is its size.
    fn take(&self, folder: &Path, bytes: u64) -> Result<(), NotMoved>;
}

/// The one Windows has on every drive.
pub struct RecycleBin;

impl Bin for RecycleBin {
    fn has_room(&self, folder: &Path, bytes: u64) -> bool {
        ordinary_path(folder).is_some_and(|folder| room::check(&folder, bytes).is_ok())
    }

    fn take(&self, folder: &Path, bytes: u64) -> Result<(), NotMoved> {
        let folder = ordinary_path(folder).ok_or(NotMoved::Failed)?;
        room::check(&folder, bytes)?;
        shell::recycle(&folder)
    }
}

/// The real path of a folder, or `None` when Windows could take it for another one.
fn ordinary_path(folder: &Path) -> Option<PathBuf> {
    // Not for a link: it would be resolved to its target, and the target would be moved.
    if !std::fs::symlink_metadata(folder).ok()?.is_dir() {
        return None;
    }
    let real = drives::real_path(folder)?;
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
