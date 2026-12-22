//! Turns folders and Git's answers into items.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::ai_apps::{self, Found, Known, Places};
use crate::git::checkout::{Place, State, main_of_linked};
use crate::git::{Answer, Failed, Git, Repo};
use crate::model::{Item, Keep, Kind};
use crate::walk::Size;
use crate::walk::tree::{Id, Tree};

/// An agent may still be working where a file changed this recently.
const BUSY: Duration = Duration::from_secs(10 * 60);
const EXTRAS_SHOWN: usize = 200;

pub struct Judge<'a> {
    tree: &'a Tree,
    git: &'a Git,
    places: &'a Places,
    /// Files changed after this are in use, in milliseconds since 1970.
    busy_since: u64,
    /// All checkouts, the ones with the most to clean first.
    pub order: Vec<Id>,
    /// Linked worktrees and their main project.
    copies: HashMap<Id, PathBuf>,
    /// Folders in a checkout that could be packages.
    candidates: HashMap<Id, Vec<Id>>,
    /// Folders with a Git project somewhere inside.
    around_project: HashSet<Id>,
    linked: HashSet<Id>,
    /// Folders that items count: packages and copies.
    counted: Mutex<HashSet<Id>>,
    /// Repositories whose branches are already reported.
    repositories: Mutex<HashSet<PathBuf>>,
    /// Copies around other checkouts. Their size depends on what is counted in those.
    outer: Mutex<Vec<(Id, Answer<Facts>)>>,
}

/// What Git says about one checkout.
struct Facts {
    place: Place,
    state: State,
    loose: bool,
}

impl<'a> Judge<'a> {
    pub fn new(tree: &'a Tree, git: &'a Git, places: &'a Places, now: SystemTime) -> Judge<'a> {
        let mut order = Vec::new();
        let mut candidates: HashMap<Id, Vec<Id>> = HashMap::new();
        let mut around_project = HashSet::new();
        for (id, folder) in tree.folders.iter().enumerate() {
            if folder.checkout {
                order.push(id);
            }
            if folder.repository {
                around_project.extend(tree.with_ancestors(id).skip(1));
            }
            if folder.package
                && !folder.repository
                && let Some(checkout) = tree.checkout_of(id)
            {
                candidates.entry(checkout).or_default().push(id);
            }
        }
        let copies: HashMap<_, _> = order
            .iter()
            .filter_map(|&id| Some((id, main_of_linked(&tree.path(id))?)))
            .collect();
        order.sort_by_key(|id| {
            let folders = candidates.get(id).map_or(0, Vec::len);
            std::cmp::Reverse((folders > 0, copies.contains_key(id), folders))
        });
        let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        Judge {
            tree,
            git,
            places,
            busy_since: now.saturating_sub(BUSY).as_millis() as u64,
            order,
            counted: Mutex::new(copies.keys().copied().collect()),
            copies,
            candidates,
            around_project,
            linked: tree.linked_from_elsewhere(),
            repositories: Mutex::default(),
            outer: Mutex::default(),
        }
    }

    /// Everything one checkout holds, and its repository's branches the first time.
    pub fn checkout(&self, id: Id) -> Found {
        let mut found = Found::default();
        let folder = self.tree.path(id);
        let repo = self.git.open(folder.clone());
        let place = if self.tree.leaves(&folder) || self.tree.leaves(&self.project(id)) {
            Err(Failed)
        } else {
            repo.place()
        };

        if let Ok(place) = &place
            && self
                .repositories
                .lock()
                .unwrap()
                .insert(place.shared.clone())
        {
            match self.branches(id, &repo, place) {
                Ok(items) => found.items.extend(items),
                Err(_) => found.unreadable.push(folder.clone()),
            }
        }

        let is_copy = self.copies.contains_key(&id);
        if !is_copy && !self.candidates.contains_key(&id) {
            if place.is_err() {
                found.unreadable.push(folder);
            }
            return found;
        }
        let facts = place.and_then(|place| facts(&repo, place, is_copy));
        let packages = match &facts {
            Ok(facts) => self.packages(id, Some(&facts.state)),
            // The size of a copy that cannot be checked is shown as one piece.
            Err(_) if is_copy => Vec::new(),
            Err(_) => self.packages(id, None),
        };
        if is_copy {
            if self.around_project.contains(&id) {
                self.outer.lock().unwrap().push((id, facts));
            } else {
                let copy = self.copy(id, &facts);
                found.items.push(with_packages(copy, &packages));
            }
        }
        found.items.extend(packages);
        found
    }

    /// Copies around other checkouts, once everything inside them is judged.
    pub fn outer_copies(&self) -> Found {
        let outer = std::mem::take(&mut *self.outer.lock().unwrap());
        Found {
            items: outer
                .iter()
                .map(|(id, facts)| self.copy(*id, facts))
                .collect(),
            ..Found::default()
        }
    }

    pub fn known(&self) -> Known {
        let counted = self.counted.lock().unwrap();
        Known {
            checkouts: self.tree.repositories(),
            counted: counted.iter().map(|&id| self.tree.path(id)).collect(),
        }
    }

    /// Packages in a checkout. Without Git's answer they are shown, but have to stay.
    fn packages(&self, checkout: Id, state: Option<&State>) -> Vec<Item> {
        // Other checkouts say nothing about this project. Neither does Git's own folder, because
        // apps fetch and refresh it in the background.
        let mut others: HashSet<_> = self.order.iter().copied().collect();
        others.extend(self.tree.below(checkout, Path::new(".git")));
        // Packages count: whoever only runs the project every day changes nothing else, and a
        // session that works in it needs all of them.
        let project_changed = self.tree.size(checkout, &others).newest;
        let mut accepted = HashSet::new();
        let mut items = Vec::new();
        // Parents come first, so packages inside packages are never counted twice.
        for &id in self.candidates.get(&checkout).into_iter().flatten() {
            let inside_other = self
                .tree
                .with_ancestors(id)
                .any(|id| accepted.contains(&id));
            let relative = self.relative(checkout, id);
            if inside_other
                || self.around_project.contains(&id)
                || state.is_some_and(|state| !state.ignores(&relative.to_lowercase()))
            {
                continue;
            }
            let size = self.tree.size(id, &HashSet::new());
            if size.files == 0 && size.unreadable.is_empty() {
                continue;
            }
            accepted.insert(id);
            let (own, mut extras) = self.tree.not_from_tools(id);
            extras.truncate(EXTRAS_SHOWN);
            let is_unread = !size.unreadable.is_empty() || !own.unreadable.is_empty();
            let keep = if state.is_none() || is_unread {
                Some(Keep::Unchecked)
            } else if self.linked.contains(&id) {
                Some(Keep::Linked)
            } else {
                self.is_busy(project_changed).then_some(Keep::Busy)
            };
            // Copies share their project's heading, so the row has to say which copy it is.
            let is_copy = self.copies.contains_key(&checkout);
            let item = self.item(checkout, Kind::Packages, relative);
            items.push(Item {
                copy: is_copy.then(|| self.copy_name(checkout, state)),
                path: text(&self.tree.path(id)),
                bytes: size.bytes,
                new_files: own.files,
                extras,
                last_changed: size.newest,
                project_changed,
                keep,
                ..item
            });
        }
        self.counted.lock().unwrap().extend(accepted);
        items
    }

    fn copy(&self, id: Id, facts: &Answer<Facts>) -> Item {
        let mut counted = self.counted.lock().unwrap().clone();
        counted.remove(&id);
        let size = self.tree.size(id, &counted);
        let folder = self.tree.path(id);
        let (count, extras) = facts
            .as_ref()
            .map(|facts| self.extras(id, &facts.state, &counted))
            .unwrap_or_default();
        let keep = match facts {
            Ok(facts) => self.keep_copy(id, &folder, facts, &size),
            Err(_) => Some(Keep::Unchecked),
        };
        Item {
            path: text(&folder),
            bytes: size.bytes,
            count,
            new_files: facts
                .as_ref()
                .map_or(0, |facts| facts.state.untracked.count() as u32),
            extras,
            last_changed: size.newest,
            app: ai_apps::maker(self.places, &folder),
            keep,
            ..self.item(
                id,
                Kind::Copies,
                self.copy_name(id, facts.as_ref().ok().map(|facts| &facts.state)),
            )
        }
    }

    /// The first reason to keep a copy, or `None` when only its extra files would be lost.
    fn keep_copy(&self, id: Id, folder: &Path, facts: &Facts, size: &Size) -> Option<Keep> {
        let Facts {
            place,
            state,
            loose,
        } = facts;
        // Packages count here too: a running build is a sign of work.
        let is_busy = || self.is_busy(self.tree.size(id, &HashSet::new()).newest);
        [
            (!place.belongs_to(folder), Keep::Unknown),
            (place.is_locked(), Keep::Locked),
            (place.is_unfinished(), Keep::Unfinished),
            (
                state.submodule || self.around_project.contains(&id),
                Keep::InnerProject,
            ),
            (state.hidden_edits, Keep::HiddenEdits),
            (state.edits, Keep::Edits),
            (*loose, Keep::LooseCommits),
            (self.linked.contains(&id), Keep::Linked),
            (!size.unreadable.is_empty(), Keep::Unchecked),
            (is_busy(), Keep::Busy),
        ]
        .into_iter()
        .find_map(|(applies, keep)| applies.then_some(keep))
    }

    /// How many files Git does not have, and the first few. Packages are not among them.
    fn extras(&self, id: Id, state: &State, counted: &HashSet<Id>) -> (u32, Vec<String>) {
        let mut count = 0;
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        for path in &state.extras {
            let known = self.tree.below(id, Path::new(path.trim_end_matches('/')));
            let is_folder = path.ends_with('/');
            let holder = known.or_else(|| {
                let parent = Path::new(path).parent()?;
                self.tree.below(id, parent)
            });
            if holder.is_some_and(|holder| {
                self.tree
                    .with_ancestors(holder)
                    .take_while(|folder| *folder != id)
                    .any(|folder| counted.contains(&folder))
            }) {
                continue;
            }
            let inside = match known {
                Some(folder) => self.tree.size(folder, counted).files,
                None => 1,
            };
            count += inside;
            if inside > 0 {
                if is_folder { &mut folders } else { &mut files }.push(path.clone());
            }
        }
        // New files can be work, and nothing can make an `.env` again, so those come first.
        files.sort_by_key(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            (
                !state.untracked.has(&path.to_lowercase()),
                !name.starts_with(".env"),
            )
        });
        files.extend(folders);
        files.truncate(EXTRAS_SHOWN);
        (count, files)
    }

    fn branches(&self, checkout: Id, repo: &Repo, place: &Place) -> Answer<Vec<Item>> {
        let project = self.project(checkout);
        let branches = repo.finished_branches(&place.shared)?;
        Ok(branches
            .into_iter()
            .map(|branch| Item {
                path: text(&project),
                last_changed: branch.changed,
                ..self.item(checkout, Kind::Branches, branch.name)
            })
            .collect())
    }

    fn is_busy(&self, changed: Option<u64>) -> bool {
        changed.is_some_and(|changed| changed > self.busy_since)
    }

    /// The main project folder: for a copy, the one it was made from.
    fn project(&self, checkout: Id) -> PathBuf {
        match self.copies.get(&checkout) {
            Some(main) => main.clone(),
            None => self.tree.path(checkout),
        }
    }

    /// The branch says what a copy was for. Without one, its folder has to do.
    fn copy_name(&self, checkout: Id, state: Option<&State>) -> String {
        if let Some(branch) = state.and_then(|state| state.branch.clone()) {
            return branch;
        }
        // Codex names every copy after the project, so then the folder around it tells them apart.
        let folder = self.tree.path(checkout);
        let name = folder_name(&folder);
        match folder.parent() {
            Some(parent) if name == folder_name(&self.project(checkout)) => {
                format!("{}/{name}", folder_name(parent))
            }
            _ => name,
        }
    }

    fn relative(&self, checkout: Id, folder: Id) -> String {
        let folder = self.tree.path(folder);
        let relative = folder.strip_prefix(self.tree.path(checkout));
        text(relative.expect("the folder is in its checkout")).replace('\\', "/")
    }

    fn item(&self, checkout: Id, kind: Kind, name: String) -> Item {
        let project = self.project(checkout);
        Item {
            id: 0,
            kind,
            name,
            copy: None,
            project: folder_name(&project),
            project_path: text(&project),
            path: String::new(),
            bytes: 0,
            count: 0,
            new_files: 0,
            extras: Vec::new(),
            last_changed: None,
            project_changed: None,
            app: None,
            keep: None,
        }
    }
}

/// The packages in a copy are deleted for good when the copy goes. So what is new in them is new
/// in the copy too.
pub fn with_packages(copy: Item, packages: &[Item]) -> Item {
    let mut packages: Vec<_> = packages.iter().filter(|item| item.new_files > 0).collect();
    // Every scan has to give the same answer.
    packages.sort_by_key(|item| &item.name);
    let new_files: u32 = packages.iter().map(|item| item.new_files).sum();
    let names = packages.iter().flat_map(|item| {
        let names = item.extras.iter();
        names.map(|name| format!("{}/{name}", item.name))
    });
    let mut extras = copy.extras;
    let end_of_new = extras.len().min(copy.new_files as usize);
    extras.splice(end_of_new..end_of_new, names);
    extras.truncate(EXTRAS_SHOWN);
    Item {
        count: copy.count + new_files,
        new_files: copy.new_files + new_files,
        extras,
        ..copy
    }
}

fn facts(repo: &Repo, place: Place, is_copy: bool) -> Answer<Facts> {
    let state = repo.state(&place)?;
    let loose = is_copy && repo.loses_commits(state.detached.as_deref())?;
    Ok(Facts {
        place,
        state,
        loose,
    })
}

fn folder_name(folder: &Path) -> String {
    // A drive has no name of its own.
    text(folder.file_name().map_or(folder, Path::new))
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
