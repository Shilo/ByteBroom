//! Renames folders. Windows refuses that while a program has a file open inside or works there,
//! and nobody can write to a folder whose name they do not know.

use std::io::{Error, ErrorKind, Result};
use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MARK: &str = " (ByteBroom";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
}

/// A folder that has another name for the moment.
pub struct SetAside {
    old: PathBuf,
    pub folder: PathBuf,
}

impl SetAside {
    pub fn new(old: &Path) -> Result<SetAside> {
        let name = old.file_name().and_then(|name| name.to_str());
        let name = first_name(name.ok_or(ErrorKind::InvalidInput)?);
        for number in 1..100 {
            let folder = old.with_file_name(match number {
                1 => format!("{name}{MARK})"),
                _ => format!("{name}{MARK} {number})"),
            });
            // Left over from a cleanup that stopped, and now cleaned itself.
            if folder == old {
                continue;
            }
            match rename(old, &folder) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                result => {
                    return result.map(|()| SetAside {
                        old: old.to_path_buf(),
                        folder,
                    });
                }
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// Returns where the folder is if it could not go back, and never replaces anything.
    /// The bin can fail after it took the folder, and then there is nothing to put back.
    pub fn put_back(self) -> Option<PathBuf> {
        if is_missing(&self.folder) {
            return None;
        }
        let result = patiently(|| rename(&self.folder, &self.old));
        result.is_err().then_some(self.folder)
    }
}

pub fn is_missing(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

/// The name a folder had before it was set aside.
pub fn first_name(name: &str) -> &str {
    let Some((first, mark)) = name.rsplit_once(MARK) else {
        return name;
    };
    let number = mark.strip_suffix(')').map(str::trim_start);
    match number {
        Some(number) if number.bytes().all(|digit| digit.is_ascii_digit()) => first,
        _ => name,
    }
}

/// Fails if a program uses the folder. Only the letter case changes for a moment, which means the
/// same folder to Windows and Git. So nothing can take its place, and Git ignores it all the time.
pub fn check_unused(folder: &Path) -> Result<()> {
    let name = folder.file_name().ok_or(ErrorKind::InvalidInput)?;
    let mut other = name.to_ascii_uppercase();
    if other == name {
        other = name.to_ascii_lowercase();
    }
    let other = folder.with_file_name(other);
    rename(folder, &other)?;
    patiently(|| rename(&other, folder))
}

/// A virus scanner can hold a new or renamed folder for a moment.
pub fn patiently(job: impl Fn() -> Result<()>) -> Result<()> {
    for _ in 0..20 {
        match job() {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
    job()
}

/// The form without a length limit, in which Windows also takes every name literally.
pub fn long(path: &Path) -> PathBuf {
    let path: PathBuf = path.components().collect();
    match path.to_str() {
        Some(text) if text.as_bytes().get(1) == Some(&b':') => format!(r"\\?\{text}").into(),
        _ => path,
    }
}

/// Unlike `std::fs::rename`, this never replaces what is already there.
fn rename(from: &Path, to: &Path) -> Result<()> {
    let wide = |path: &Path| -> Vec<u16> {
        let path = long(path);
        path.as_os_str().encode_wide().chain(once(0)).collect()
    };
    // SAFETY: both texts end with a zero and outlive the call.
    match unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } {
        0 => Err(Error::last_os_error()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn knows_the_first_name() {
        for name in ["logs (ByteBroom)", "logs (ByteBroom 2)", "logs"] {
            assert_eq!(first_name(name), "logs");
        }
        for name in ["logs (ByteBroom x)", "logs (ByteBroom", "logs (2)"] {
            assert_eq!(first_name(name), name);
        }
    }

    #[test]
    fn never_replaces_even_an_empty_folder() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("a");
        fs::create_dir(&old).unwrap();
        fs::create_dir(root.path().join("a (ByteBroom)")).unwrap();
        let aside = SetAside::new(&old).unwrap();
        assert!(aside.folder.ends_with("a (ByteBroom 2)"));
        fs::create_dir(&old).unwrap();
        let left = aside.put_back().unwrap();
        assert!(left.is_dir() && old.is_dir());

        // What a stopped cleanup left gets no second mark.
        let again = SetAside::new(&left).unwrap();
        assert!(again.folder.ends_with("a (ByteBroom 3)"));
    }

    #[test]
    fn the_check_leaves_the_name_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("node_modules")).unwrap();
        check_unused(&root.path().join("node_modules")).unwrap();
        let entry = fs::read_dir(root.path()).unwrap().next().unwrap().unwrap();
        assert_eq!(entry.file_name(), "node_modules");
    }
}
