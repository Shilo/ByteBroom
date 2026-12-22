//! Moves folders to the Recycle Bin. Never deletes anything for good, not even when that is all
//! Windows would offer.

use std::path::Path;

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
    fn has_room(&self, _folder: &Path, _bytes: u64) -> bool {
        false
    }

    fn take(&self, _folder: &Path, _bytes: u64) -> Result<(), NotMoved> {
        Err(NotMoved::Failed)
    }
}
