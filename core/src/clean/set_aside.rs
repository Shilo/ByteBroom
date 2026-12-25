//! Renames folders. Windows refuses that while a program has a file open inside or works there,
//! and nobody can write to a folder whose name they do not know. Only a program that runs from the
//! folder does not stop a rename, so this looks for those first.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::walk::visit_files;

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
        check_nothing_runs(old)?;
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
    check_nothing_runs(folder)?;
    let mut other = name.to_ascii_uppercase();
    if other == name {
        other = name.to_ascii_lowercase();
    }
    let other = folder.with_file_name(other);
    rename(folder, &other)?;
    patiently(|| rename(&other, folder))
}

/// Fails if this file, or a program or library in this folder, is running.
pub fn check_nothing_runs(path: &Path) -> Result<()> {
    let path = long(path);
    let mut running = check_not_running(&path);
    // Whether every folder could be read is checked before and after this.
    visit_files(&path, &HashSet::new(), |file| {
        if running.is_ok() {
            running = check_not_running(&file.path());
        }
    });
    running
}

/// Windows refuses to open a running program for writing. Nothing is written, so no date changes.
fn check_not_running(file: &Path) -> Result<()> {
    const SHARE_ALL: u32 = 7;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const SHARING_VIOLATION: i32 = 32;
    if !can_run(file.as_os_str()) {
        return Ok(());
    }
    let opened = File::options()
        .write(true)
        .share_mode(SHARE_ALL)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(file);
    match opened {
        Err(error) if error.raw_os_error() == Some(SHARING_VIOLATION) => Err(error),
        // Any other error, such as for a read-only file, does not mean that it runs.
        _ => Ok(()),
    }
}

fn can_run(file: &OsStr) -> bool {
    let end = Path::new(file).extension();
    end.is_some_and(|end| {
        ["exe", "dll", "node", "pyd"]
            .iter()
            .any(|known| end.eq_ignore_ascii_case(known))
    })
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
    fn looks_for_running_programs_without_changing_or_following_anything() {
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        fs::create_dir_all(path("packages/dep")).unwrap();
        fs::create_dir(path("outside")).unwrap();
        for file in [
            "packages/dep/a.DLL",
            "packages/read-only.exe",
            "outside/b.node",
        ] {
            fs::write(path(file), "x").unwrap();
        }
        let read_only = path("packages/read-only.exe");
        let mut rights = fs::metadata(&read_only).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&read_only, rights).unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([path("packages").join("link"), path("outside")])
            .output();
        assert!(made.unwrap().status.success());

        // Like Windows for a running program: others may only read.
        let hold = |file| File::options().read(true).share_mode(1).open(path(file));
        let _outside = hold("outside/b.node").unwrap();
        let times = || {
            let file = fs::metadata(path("packages/dep/a.DLL")).unwrap();
            (
                file.modified().unwrap(),
                file.created().unwrap(),
                file.accessed().unwrap(),
            )
        };
        let before = times();
        check_nothing_runs(&path("packages")).unwrap();
        assert_eq!(times(), before);

        let _inside = hold("packages/dep/a.DLL").unwrap();
        assert!(check_nothing_runs(&path("packages")).is_err());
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
