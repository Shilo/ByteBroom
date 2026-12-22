//! One parallel walk that remembers every folder, so later questions need no second walk.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};

use super::{Size, drives::real_path, packages, read_folder};
use crate::git::reach;
use crate::reach::stays_here;

/// Folders directly under a drive that belong to Windows or to installed programs.
const SKIPPED: [&str; 7] = [
    "Windows",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "Config.Msi",
    "$Recycle.Bin",
    "System Volume Information",
];

/// A folder's place in `Tree::folders`. A parent always comes before its children.
pub type Id = usize;

pub struct Folder {
    parent: Option<Id>,
    /// The full path for a root.
    name: OsString,
    /// Only the files directly inside.
    own: Size,
    /// Holds a `.git` that Git can use.
    pub checkout: bool,
    /// A checkout, or anything else that may hold commits: a bare repository, or a `.git` that is
    /// broken but still has its objects.
    pub repository: bool,
    /// Named like packages or build output, with the project file that proves it.
    pub package: bool,
    /// Files directly inside that somebody added to a Python environment.
    added: Vec<OsString>,
}

pub struct Tree {
    pub folders: Vec<Folder>,
    children: Vec<Vec<Id>>,
    /// The folder each link is in, and where the link leads.
    pub links: Vec<(Id, PathBuf)>,
    /// Folders with a link or a `.git` that leads to another computer. Git could follow it.
    leaving: Vec<PathBuf>,
}

impl Folder {
    /// The folder itself if it could not be read.
    pub fn unreadable(&self) -> &[PathBuf] {
        &self.own.unreadable
    }
}

impl Tree {
    /// `seen` counts folders while the walk runs.
    pub fn walk(roots: &[PathBuf], seen: &AtomicUsize) -> Tree {
        let tasks = roots.iter().map(|root| Task {
            id: seen.fetch_add(1, Relaxed),
            parent: None,
            name: root.clone().into_os_string(),
            path: root.clone(),
            beside: Vec::new(),
        });
        let queue = Queue::new(tasks.collect());
        // Half the processor, so the PC stays usable.
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get().div_ceil(2));
        let mut found: Vec<Found> = std::thread::scope(|scope| {
            let running: Vec<_> = (0..workers)
                .map(|_| scope.spawn(|| queue.work(seen)))
                .collect();
            running
                .into_iter()
                .flat_map(|worker| worker.join().expect("a walker stopped"))
                .collect()
        });
        found.sort_unstable_by_key(|found| found.id);

        let mut tree = Tree {
            children: vec![Vec::new(); found.len()],
            folders: Vec::with_capacity(found.len()),
            links: Vec::new(),
            leaving: Vec::new(),
        };
        for Found {
            id,
            folder,
            links,
            leaves,
        } in found
        {
            if let Some(parent) = folder.parent {
                tree.children[parent].push(id);
            }
            tree.folders.push(folder);
            tree.links.extend(links.into_iter().map(|link| (id, link)));
            if leaves {
                tree.leaving.push(tree.path(id));
            }
        }
        tree
    }

    pub fn path(&self, id: Id) -> PathBuf {
        let mut names: Vec<_> = self
            .with_ancestors(id)
            .map(|id| &self.folders[id].name)
            .collect();
        names.reverse();
        names.into_iter().collect()
    }

    /// Whether something in a folder leads to another computer.
    pub fn leaves(&self, folder: &Path) -> bool {
        self.leaving.iter().any(|inner| inner.starts_with(folder))
    }

    /// Every folder that holds a Git project, also a bare one.
    pub fn repositories(&self) -> Vec<PathBuf> {
        let folders = self.folders.iter().enumerate();
        folders
            .filter(|(_, folder)| folder.repository)
            .map(|(id, _)| self.path(id))
            .collect()
    }

    /// The folder itself, then its parent, and so on.
    pub fn with_ancestors(&self, id: Id) -> impl Iterator<Item = Id> {
        std::iter::successors(Some(id), |&id| self.folders[id].parent)
    }

    /// The innermost checkout this folder is in, which may be the folder itself.
    pub fn checkout_of(&self, id: Id) -> Option<Id> {
        self.with_ancestors(id)
            .find(|&id| self.folders[id].checkout)
    }

    /// Adds up a folder, leaving out the folders in `skip`.
    pub fn size(&self, id: Id, skip: &HashSet<Id>) -> Size {
        let mut size = Size::default();
        let mut folders = vec![id];
        while let Some(id) = folders.pop() {
            size.add(self.folders[id].own.clone());
            folders.extend(
                self.children[id]
                    .iter()
                    .filter(|child| !skip.contains(child)),
            );
        }
        size
    }

    /// Files in a package folder that no tool can make again, by their path inside it. Of the
    /// size, only the number of files and what could not be read count.
    pub fn not_from_tools(&self, package: Id) -> (Size, Vec<String>) {
        let (mut size, mut names) = self.added_by_hand(package);
        let mut folders = vec![(package, String::new())];
        while let Some((id, inside)) = folders.pop() {
            let package = &self.folders[package].name;
            if packages::may_hold_own(package, &inside) {
                let mut here = Size::default();
                read_folder(&self.path(id), &mut here, |entry, meta| {
                    let file = format!("{inside}/{}", entry.file_name().to_string_lossy());
                    if meta.is_file() && packages::is_own(package, &file) {
                        names.push(file);
                        size.files += 1;
                    }
                });
                size.unreadable.extend(here.unreadable);
            }
            folders.extend(self.children[id].iter().map(|&child| {
                let name = self.folders[child].name.to_string_lossy();
                let slash = if inside.is_empty() { "" } else { "/" };
                (child, format!("{inside}{slash}{name}"))
            }));
        }
        names.sort();
        (size, names)
    }

    /// What somebody put directly into a Python environment. Folders end with a slash.
    fn added_by_hand(&self, package: Id) -> (Size, Vec<String>) {
        let (mut size, mut names) = (Size::default(), Vec::new());
        let folder = &self.folders[package];
        for &child in &self.children[package] {
            let name = &self.folders[child].name;
            let inside = self.size(child, &HashSet::new());
            if inside.files > 0 && packages::is_added(&folder.name, name) {
                names.push(format!("{}/", name.to_string_lossy()));
                size.add(inside);
            }
        }
        for name in &folder.added {
            names.push(name.to_string_lossy().into_owned());
            size.files += 1;
        }
        (size, names)
    }

    /// Finds a folder by its path below another one. Windows ignores letter case, so this does too.
    pub fn below(&self, id: Id, path: &Path) -> Option<Id> {
        path.components()
            .try_fold(id, |id, name| self.child(id, name.as_os_str()))
    }

    /// Links that lead into a folder from another checkout, or from outside any checkout.
    /// Holds each folder on the way from the link's target up to its checkout, and the packages in
    /// the target, because what is reached through the link needs them.
    pub fn linked_from_elsewhere(&self) -> HashSet<Id> {
        let roots: HashMap<&OsStr, Id> = self
            .folders
            .iter()
            .enumerate()
            .take_while(|(_, folder)| folder.parent.is_none())
            .map(|(id, folder)| (folder.name.as_os_str(), id))
            .collect();
        let mut linked = HashSet::new();
        for (from, target) in &self.links {
            let Some((target, is_folder)) = self.deepest(&roots, target) else {
                continue;
            };
            let checkout = self.checkout_of(target);
            if checkout.is_some() && checkout != self.checkout_of(*from) {
                linked.extend(
                    self.with_ancestors(target)
                        .take_while(|id| Some(*id) != checkout),
                );
                linked.extend(checkout);
                if is_folder {
                    self.add_packages(target, &mut linked);
                }
            }
        }
        linked
    }

    fn add_packages(&self, folder: Id, packages: &mut HashSet<Id>) {
        let mut folders = vec![folder];
        while let Some(id) = folders.pop() {
            if self.folders[id].package {
                packages.insert(id);
            }
            let inside = self.children[id].iter().copied();
            folders.extend(inside.filter(|&child| !self.folders[child].checkout));
        }
    }

    /// The deepest known folder on the way to a path, and whether that is the path itself. A link
    /// can also lead to a file.
    fn deepest(&self, roots: &HashMap<&OsStr, Id>, path: &Path) -> Option<(Id, bool)> {
        let (root, mut id) = path
            .ancestors()
            .find_map(|folder| Some((folder, *roots.get(folder.as_os_str())?)))?;
        for name in path.strip_prefix(root).ok()?.components() {
            let Some(child) = self.child(id, name.as_os_str()) else {
                return Some((id, false));
            };
            id = child;
        }
        Some((id, true))
    }

    fn child(&self, id: Id, name: &OsStr) -> Option<Id> {
        let same = |child: &Id| {
            let known = &self.folders[*child].name;
            known == name || lower(known) == lower(name)
        };
        self.children[id].iter().copied().find(same)
    }
}

fn lower(name: &OsStr) -> String {
    name.to_string_lossy().to_lowercase()
}

struct Task {
    id: Id,
    parent: Option<Id>,
    name: OsString,
    path: PathBuf,
    /// Project files next to this folder.
    beside: Vec<String>,
}

struct Found {
    id: Id,
    folder: Folder,
    links: Vec<PathBuf>,
    leaves: bool,
}

/// Reads one folder and queues the folders in it.
fn read(task: Task, seen: &AtomicUsize, next: &mut Vec<Task>) -> Found {
    let mut own = Size::default();
    let (mut folders, mut project_files, mut links) = (Vec::new(), Vec::new(), Vec::new());
    let (mut checkout, mut has_history, mut leaves) = (false, false, false);
    let mut storage_parts = 0;
    let mut added = Vec::new();
    read_folder(&task.path, &mut own, |entry, meta| {
        let name = entry.file_name();
        if name.eq_ignore_ascii_case(".git") {
            let is_here = stays_here(&entry.path());
            leaves |= reach::check(&task.path).is_err();
            checkout = is_here && is_usable(&entry.path());
            has_history = !is_here || entry.path().join("objects").symlink_metadata().is_ok();
        }
        storage_parts += usize::from(name == "HEAD" || name == "objects" || name == "refs");
        if meta.is_symlink() {
            if stays_here(&entry.path()) {
                links.extend(real_path(&entry.path()));
            } else {
                leaves = true;
            }
        } else if meta.is_dir() {
            folders.push(name);
        } else {
            if packages::is_project_file(&name) {
                project_files.push(name.to_string_lossy().into_owned());
            }
            if packages::is_added(&task.name, &name) {
                added.push(name);
            }
        }
    });
    if task.path.parent().is_none() {
        folders.retain(|name| !SKIPPED.iter().any(|skip| name.eq_ignore_ascii_case(skip)));
    }
    let package = packages::can_be_made_again(&task.name, &task.beside, &project_files);
    next.extend(folders.into_iter().map(|name| Task {
        id: seen.fetch_add(1, Relaxed),
        parent: Some(task.id),
        path: task.path.join(&name),
        name,
        beside: project_files.clone(),
    }));
    Found {
        id: task.id,
        folder: Folder {
            parent: task.parent,
            name: task.name,
            own,
            checkout,
            repository: checkout || has_history || storage_parts == 3,
            package,
            added,
        },
        links,
        leaves,
    }
}

/// Whether the walk would call this folder a repository, without looking further down.
pub fn is_repository(folder: &Path) -> bool {
    let task = Task {
        id: 0,
        parent: None,
        name: folder.as_os_str().to_owned(),
        path: folder.to_path_buf(),
        beside: Vec::new(),
    };
    let found = read(task, &AtomicUsize::new(0), &mut Vec::new());
    found.folder.repository
}

/// An empty or broken `.git` is no project, so it must not claim the folders around it.
/// Python's uv leaves empty ones in its cache, and clearing old temp files leaves broken ones.
fn is_usable(dot_git: &Path) -> bool {
    dot_git.join("HEAD").symlink_metadata().is_ok()
        || std::fs::read_to_string(dot_git).is_ok_and(|text| text.starts_with("gitdir:"))
}

/// Shares folders between workers. Each worker goes deep on its own and gives half of its
/// list away when another one has nothing to do.
struct Queue {
    shared: Mutex<Shared>,
    changed: Condvar,
    waiting: AtomicUsize,
}

struct Shared {
    tasks: Vec<Task>,
    busy: usize,
}

impl Queue {
    fn new(tasks: Vec<Task>) -> Queue {
        Queue {
            shared: Mutex::new(Shared { tasks, busy: 0 }),
            changed: Condvar::new(),
            waiting: AtomicUsize::new(0),
        }
    }

    fn work(&self, seen: &AtomicUsize) -> Vec<Found> {
        let mut found = Vec::new();
        while let Some(task) = self.take() {
            let mut own = vec![task];
            while let Some(task) = own.pop() {
                found.push(read(task, seen, &mut own));
                if own.len() > 1 && self.waiting.load(Relaxed) > 0 {
                    let rest = own.split_off(own.len() / 2);
                    let mut shared = self.shared.lock().unwrap();
                    shared.tasks.append(&mut std::mem::replace(&mut own, rest));
                    self.changed.notify_all();
                }
            }
            self.shared.lock().unwrap().busy -= 1;
            self.changed.notify_all();
        }
        found
    }

    /// Waits for a folder to read. `None` when nobody can add another one.
    fn take(&self) -> Option<Task> {
        self.waiting.fetch_add(1, Relaxed);
        let mut shared = self
            .changed
            .wait_while(self.shared.lock().unwrap(), |shared| {
                shared.tasks.is_empty() && shared.busy > 0
            })
            .unwrap();
        self.waiting.fetch_sub(1, Relaxed);
        let task = shared.tasks.pop()?;
        shared.busy += 1;
        Some(task)
    }
}
