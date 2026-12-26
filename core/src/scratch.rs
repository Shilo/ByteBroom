//! A separate, read-only look at a folder the person chose.

use std::cmp::Reverse;
use std::fs::{self, Metadata};
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};

use serde::Serialize;

use crate::reach::is_network;
use crate::walk::{Size, changed};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scratch {
    folder: Folder,
    children: Vec<Folder>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    name: String,
    bytes: u64,
    last_changed: Option<u64>,
    git: Git,
    partial: bool,
}

// A Git link can be broken or belong to a submodule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Git {
    #[default]
    None,
    Inside,
    Data,
    Link,
}

pub fn inspect(path: &Path) -> io::Result<Scratch> {
    let path = local_folder(path)?;
    let mut root = read(&path)?;
    let mut children = Vec::new();
    for (child, is_git) in std::mem::take(&mut root.dirs) {
        let inside = measure(&child);
        if !is_git {
            children.push(inside.row(child.file_name().unwrap().to_string_lossy().into_owned()));
        }
        root.add(inside, !is_git);
    }
    children.sort_by_cached_key(|child| (Reverse(child.bytes), child.name.to_lowercase()));
    Ok(Scratch {
        folder: root.row(path.to_string_lossy().into_owned()),
        children,
    })
}

fn local_folder(path: &Path) -> io::Result<PathBuf> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Choose a local folder");
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(invalid());
    };
    if !matches!(prefix.kind(), Prefix::Disk(_))
        || is_network(&path.to_string_lossy())
        || parts.next() != Some(Component::RootDir)
    {
        return Err(invalid());
    }
    let mut folder = PathBuf::from(prefix.as_os_str());
    folder.push(r"\");
    let drive = folder.clone();
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(invalid());
        };
        let text = name.to_string_lossy();
        if text.contains([':', '"']) || text.ends_with([' ', '.']) {
            return Err(invalid());
        }
        folder.push(name);
        // Check the parent before asking Windows about its child.
        folder_metadata(&folder)?;
    }
    if folder == drive {
        return Err(invalid());
    }
    Ok(folder)
}

fn folder_metadata(path: &Path) -> io::Result<Metadata> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || is_reparse(&meta) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Use a real folder",
        ));
    }
    Ok(meta)
}

fn is_reparse(meta: &Metadata) -> bool {
    const REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & REPARSE_POINT != 0
}

#[derive(Default)]
struct Reading {
    size: Size,
    git: Git,
    partial: bool,
    dirs: Vec<(PathBuf, bool)>,
}

impl Reading {
    fn add(&mut self, inside: Reading, check_git: bool) {
        self.size.add(inside.size);
        self.partial |= inside.partial;
        if self.git == Git::None && check_git && inside.git != Git::None {
            self.git = Git::Inside;
        }
    }

    fn row(&self, name: String) -> Folder {
        Folder {
            name,
            bytes: self.size.bytes,
            last_changed: self.size.newest,
            git: self.git,
            partial: self.partial,
        }
    }
}

fn read(path: &Path) -> io::Result<Reading> {
    let mut found = Reading::default();
    found.size.newest = changed(&folder_metadata(path)?);
    let (mut head, mut objects, mut refs) = (false, false, false);
    for entry in fs::read_dir(path)? {
        let Ok((entry, meta)) = entry.and_then(|entry| entry.metadata().map(|meta| (entry, meta)))
        else {
            found.partial = true;
            continue;
        };
        if is_reparse(&meta) {
            found.partial = true;
            continue;
        }
        let name = entry.file_name();
        let is_git = name.eq_ignore_ascii_case(".git");
        if meta.is_dir() {
            found.dirs.push((entry.path(), is_git));
            objects |= name.eq_ignore_ascii_case("objects");
            refs |= name.eq_ignore_ascii_case("refs");
            if is_git {
                found.git = Git::Data;
            }
        } else if meta.is_file() {
            found.size.add_file(&meta);
            head |= name.eq_ignore_ascii_case("HEAD");
            if is_git {
                found.git = Git::Link;
            }
        }
    }
    if head && objects && refs && found.git == Git::None {
        found.git = Git::Data;
    }
    Ok(found)
}

fn measure(path: &Path) -> Reading {
    let Ok(mut found) = read(path) else {
        return Reading {
            partial: true,
            ..Reading::default()
        };
    };
    let mut next = std::mem::take(&mut found.dirs);
    while let Some((folder, in_git)) = next.pop() {
        let Ok(mut inside) = read(&folder) else {
            found.partial = true;
            continue;
        };
        next.extend(
            inside
                .dirs
                .drain(..)
                .map(|(child, is_git)| (child, in_git || is_git)),
        );
        found.add(inside, !in_git);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    #[test]
    fn measures_and_sorts_scratch_folders_without_needing_git() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path();
        let write = |path: &str, bytes: &[u8]| {
            let file = root.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        };
        write("reports/log.txt", &[0; 200]);
        write("review/project/.git/HEAD", b"ref: refs/heads/main\n");
        write("worktree/.git", br"gitdir: \\other\share\project");
        write("history/HEAD", b"ref: refs/heads/main\n");
        fs::create_dir_all(root.join("history/objects")).unwrap();
        fs::create_dir_all(root.join("history/refs")).unwrap();
        write("notes.txt", &[0; 12]);
        let newest = SystemTime::now() + Duration::from_secs(60);
        crate::scan::tests::set_time(&root.join("reports/log.txt"), newest);
        let report = inspect(root).unwrap();
        assert_eq!(report.folder.git, Git::Inside);
        assert_eq!(
            report.folder.bytes,
            report.children.iter().map(|row| row.bytes).sum::<u64>() + 12
        );
        assert!(!report.folder.partial);
        let newest = Some(newest.duration_since(UNIX_EPOCH).unwrap().as_millis() as u64);
        assert_eq!(report.folder.last_changed, newest);
        assert_eq!(report.children[0].last_changed, newest);
        let rows: Vec<_> = report
            .children
            .iter()
            .map(|row| (row.name.as_str(), row.git))
            .collect();
        assert_eq!(
            rows,
            [
                ("reports", Git::None),
                ("worktree", Git::Link),
                ("history", Git::Data),
                ("review", Git::Inside)
            ]
        );
        assert!(root.join("worktree/.git").is_file());
    }

    #[test]
    fn ignores_junctions_and_refuses_paths_through_them() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path();
        let scratch = root.join("scratch");
        let other = root.join("other");
        fs::create_dir(&scratch).unwrap();
        fs::create_dir_all(other.join("private")).unwrap();
        fs::write(other.join("private/notes.txt"), [0; 32]).unwrap();
        let link = scratch.join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(other)
            .output()
            .unwrap();
        assert!(made.status.success());

        let report = inspect(&scratch).unwrap();
        assert!(report.folder.partial);
        assert_eq!(report.folder.bytes, 0);
        assert!(report.children.is_empty());
        assert!(inspect(&link).is_err());
        assert!(inspect(&link.join("private")).is_err());
        fs::remove_dir(link).unwrap();
    }

    #[test]
    fn requires_a_local_folder_below_a_drive_root() {
        for path in [
            r"scratch",
            r"C:scratch",
            r"C:\",
            r"C:\x\..\scratch",
            r"\\remote\share",
            r"\\?\UNC\remote\share",
        ] {
            assert!(inspect(Path::new(path)).is_err(), "{path}");
        }
        let fixture = tempfile::NamedTempFile::new().unwrap();
        assert!(inspect(fixture.path()).is_err());
    }
}
