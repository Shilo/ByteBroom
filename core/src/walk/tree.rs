//! One parallel walk that remembers every folder, so later questions need no second walk.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::{DirEntry, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::time::SystemTime;

use super::{Size, bytes_on_disk, drives::real_path, packages, read_folder};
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
/// Where Windows keeps what does not fit into the memory, and all of it while the PC sleeps.
const MEMORY: [&str; 3] = ["pagefile.sys", "swapfile.sys", "hiberfil.sys"];

/// A folder's place in `Tree::folders`. A parent always comes before its children.
pub type Id = usize;

pub struct Folder {
    parent: Option<Id>,
    /// The full path for a root.
    name: OsString,
    /// Only the files directly inside.
    own: Size,
    /// The part of `own` that arrived after `Watch::new_since`.
    new_bytes: u64,
    /// Holds a `.git` that Git can use.
    pub checkout: bool,
    /// A checkout, or anything else that may hold commits: a bare repository, or a `.git` that is
    /// broken but still has its objects.
    pub repository: bool,
    /// Named like packages or build output, with the project file that proves it.
    pub package: bool,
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

    pub fn bytes(&self) -> u64 {
        self.own.bytes
    }

    pub fn new_bytes(&self) -> u64 {
        self.new_bytes
    }
}

/// What somebody else sees of a walk while it runs, and how they end it.
#[derive(Default)]
pub struct Watch<'a> {
    /// How many folders there are so far.
    pub seen: AtomicUsize,
    /// Once this is set, the walk reads nothing more and returns what it has.
    pub stop: Option<&'a AtomicBool>,
    /// Files that arrived after this are new.
    pub new_since: Option<SystemTime>,
}

impl Watch<'_> {
    fn next_id(&self) -> Id {
        self.seen.fetch_add(1, Relaxed)
    }

    fn is_stopped(&self) -> bool {
        self.stop.is_some_and(|stop| stop.load(Relaxed))
    }
}

impl Tree {
    pub fn walk(roots: &[PathBuf], watch: &Watch) -> Tree {
        let tasks = roots.iter().map(|root| Task {
            id: watch.next_id(),
            parent: None,
            name: root.clone().into_os_string(),
            path: root.clone(),
            beside: Vec::new(),
        });
        let queue = Queue::new(tasks.collect());
        // Half the processor, so the PC stays usable.
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get().div_ceil(2));
        let workers = if roots.is_empty() { 0 } else { workers };
        let mut found: Vec<Found> = std::thread::scope(|scope| {
            let running: Vec<_> = (0..workers)
                .map(|_| scope.spawn(|| queue.work(watch)))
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

    pub fn name(&self, id: Id) -> String {
        self.folders[id].name.to_string_lossy().into_owned()
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        self.folders[id].parent
    }

    pub fn children(&self, id: Id) -> &[Id] {
        &self.children[id]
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

    /// Finds a folder by its full path.
    pub fn find(&self, path: &Path) -> Option<Id> {
        let (id, is_folder) = self.deepest(&self.roots(), path)?;
        is_folder.then_some(id)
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
        let roots = self.roots();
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

    /// Every folder that a link from outside of it leads into.
    pub fn linked_folders(&self) -> HashSet<PathBuf> {
        let links = self.links.iter().flat_map(|(from, target)| {
            let from = self.path(*from);
            let folders = target.ancestors().map(Path::to_path_buf);
            folders.take_while(move |folder| !from.starts_with(folder))
        });
        links.collect()
    }

    fn roots(&self) -> HashMap<&OsStr, Id> {
        self.folders
            .iter()
            .enumerate()
            .take_while(|(_, folder)| folder.parent.is_none())
            .map(|(id, folder)| (folder.name.as_os_str(), id))
            .collect()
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

/// Reads one folder and queues the folders in it. After a stop, those that wait already still count,
/// but as empty ones, so that no number is missing.
fn read(task: Task, watch: &Watch, next: &mut Vec<Task>) -> Found {
    let mut own = Size::default();
    let (mut folders, mut project_files, mut links) = (Vec::new(), Vec::new(), Vec::new());
    let (mut checkout, mut has_history, mut leaves) = (false, false, false);
    let (mut storage_parts, mut new_bytes, mut memory) = (0, 0, 0);
    let is_drive = task.path.parent().is_none();
    // When a file arrived, and not when it changed: a copied one keeps an old date.
    let is_new = |meta: &Metadata| {
        let since = watch.new_since;
        since.is_some_and(|since| meta.created().is_ok_and(|created| created >= since))
    };
    let look = |entry: &DirEntry, meta: &Metadata| {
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
            if is_drive && MEMORY.iter().any(|own| name.eq_ignore_ascii_case(own)) {
                memory += bytes_on_disk(meta);
            } else if is_new(meta) {
                new_bytes += bytes_on_disk(meta);
            }
            if packages::is_project_file(&name) {
                project_files.push(name.to_string_lossy().into_owned());
            }
        }
    };
    if !watch.is_stopped() {
        read_folder(&task.path, &mut own, look);
    }
    if is_drive {
        folders.retain(|name| !SKIPPED.iter().any(|skip| name.eq_ignore_ascii_case(skip)));
        own.bytes -= memory;
    }
    project_files.extend(packages::unity_project(&folders).map(String::from));
    let package = packages::can_be_made_again(&task.name, &task.beside, &project_files);
    next.extend(folders.into_iter().map(|name| Task {
        id: watch.next_id(),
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
            new_bytes,
            checkout,
            repository: checkout || has_history || storage_parts == 3,
            package,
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
    let found = read(task, &Watch::default(), &mut Vec::new());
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

    fn work(&self, watch: &Watch) -> Vec<Found> {
        let mut found = Vec::new();
        while let Some(task) = self.take() {
            let mut own = vec![task];
            while let Some(task) = own.pop() {
                found.push(read(task, watch, &mut own));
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
