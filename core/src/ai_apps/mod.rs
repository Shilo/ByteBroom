//! Folders that belong to AI apps: copies they made, temporary files, and chats. And what other
//! programs leave behind too: temporary files, downloads of tools, and the Downloads folder.

mod caches;
mod chats;
pub(crate) mod claude;
mod copies;
mod downloads;
mod temp;

use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use crate::at_once::at_once;
use crate::model::{App, Item, Keep, Kind};
use crate::reach::stays_here;
use crate::recycle::held::Bins;
use crate::registry;
use crate::walk::tree::{Tree, Watch, is_repository};
use crate::walk::{self, Size};

pub use caches::{cache_again, caches};
pub use chats::chats;
pub(crate) use copies::project_of;
pub use copies::{forgotten, maker};
pub use downloads::{download_again, downloads};
pub use temp::{needs_folder, temp, temp_again};

const T3: &str = "T3 Code";
const CODEX: &str = "Codex";
const CLAUDE: &str = "Claude Code";
const OPEN_CODE: &str = "OpenCode";

const BUSY: Duration = Duration::from_secs(10 * 60);

/// Where this user's folders are. Tests pass throwaway ones.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub home: PathBuf,
    pub temp: PathBuf,
    /// `None` if this is no folder that ByteBroom should clean.
    pub downloads: Option<PathBuf>,
    pub bins: Bins,
    /// The Linux systems in Windows: the name of each, and the folder with its disk.
    pub linux: Vec<(String, PathBuf)>,
    /// What an installer moves when Windows starts again.
    pub pending: Vec<PathBuf>,
}

impl Places {
    pub fn of_this_user() -> Places {
        let home = std::env::home_dir().expect("Windows gives every user a folder");
        let temp = std::env::temp_dir();
        Places {
            downloads: downloads::folder_of_this_user(&home),
            home,
            // Nobody knows what waits there if Windows does not tell.
            pending: pending().unwrap_or_else(|_| vec![temp.clone()]),
            temp,
            bins: Bins::of_this_user(),
            linux: linux(),
        }
    }
}

/// Docker has systems of its own, which nobody uses directly.
fn linux() -> Vec<(String, PathBuf)> {
    const SYSTEMS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let systems = registry::keys(HKEY_CURRENT_USER, SYSTEMS).unwrap_or_default();
    let systems = systems.iter().filter_map(|system| {
        let key = format!(r"{SYSTEMS}\{system}");
        let text = |name| registry::text(HKEY_CURRENT_USER, &key, name).ok().flatten();
        let folder = text("BasePath")?;
        let folder = folder.strip_prefix(r"\\?\").unwrap_or(&folder);
        Some((text("DistributionName")?, PathBuf::from(folder)))
    });
    systems
        .filter(|(name, _)| !name.starts_with("docker-desktop"))
        .collect()
}

/// Windows keeps pairs: what to move, and where to. Without a second one it is only deleted.
fn pending() -> windows::core::Result<Vec<PathBuf>> {
    const SESSIONS: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";
    let moves = registry::texts(HKEY_LOCAL_MACHINE, SESSIONS, "PendingFileRenameOperations")?;
    let moves = moves.iter().filter_map(|path| moved(path));
    Ok(moves.map(|path| real(&path)).collect())
}

fn moved(path: &str) -> Option<PathBuf> {
    let path = path.strip_prefix('!').unwrap_or(path);
    path.strip_prefix(r"\??\").map(PathBuf::from)
}

/// What the Git scan already knows, so that no byte is counted twice.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// Every folder that holds a Git project, also a bare one.
    pub checkouts: Vec<PathBuf>,
    /// Folders that other items already count: packages and copies.
    pub counted: HashSet<PathBuf>,
    /// Folders that a link from outside of them leads into. Only a walk over everything finds them.
    pub linked: HashSet<PathBuf>,
}

impl Known {
    /// What there is to know about one folder or file, without a whole scan.
    fn around(path: &Path) -> Known {
        let folder = path.is_dir().then(|| path.to_path_buf());
        let tree = Tree::walk(folder.as_slice(), &Watch::default());
        let above = path.ancestors().skip(1).filter(|f| is_repository(f));
        Known {
            checkouts: above
                .map(Path::to_path_buf)
                .chain(tree.repositories())
                .collect(),
            ..Known::default()
        }
    }

    /// A `.git` in the home folder would otherwise keep everything a person has.
    fn is_in_project(&self, path: &Path, home: &Path) -> bool {
        let mut checkouts = self.checkouts.iter();
        checkouts.any(|c| inside(path, c) && !inside(home, c))
    }

    fn counts(&self, folder: &Path) -> bool {
        folder.ancestors().any(|a| self.counted.contains(a))
    }

    fn has_checkout_in(&self, folder: &Path) -> bool {
        self.checkouts.iter().any(|c| inside(c, folder))
    }
}

/// Items, and folders that could not be read.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub items: Vec<Item>,
    pub unreadable: Vec<PathBuf>,
}

impl Found {
    fn add(&mut self, other: Found) {
        self.items.extend(other.items);
        self.unreadable.extend(other.unreadable);
    }

    /// The folders directly in `folder`, without links. A missing folder has none.
    fn folders(&mut self, folder: &Path) -> Vec<PathBuf> {
        self.list(folder)
            .into_iter()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect()
    }

    pub(crate) fn list(&mut self, folder: &Path) -> Vec<std::fs::DirEntry> {
        // A link in place of an app's folder could lead to somebody's own files.
        if !stays_here(folder) || !same(real(folder).as_os_str(), folder.as_os_str()) {
            self.unreadable.push(folder.to_path_buf());
            return Vec::new();
        }
        let listed = std::fs::read_dir(folder).and_then(Iterator::collect);
        listed.unwrap_or_else(|error: std::io::Error| {
            if error.kind() != ErrorKind::NotFound {
                self.unreadable.push(folder.to_path_buf());
            }
            Vec::new()
        })
    }
}

/// Runs `job` on every folder at once, because reading folders is mostly waiting for the disk.
/// The results are in the order of `folders`.
fn for_each<F: Sync, T: Send>(folders: &[F], job: impl Fn(&F) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    at_once(threads, folders, job)
}

pub(crate) fn item(kind: Kind, app: App, path: &Path, size: &Size) -> Item {
    Item {
        id: 0,
        kind,
        name: name(path),
        copy: None,
        project: String::new(),
        project_path: String::new(),
        path: text(path),
        bytes: size.bytes,
        count: size.files,
        new_files: 0,
        extras: Vec::new(),
        last_changed: size.newest,
        project_changed: None,
        newest: None,
        app: Some(app),
        keep: None,
    }
}

/// A folder with everything in it. `None` when it holds no files, or when other items count all of
/// it.
fn whole(
    found: &mut Found,
    known: &Known,
    home: &Path,
    kind: Kind,
    app: App,
    folder: &Path,
) -> Option<Item> {
    if known.counts(folder) {
        return None;
    }
    let size = walk::measure(folder, &known.counted);
    found.unreadable.extend_from_slice(&size.unreadable);
    if size.files == 0 && size.unreadable.is_empty() {
        return None;
    }
    let keep = if known.is_in_project(folder, home) || known.has_checkout_in(folder) {
        Some(Keep::InnerProject)
    } else {
        busy_or_unchecked(&size)
    };
    Some(Item {
        keep,
        ..item(kind, app, folder, &size)
    })
}

/// Whether anything in it changed or arrived in this last while.
fn is_newer(size: &Size, age: Duration) -> bool {
    let limit = SystemTime::now().checked_sub(age);
    let limit = limit.and_then(|limit| limit.duration_since(UNIX_EPOCH).ok());
    let limit = limit.map_or(0, |limit| limit.as_millis());
    size.newest.is_some_and(|newest| u128::from(newest) > limit)
}

fn busy_or_unchecked(size: &Size) -> Option<Keep> {
    if is_newer(size, BUSY) {
        Some(Keep::Busy)
    } else if size.unreadable.is_empty() {
        None
    } else {
        Some(Keep::Unchecked)
    }
}

/// The path as a folder walk from the drive root spells it. TEMP is often a short `NAME~1` path,
/// which would match nothing in `Known`. A path to another computer stays as it is.
pub(crate) fn real(path: &Path) -> PathBuf {
    if !stays_here(path) {
        return path.to_path_buf();
    }
    let Ok(full) = path.canonicalize() else {
        // One that is gone was still in the folder around it.
        return match (path.parent(), path.file_name()) {
            (Some(around), Some(name)) => real(around).join(name),
            _ => path.to_path_buf(),
        };
    };
    match full.to_str().and_then(|full| full.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC") => PathBuf::from(plain),
        Some(_) => path.to_path_buf(),
        None => full,
    }
}

fn same(a: &OsStr, b: &OsStr) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// The part of `path` below `folder`, or `None` when it is somewhere else.
fn below(path: &Path, folder: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    for expected in folder.components() {
        if !same(parts.next()?.as_os_str(), expected.as_os_str()) {
            return None;
        }
    }
    Some(parts.as_path().to_path_buf())
}

/// True for the folder itself too.
pub(crate) fn inside(path: &Path, folder: &Path) -> bool {
    below(path, folder).is_some()
}

pub(crate) fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| text(path), |name| name.to_string_lossy().into_owned())
}

pub(crate) fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod testing {
    use super::*;
    use std::fs;

    pub struct Home {
        _root: tempfile::TempDir,
        pub places: Places,
    }

    impl Home {
        pub fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let path = real(root.path());
            let places = Places {
                home: path.join("home"),
                temp: path.join("temp"),
                downloads: Some(path.join("downloads")),
                bins: Bins::default(),
                ..Places::default()
            };
            Self {
                _root: root,
                places,
            }
        }

        /// A file last changed an hour ago, so nothing counts as busy by accident.
        pub fn file(&self, path: &str, bytes: usize) -> PathBuf {
            self.old(self.places.home.join(path), &vec![b'x'; bytes])
        }

        pub fn temp_file(&self, path: &str, bytes: usize) -> PathBuf {
            self.old(self.places.temp.join(path), &vec![b'x'; bytes])
        }

        pub fn download(&self, path: &str, bytes: usize) -> PathBuf {
            let folder = self.places.downloads.as_ref().unwrap();
            self.old(folder.join(path), &vec![b'x'; bytes])
        }

        pub fn transcript(&self, path: &str, cwd: &Path) -> PathBuf {
            let cwd = text(cwd).replace('\\', r"\\");
            let lines = format!("{{\"type\":\"mode\"}}\n{{\"cwd\":\"{cwd}\"}}\n");
            self.old(self.places.home.join(path), lines.as_bytes())
        }

        fn old(&self, path: PathBuf, contents: &[u8]) -> PathBuf {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, contents).unwrap();
            set_age(&path, Duration::from_secs(3600));
            path
        }
    }

    pub fn set_age(path: &Path, age: Duration) {
        crate::scan::tests::set_time(path, SystemTime::now() - age);
    }

    /// Looks at this PC's real folders and prints totals only. Run with `--ignored --nocapture`.
    #[test]
    #[ignore = "reads the real folders of whoever runs it"]
    fn real_folders() {
        let places = Places {
            home: std::env::home_dir().unwrap(),
            temp: std::env::temp_dir(),
            downloads: None,
            bins: Bins::default(),
            ..Places::default()
        };
        let home = real(&places.home);
        let mut parts = Vec::new();
        for root in [
            home.join(".t3").join("worktrees"),
            home.join(".codex").join("worktrees"),
            real(&places.temp).join("claude"),
        ] {
            for folder in Found::default().folders(&root) {
                parts.extend(Found::default().folders(&folder));
                parts.push(folder);
            }
        }
        let mut checkouts = for_each(&parts, |part| {
            // Parents only add themselves: their folders are parts too.
            let deep = !parts.iter().any(|p| p.parent() == Some(part));
            find_checkouts(part, deep)
        })
        .concat();
        if home.join(".git").exists() {
            checkouts.push(home);
        }
        let known = Known {
            checkouts,
            ..Known::default()
        };
        for (label, scan) in [
            (
                "forgotten",
                &(|| forgotten(&places, &known)) as &dyn Fn() -> Found,
            ),
            ("temp", &|| temp(&places, &known)),
            ("chats", &|| chats(&places)),
        ] {
            let start = std::time::Instant::now();
            let found = scan();
            println!(
                "{label}: {} items, {} unreadable, {:?}",
                found.items.len(),
                found.unreadable.len(),
                start.elapsed()
            );
            let headings: HashSet<_> = found
                .items
                .iter()
                .map(|i| (i.project.to_lowercase(), i.project_path.to_lowercase()))
                .collect();
            let names: HashSet<_> = headings.iter().map(|(name, _)| name).collect();
            println!("  {} headings, {} names", headings.len(), names.len());
            let mut groups = std::collections::BTreeMap::<String, (u32, u32, u64)>::new();
            for item in &found.items {
                let group = groups
                    .entry(format!("{:?} {:?}", item.app, item.keep))
                    .or_default();
                *group = (group.0 + 1, group.1 + item.count, group.2 + item.bytes);
            }
            for (group, (items, count, bytes)) in groups {
                let gb = bytes as f64 / f64::from(1 << 30);
                println!("  {group}: {items} items, count {count}, {gb:.2} GB");
            }
        }
    }

    fn find_checkouts(folder: &Path, deep: bool) -> Vec<PathBuf> {
        let mut checkouts = Vec::new();
        let mut folders = vec![folder.to_path_buf()];
        while let Some(folder) = folders.pop() {
            let entries = Found::default().list(&folder);
            if entries.iter().any(|entry| entry.file_name() == ".git") {
                checkouts.push(folder);
            }
            for entry in entries {
                if deep && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(entry.path());
                }
            }
        }
        checkouts
    }

    #[test]
    fn knows_every_way_in_which_windows_writes_what_it_moves() {
        let place = Some(PathBuf::from(r"C:\Temp\a"));
        assert_eq!(moved(r"\??\C:\Temp\a"), place);
        // This one may take the place of another file.
        assert_eq!(moved(r"!\??\C:\Temp\a"), place);
        assert_eq!(moved(""), None);
    }

    #[test]
    fn keeps_the_order_of_the_folders() {
        let folders: Vec<_> = (0..500).map(|i| PathBuf::from(i.to_string())).collect();
        assert_eq!(for_each(&folders, PathBuf::clone), folders);
        assert!(for_each(&[], PathBuf::clone).is_empty());
    }

    #[test]
    fn a_missing_home_has_no_items_and_no_errors() {
        let home = Home::new();
        let known = Known::default();
        for found in [
            forgotten(&home.places, &known),
            temp(&home.places, &known),
            chats(&home.places),
        ] {
            assert!(found.items.is_empty());
            assert!(found.unreadable.is_empty());
        }
    }

    #[test]
    fn a_file_where_a_folder_belongs_is_reported() {
        let home = Home::new();
        let projects = home.file(".claude/projects", 1);
        let worktrees = home.file(".t3/worktrees", 1);
        assert_eq!(chats(&home.places).unreadable, vec![projects]);
        assert_eq!(
            forgotten(&home.places, &Known::default()).unreadable,
            vec![worktrees]
        );
    }

    #[cfg(windows)]
    #[test]
    fn compares_paths_without_case_and_by_whole_names() {
        assert!(inside(Path::new(r"c:\A\b\C"), Path::new(r"C:\a\B")));
        assert!(!inside(Path::new(r"C:\a\bc"), Path::new(r"C:\a\b")));
    }
}
