//! Deletes a folder for good. Never follows a link.

use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Result};
use std::os::windows::fs::{FileTypeExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use super::set_aside::{long, patiently};
use crate::walk::Size;
use crate::walk::packages::is_proof;

#[derive(Debug, PartialEq, Eq)]
pub struct Deleted {
    /// Bytes that are really gone.
    pub bytes: u64,
    pub all: bool,
}

/// Goes on after a file that cannot be deleted. What is left still counts as packages.
pub fn delete(folder: &Path) -> Deleted {
    let mut gone = Size::default();
    let all = empty_and_remove(&long(folder), &mut gone);
    Deleted {
        bytes: gone.bytes,
        all,
    }
}

fn empty_and_remove(folder: &Path, gone: &mut Size) -> bool {
    let Ok(held) = hold(folder) else {
        return false;
    };
    let Ok(mut entries) = entries(folder) else {
        return false;
    };
    let proof = |path: &Path| path.file_name().map_or(0, is_proof);
    entries.sort_by_key(|(path, meta)| (!meta.is_dir(), proof(path)));
    let mut all = true;
    for (path, meta) in entries {
        if meta.is_dir() {
            all &= empty_and_remove(&path, gone);
        } else if all || proof(&path) == 0 {
            all &= remove_entry(&path, &meta, gone);
        }
    }
    drop(held);
    all && patiently(|| remove_folder(folder)).is_ok()
}

/// While this is open, nobody can put a link in the folder's place.
fn hold(folder: &Path) -> Result<File> {
    const SHARE_READ_WRITE: u32 = 3;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let held = File::options()
        .read(true)
        .share_mode(SHARE_READ_WRITE)
        .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
        .open(folder)?;
    if held.metadata()?.is_dir() {
        Ok(held)
    } else {
        Err(ErrorKind::NotADirectory.into())
    }
}

fn entries(folder: &Path) -> Result<Vec<(PathBuf, Metadata)>> {
    fs::read_dir(folder)?
        .map(|entry| entry.and_then(|entry| Ok((entry.path(), entry.metadata()?))))
        .collect()
}

/// Removes a file, or a link without what it leads to.
fn remove_entry(path: &Path, meta: &Metadata, gone: &mut Size) -> bool {
    let removed = if meta.file_type().is_symlink_dir() {
        remove_folder(path)
    } else {
        fs::remove_file(path)
    };
    if removed.is_ok() && meta.is_file() {
        gone.add_file(meta);
    }
    removed.is_ok()
}

/// Unlike for files, Windows refuses this for a read-only folder.
fn remove_folder(folder: &Path) -> Result<()> {
    let error = match fs::remove_dir(folder) {
        Err(error) if error.kind() == ErrorKind::PermissionDenied => error,
        result => return result,
    };
    let mut rights = fs::symlink_metadata(folder)?.permissions();
    if !rights.readonly() {
        return Err(error);
    }
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "only Windows, where this is one flag"
    )]
    rights.set_readonly(false);
    fs::set_permissions(folder, rights)?;
    fs::remove_dir(folder)
}
