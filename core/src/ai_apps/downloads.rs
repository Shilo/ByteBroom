//! What is in the Downloads folder. No AI app made it, and nothing shows that a person does not
//! need it any more. So it only ever goes to the Recycle Bin, and only what can usually be
//! downloaded again can be chosen by group.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io::{Error, ErrorKind};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath};

use super::{Found, Known, Places, busy_or_unchecked, for_each, inside, item, name, real, same};
use crate::model::{App, Item, Keep, Kind};
use crate::recycle::text_of;
use crate::walk::{Size, drives, is_only_online, visit_files};

const PROGRAM_ENDS: [&str; 6] = ["exe", "msi", "msix", "msixbundle", "appx", "appxbundle"];
const ARCHIVE_ENDS: [&str; 7] = ["zip", "7z", "rar", "tar", "gz", "tgz", "xz"];

/// Where a browser puts files if nobody told it otherwise. `None` if that is no place to clean.
pub fn folder_of_this_user(home: &Path) -> Option<PathBuf> {
    // SAFETY: the id outlives the call, and `text_of` takes over the answer. Without a check, so
    // that Windows does not ask another computer whether the folder is there.
    let folder = unsafe {
        text_of(SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, None).ok()?)
    };
    let clouds = std::env::vars_os().filter(|(name, _)| {
        let name = name.to_string_lossy().to_ascii_lowercase();
        name.starts_with("onedrive")
    });
    let clouds: Vec<_> = clouds.map(|(_, folder)| folder).collect();
    let folder = PathBuf::from(folder);
    is_own(&folder, home, &drives::fixed(), &clouds).then_some(folder)
}

/// Only a folder of its own on a built-in drive. One that was moved to a whole drive, or around
/// everything a person has, holds more than downloads. And what is deleted in a cloud folder is
/// gone on every other device too.
fn is_own(folder: &Path, home: &Path, drives: &[PathBuf], clouds: &[OsString]) -> bool {
    folder.parent().is_some()
        && drives.iter().any(|drive| inside(folder, drive))
        && !inside(home, folder)
        && !clouds.iter().any(|cloud| inside(folder, Path::new(cloud)))
}

pub fn downloads(places: &Places, known: &Known) -> Found {
    let mut found = Found::default();
    let Some(folder) = &places.downloads else {
        return found;
    };
    let home = real(&places.home);
    let paths = found.list(folder).into_iter().map(|entry| entry.path());
    let paths: Vec<_> = paths.collect();
    let items = for_each(&paths, |path| {
        Ok::<_, Error>(download(path, &fs::symlink_metadata(path)?, &home, known))
    });
    for (path, item) in paths.into_iter().zip(items) {
        match item {
            Ok(item) => found.items.extend(item),
            // A browser renames a file when it is complete.
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => found.unreadable.push(path),
        }
    }
    found
}

/// Judges one of them again, right before it goes to the bin.
pub fn download_again(places: &Places, path: &Path) -> Option<Item> {
    let folder = places.downloads.as_ref()?;
    if !same(path.parent()?.as_os_str(), folder.as_os_str()) {
        return None;
    }
    let meta = fs::symlink_metadata(path).ok()?;
    download(path, &meta, &real(&places.home), &Known::around(path))
}

/// `None` for what no person put here, and for what takes no space.
fn download(path: &Path, meta: &Metadata, home: &Path, known: &Known) -> Option<Item> {
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    if meta.is_symlink() || meta.file_attributes() & HIDDEN_OR_SYSTEM != 0 || known.counts(path) {
        return None;
    }
    let mut is_partly_online = false;
    let size = if meta.is_dir() {
        visit_files(path, &HashSet::new(), |file| {
            is_partly_online |= file.metadata().is_ok_and(|meta| is_only_online(&meta));
        })
    } else {
        let mut size = Size::default();
        size.add_file(meta);
        size
    };
    if is_only_online(meta) || size.files == 0 && size.unreadable.is_empty() {
        return None;
    }
    let keep = if known.is_in_project(path, home) || known.has_checkout_in(path) {
        Some(Keep::InnerProject)
    } else {
        // Its size leaves those files out, and what is deleted here can go from the cloud too.
        busy_or_unchecked(&size).or(is_partly_online.then_some(Keep::Unchecked))
    };
    let group = group_of(path, meta);
    Some(Item {
        project: group.into(),
        // It may be the only copy, also what is packed in an archive.
        new_files: if group == INSTALLERS { 0 } else { size.files },
        app: None,
        keep,
        ..item(Kind::Downloads, App::Claude, path, &size)
    })
}

const INSTALLERS: &str = "installers";

/// The window has a name for each of these.
fn group_of(path: &Path, meta: &Metadata) -> &'static str {
    let end = name(path).to_ascii_lowercase();
    let end = end.rsplit_once('.').map_or("", |(_, end)| end);
    if meta.is_file() && PROGRAM_ENDS.contains(&end) {
        INSTALLERS
    } else if meta.is_file() && ARCHIVE_ENDS.contains(&end) {
        "archives"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Home, set_age};
    use super::*;
    use crate::recycle::tests::junction;
    use std::process::Command;
    use std::time::Duration;

    fn found(home: &Home) -> Vec<Item> {
        let found = downloads(&home.places, &Known::default());
        assert_eq!(found.unreadable, Vec::<PathBuf>::new());
        let mut items = found.items;
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    #[test]
    fn only_installers_need_no_look() {
        let home = Home::new();
        for (path, bytes) in [
            ("Setup.EXE", 10),
            ("photos.zip", 20),
            ("letter.pdf", 30),
            ("no-end", 40),
            // The end of a folder's name says nothing.
            ("old.zip.exe/a", 50),
            ("old.zip.exe/sub/b", 60),
        ] {
            home.download(path, bytes);
        }
        let seen: Vec<_> = found(&home)
            .iter()
            .map(|item| {
                assert_eq!((item.kind, item.keep), (Kind::Downloads, None));
                assert_eq!((item.app, item.extras.len()), (None, 0));
                let text = (item.name.clone(), item.project.clone());
                (text, item.bytes, item.count, item.new_files)
            })
            .collect();
        let row = |name: &str, group: &str, bytes, count, look| {
            ((name.into(), group.into()), bytes, count, look)
        };
        assert_eq!(
            seen,
            [
                row("Setup.EXE", "installers", 10, 1, 0),
                row("letter.pdf", "other", 30, 1, 1),
                row("no-end", "other", 40, 1, 1),
                row("old.zip.exe", "other", 110, 2, 2),
                row("photos.zip", "archives", 20, 1, 1),
            ]
        );
    }

    #[test]
    fn leaves_out_links_hidden_files_and_empty_folders() {
        let home = Home::new();
        let folder = home.download("own", 1).parent().unwrap().to_path_buf();
        home.file("photos/a.jpg", 1000);
        junction(&folder.join("link"), &home.places.home.join("photos"));
        fs::create_dir_all(folder.join("empty/inner")).unwrap();
        for (name, flag) in [("desktop.ini", "+S"), ("hidden", "+H")] {
            let path = home.download(name, 1);
            let set = Command::new("attrib").arg(flag).arg(path).status();
            assert!(set.unwrap().success());
        }
        // A link in a folder is no part of it either.
        home.download("folder/a", 1);
        let link = folder.join("folder").join("link");
        junction(&link, &home.places.home.join("photos"));
        let seen: Vec<_> = found(&home)
            .iter()
            .map(|item| (item.name.clone(), item.bytes))
            .collect();
        assert_eq!(seen, [("folder".into(), 1), ("own".into(), 1)]);
    }

    #[test]
    fn a_missing_folder_is_empty_and_a_link_is_not_followed() {
        let mut home = Home::new();
        assert!(found(&home).is_empty());

        let folder = home.places.downloads.clone().unwrap();
        home.file("photos/a.jpg", 1);
        junction(&folder, &home.places.home.join("photos"));
        let linked = downloads(&home.places, &Known::default());
        assert!(linked.items.is_empty());
        assert_eq!(linked.unreadable, std::slice::from_ref(&folder));

        home.places.downloads = None;
        assert!(found(&home).is_empty());
    }

    #[test]
    fn git_projects_and_new_files_stay() {
        let home = Home::new();
        home.download("project/.git/HEAD", 1);
        home.download("nested/a/b/.git/HEAD", 1);
        for file in ["HEAD", "config", "objects/a", "refs/a"] {
            home.download(&format!("bare/{file}"), 1);
        }
        let copy = home.download("copy/.git", 0);
        fs::write(copy, "gitdir: C:/gone").unwrap();
        home.download("plain/a", 1);
        set_age(&home.download("new/a", 1), Duration::ZERO);
        for item in found(&home) {
            // The scan tells which folders are projects. A second look finds them itself.
            let now = download_again(&home.places, Path::new(&item.path)).unwrap();
            let keep = match item.name.as_str() {
                "plain" => None,
                "new" => Some(Keep::Busy),
                _ => Some(Keep::InnerProject),
            };
            assert_eq!(now.keep, keep, "{}", item.name);
            let known = Known {
                checkouts: Known::around(Path::new(&item.path)).checkouts,
                ..Known::default()
            };
            let all = downloads(&home.places, &known).items;
            let same = all.iter().find(|other| other.name == item.name);
            assert_eq!(same, Some(&now));
        }
    }

    #[test]
    fn a_project_around_the_folder_keeps_it_but_one_around_the_home_does_not() {
        let mut home = Home::new();
        let root = home.places.home.parent().unwrap().to_path_buf();
        home.places.home = root.join("downloads/home");
        home.places.downloads = Some(root.join("downloads/home/Downloads"));
        let file = home.download("a.zip", 1);
        let keep = || download_again(&home.places, &file).unwrap().keep;
        let project = |folder: &Path| {
            fs::create_dir_all(folder.join(".git")).unwrap();
            fs::write(folder.join(".git/HEAD"), "ref: refs/heads/main").unwrap();
        };
        project(&home.places.home);
        assert_eq!(keep(), None);
        project(file.parent().unwrap());
        assert_eq!(keep(), Some(Keep::InnerProject));
    }

    #[test]
    fn judges_only_what_is_directly_in_the_folder() {
        let home = Home::new();
        let inner = home.download("folder/a", 1);
        let folder = inner.parent().unwrap();
        assert!(download_again(&home.places, folder).is_some());
        assert_eq!(download_again(&home.places, &inner), None);
        assert_eq!(download_again(&home.places, folder.parent().unwrap()), None);
        assert_eq!(download_again(&home.places, &home.file("a.zip", 1)), None);
    }

    #[test]
    fn leaves_out_what_other_items_count() {
        let home = Home::new();
        let copy = home.download("copy/a", 1).parent().unwrap().to_path_buf();
        home.download("b", 1);
        let known = Known {
            counted: [copy].into(),
            ..Known::default()
        };
        let items = downloads(&home.places, &known).items;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "b");
    }

    #[test]
    fn a_folder_that_holds_more_than_downloads_is_not_cleaned() {
        let home = Path::new(r"C:\Users\ada");
        let drives = [PathBuf::from(r"C:\"), PathBuf::from(r"D:\")];
        let clouds = [r"C:\Users\ada\OneDrive".into(), r"D:\Work Cloud".into()];
        let is_own = |folder: &str| is_own(Path::new(folder), home, &drives, &clouds);
        for own in [r"C:\Users\ada\Downloads", r"D:\Downloads", r"d:\a\b"] {
            assert!(is_own(own), "{own}");
        }
        for other in [
            r"D:\",
            r"C:\Users",
            r"C:\Users\Ada",
            r"E:\Downloads",
            r"\\server\ada\Downloads",
            r"C:\Users\ada\OneDrive\Downloads",
            r"d:\work cloud\Downloads",
        ] {
            assert!(!is_own(other), "{other}");
        }
    }

    #[test]
    fn windows_knows_the_folder() {
        let home = std::env::home_dir().unwrap();
        // It is no place to clean on every PC, but the call must not fail.
        if let Some(folder) = folder_of_this_user(&home) {
            assert!(folder.is_absolute() && folder.parent().is_some());
        }
    }
}
