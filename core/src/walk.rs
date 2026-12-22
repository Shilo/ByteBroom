//! Reads folders. Never follows junctions or symlinks.

pub mod drives;
pub mod packages;
pub mod tree;

use std::collections::HashSet;
use std::fs::{DirEntry, Metadata};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// What a folder holds, without anything behind a link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub bytes: u64,
    pub files: u32,
    /// The newest file, in milliseconds since 1970.
    pub newest: Option<u64>,
    /// Folders that could not be read, so the numbers are too low.
    pub unreadable: Vec<PathBuf>,
}

impl Size {
    pub fn add(&mut self, other: Size) {
        self.bytes += other.bytes;
        self.files += other.files;
        self.newest = self.newest.max(other.newest);
        self.unreadable.extend(other.unreadable);
    }

    pub fn add_file(&mut self, file: &Metadata) {
        self.bytes += bytes_on_disk(file);
        self.files += 1;
        self.newest = self.newest.max(changed(file));
    }
}

/// Adds up a folder, leaving out the folders in `skip` because other items count them.
pub fn measure(folder: &Path, skip: &HashSet<PathBuf>) -> Size {
    visit_files(folder, skip, |_| {})
}

/// Measures a folder and shows every file in it to `visit`.
pub fn visit_files(
    folder: &Path,
    skip: &HashSet<PathBuf>,
    mut visit: impl FnMut(&DirEntry),
) -> Size {
    let mut size = Size::default();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        read_folder(&folder, &mut size, |entry, meta| {
            if meta.is_dir() {
                let path = entry.path();
                if !skip.contains(&path) {
                    folders.push(path);
                }
            } else if meta.is_file() {
                visit(entry);
            }
        });
    }
    size
}

/// Files in packages that no tool can make again, by their path inside. `None` means that not
/// everything could be read.
pub fn own_files(package: &Path) -> Option<Vec<String>> {
    let mut own = Vec::new();
    let name = package.file_name()?;
    if packages::may_hold_own(name) {
        let size = visit_files(package, &HashSet::new(), |file| {
            let path = file.path();
            let Ok(inside) = path.strip_prefix(package) else {
                return;
            };
            let inside = inside.to_string_lossy().replace('\\', "/");
            if packages::is_own(name, &inside) {
                own.push(inside);
            }
        });
        if !size.unreadable.is_empty() {
            return None;
        }
    }
    own.sort();
    Some(own)
}

/// Shows every entry of one folder to `visit` and adds its files to `size`.
/// Links are shown too, but `is_dir` is false for them, so nobody walks through one.
fn read_folder(folder: &Path, size: &mut Size, mut visit: impl FnMut(&DirEntry, &Metadata)) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        size.unreadable.push(folder.to_path_buf());
        return;
    };
    for entry in entries {
        // On Windows this comes from the folder listing and describes the link, not its target.
        let Ok((entry, meta)) = entry.and_then(|entry| entry.metadata().map(|m| (entry, m))) else {
            size.unreadable.push(folder.to_path_buf());
            continue;
        };
        if meta.is_file() {
            size.add_file(&meta);
        }
        visit(&entry, &meta);
    }
}

/// When a file changed or arrived here. Explorer and unzip give a new file the date of its original.
pub fn changed(file: &Metadata) -> Option<u64> {
    // Not every file system remembers when a file arrived.
    let newest = file.modified().ok().max(file.created().ok())?;
    let age = newest.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(age.as_millis()).ok()
}

#[cfg(windows)]
fn bytes_on_disk(file: &Metadata) -> u64 {
    // Those report their full size but use no space here.
    if is_only_online(file) { 0 } else { file.len() }
}

/// A OneDrive file that is only in the cloud. Reading it would download it.
#[cfg(windows)]
pub fn is_only_online(file: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    file.file_attributes() & RECALL_ON_DATA_ACCESS != 0
}

#[cfg(not(windows))]
fn bytes_on_disk(file: &Metadata) -> u64 {
    file.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn adds_up_files_and_leaves_out_skipped_folders() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("a/b")).unwrap();
        fs::create_dir_all(root.path().join("packages")).unwrap();
        fs::write(root.path().join("a/b/one"), [0; 10]).unwrap();
        fs::write(root.path().join("packages/two"), [0; 100]).unwrap();

        let skip = HashSet::from([root.path().join("packages")]);
        let size = measure(root.path(), &skip);

        assert_eq!((size.bytes, size.files), (10, 1));
        assert!(size.newest.is_some());
        assert!(size.unreadable.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn does_not_look_behind_a_junction() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("elsewhere"), [0; 1000]).unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(root.path().join("link"))
            .arg(outside.path())
            .output()
            .unwrap();
        assert!(made.status.success());

        assert_eq!(measure(root.path(), &HashSet::new()).bytes, 0);
    }

    #[test]
    fn reports_a_folder_it_cannot_read() {
        let root = tempfile::tempdir().unwrap();
        let gone = root.path().join("gone");
        assert_eq!(measure(&gone, &HashSet::new()).unreadable, vec![gone]);
    }
}
