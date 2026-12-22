//! Keeps a scan on this PC. Windows signs in to any computer it opens a file on, which shows that
//! computer a hash of the person's password. So a path that comes from a file or a link is
//! checked here before anything opens it.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::walk::drives;

/// More links than this in one path are a circle.
const LINKS: u32 = 40;

/// Whether a path, as it is written, leads to another computer. Never opens it.
pub fn is_network(path: &str) -> bool {
    let path = path.replace('/', r"\");
    // The long form of a path on this PC also starts with two slashes.
    let long = path.strip_prefix(r"\\?\");
    let path = long
        .filter(|rest| drive(rest).is_some() || rest.starts_with("Volume{"))
        .unwrap_or(&path);
    // Windows also takes its own internal form, as in `\??\UNC\server`.
    path.starts_with(r"\\")
        || path.starts_with(r"\??\")
        || drive(path).is_some_and(drives::is_network)
}

/// Whether a path and every link on the way to it stay on this PC.
pub fn stays_here(path: &Path) -> bool {
    follow(path, LINKS)
}

fn follow(path: &Path, links: u32) -> bool {
    if links == 0 || is_network(&path.to_string_lossy()) {
        return false;
    }
    let mut parts = path.components();
    let mut at = PathBuf::new();
    while let Some(part) = parts.next() {
        at.push(part);
        let is_link = matches!(part, Component::Normal(_))
            && at.symlink_metadata().is_ok_and(|meta| meta.is_symlink());
        // Windows cannot follow a link that it cannot read, such as one that Linux made.
        if is_link && let Ok(next) = at.read_link() {
            at.pop();
            return follow(&at.join(next).join(parts.as_path()), links - 1);
        }
    }
    true
}

pub fn windows_folder() -> Option<PathBuf> {
    std::env::var_os("SystemRoot").map(PathBuf::from)
}

/// Finds an installed program. Windows by itself would first look beside `bytebroom.exe`, which
/// can be the downloads folder.
pub fn on_path(program: &str) -> Option<PathBuf> {
    in_folders(&std::env::var_os("PATH").unwrap_or_default(), program)
}

fn in_folders(path: &OsStr, program: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|folder| folder.is_absolute() && stays_here(folder))
        .map(|folder| folder.join(program))
        .find(|program| program.is_file())
}

/// The drive letter a path starts with.
fn drive(path: &str) -> Option<char> {
    let mut letters = path.chars();
    let letter = letters.next().filter(char::is_ascii_alphabetic)?;
    (letters.next() == Some(':')).then_some(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_program_only_from_a_full_path() {
        // On the drive of the current folder. TEMP can be on another one.
        let program = std::env::current_exe().unwrap();
        let folder = tempfile::tempdir_in(program.parent().unwrap()).unwrap();
        let program = folder.path().join("git.exe");
        std::fs::write(&program, "").unwrap();
        // The same folder, as seen from the current one.
        let here = std::env::current_dir().unwrap();
        let up = "../".repeat(here.components().count());
        let below_drive: PathBuf = folder.path().components().skip(2).collect();
        let relative = Path::new(&up).join(below_drive);
        assert!(relative.join("git.exe").is_file());

        let path = |folders: &[&Path]| std::env::join_paths(folders).unwrap();
        assert_eq!(
            in_folders(&path(&[&relative, Path::new("")]), "git.exe"),
            None
        );
        let both = path(&[&relative, folder.path()]);
        assert_eq!(in_folders(&both, "git.exe"), Some(program));
    }

    #[test]
    fn knows_every_way_to_write_a_network_path() {
        for path in [
            r"\\pc\share",
            "//pc/share",
            r"/\pc\share",
            r"\/pc/share",
            r"\\?\UNC\pc\share",
            "//?/UNC/pc/share",
            r"\\.\UNC\pc\share",
            r"\??\UNC\pc\share",
        ] {
            assert!(is_network(path), "{path}");
        }
        for path in [
            r"C:\code",
            "c:/code",
            r"\\?\C:\code",
            r"\\?\Volume{1}\code",
            r"\code",
            "../code",
            "",
        ] {
            assert!(!is_network(path), "{path}");
        }
    }
}
