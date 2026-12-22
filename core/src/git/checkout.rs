//! What Git knows about one checkout.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};
use std::fs::read_to_string;
use std::path::{Path, PathBuf};

use super::{Answer, Failed, Repo};
use crate::reach::{is_network, stays_here};
use crate::walk::drives::real_path;

/// Where a checkout and its shared repository are.
#[derive(Debug)]
pub struct Place {
    /// Git's folder for this checkout alone.
    pub own: PathBuf,
    /// Git's folder for the whole repository.
    pub shared: PathBuf,
}

/// Paths relative to the checkout, in lower case because Windows ignores case.
#[derive(Debug, Default)]
pub struct Paths(Vec<String>);

#[derive(Debug, Default)]
pub struct State {
    /// Also files that are staged to leave Git: the last commit still has them.
    pub tracked: Paths,
    pub untracked: Paths,
    /// Files and whole folders.
    pub ignored: Paths,
    /// Everything untracked or ignored as Git wrote it. Folders end with a slash.
    pub extras: Vec<String>,
    pub submodule: bool,
    pub hidden_edits: bool,
    pub edits: bool,
    /// The branch that is checked out.
    pub branch: Option<String>,
    /// The commit, when no branch is checked out.
    pub detached: Option<String>,
}

/// The project folder a linked worktree's `.git` file points to, even if it is gone.
/// The checkout itself when that folder is on another computer or cannot exist.
/// `None` when the folder is not a linked worktree.
pub fn main_of_linked(checkout: &Path) -> Option<PathBuf> {
    let dot_git = checkout.join(".git");
    if !stays_here(&dot_git) {
        return None;
    }
    let text = read_to_string(dot_git).ok()?;
    let own = checkout.join(text.strip_prefix("gitdir:")?.trim());
    let list = own.parent()?;
    if list.file_name()? != "worktrees" {
        return None;
    }
    let shared = list.parent()?;
    // This text goes into a question for an AI. No folder on Windows has such a name.
    let is_name = !shared
        .to_string_lossy()
        .contains(|c: char| c.is_control() || c == '"');
    if !is_name || !stays_here(shared) {
        return Some(checkout.to_path_buf());
    }
    Some(project_of(
        &real_path(shared).unwrap_or(shared.to_path_buf()),
    ))
}

/// The folder people know a repository by.
pub fn project_of(shared: &Path) -> PathBuf {
    let hidden = shared
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'));
    let folder = shared.parent().filter(|_| hidden).unwrap_or(shared);
    // Git writes forward slashes.
    folder.components().collect()
}

impl Place {
    pub fn is_locked(&self) -> bool {
        self.has("locked")
    }

    pub fn is_unfinished(&self) -> bool {
        [
            "MERGE_HEAD",
            "rebase-merge",
            "rebase-apply",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "BISECT_LOG",
            // Between two steps of a longer cherry-pick, only this is left.
            "sequencer",
        ]
        .iter()
        .any(|name| self.has(name))
    }

    /// False for a worktree that was copied or moved by hand: Git still means the old folder.
    pub fn belongs_to(&self, checkout: &Path) -> bool {
        let Ok(text) = read_to_string(self.own.join("gitdir")) else {
            return false;
        };
        let known = real_path(&self.own.join(text.trim()));
        known.is_some() && known == real_path(&checkout.join(".git"))
    }

    /// Git updates the date of a split index whenever it reads it, and nothing switches that off.
    fn has_split_index(&self) -> Answer<bool> {
        for entry in std::fs::read_dir(&self.own).map_err(|_| Failed)? {
            let name = entry.map_err(|_| Failed)?.file_name();
            let name = name.to_string_lossy().to_lowercase();
            if name.starts_with("sharedindex.") {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn has(&self, name: &str) -> bool {
        self.own.join(name).try_exists().unwrap_or(true)
    }
}

impl Paths {
    fn new(mut paths: Vec<String>) -> Paths {
        paths.sort_unstable();
        Paths(paths)
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn has(&self, path: &str) -> bool {
        self.0
            .binary_search_by(|known| known.as_str().cmp(path))
            .is_ok()
    }

    pub fn has_inside(&self, folder: &str) -> bool {
        let folder = format!("{folder}/");
        let next = self.0.partition_point(|path| *path < folder);
        self.0
            .get(next)
            .is_some_and(|path| path.starts_with(&folder))
    }
}

impl State {
    /// Whether Git ignores all of a folder that it tracks nothing in.
    pub fn ignores(&self, folder: &str) -> bool {
        let ignored = self.ignored.has(folder)
            || self.ignored.has_inside(folder)
            || folder
                .match_indices('/')
                .any(|(end, _)| self.ignored.has(&folder[..end]));
        ignored && !self.tracked.has_inside(folder) && !self.untracked.has_inside(folder)
    }
}

impl Repo<'_> {
    pub fn place(&self) -> Answer<Place> {
        let text = self.ask(&[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
            "--show-toplevel",
        ])?;
        let folders: Vec<_> = text
            .lines()
            .map(|line| real_path(Path::new(line)))
            .collect();
        let [Some(own), Some(shared), Some(top)] = &folders[..] else {
            return Err(Failed);
        };
        // A setting can point Git at another folder. Then the answers would not be about this one.
        if real_path(&self.folder).as_ref() != Some(top) {
            return Err(Failed);
        }
        Ok(Place {
            own: own.clone(),
            shared: shared.clone(),
        })
    }

    /// The shared repository of a project folder, which can also be a bare one.
    pub fn shared(&self) -> Answer<PathBuf> {
        if let Ok(place) = self.place() {
            return Ok(place.shared);
        }
        let text = self.ask(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
        let shared = real_path(Path::new(text.trim_end())).ok_or(Failed)?;
        // Without this, it could be the answer for a repository around the folder.
        if real_path(&self.folder) == Some(project_of(&shared)) {
            Ok(shared)
        } else {
            Err(Failed)
        }
    }

    pub fn state(&self, place: &Place) -> Answer<State> {
        if place.has_split_index()? {
            return Err(Failed);
        }
        let mut state = State::default();
        let mut tracked = self.read_index(&mut state)?;
        tracked.extend(self.read_status(&mut state)?);
        state.tracked = Paths::new(tracked);
        Ok(state)
    }

    /// Whether Git ignores everything in this one folder, in any letter case. Quick, unlike `state`.
    pub fn ignores(&self, folder: &str) -> Answer<bool> {
        let own = self.ask(&[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            &format!(":(icase,literal){folder}"),
        ])?;
        Ok(own.is_empty())
    }

    /// Whether commits would be lost with this copy: the one that is checked out without a branch,
    /// or one that only the copy's own history log remembers. That log goes with the copy.
    pub fn loses_commits(&self, detached: Option<&str>) -> Answer<bool> {
        // Leaves out commits that are gone already.
        let log = self.ask(&[
            "log",
            "-g",
            "--no-show-signature",
            "--format=%H %gs",
            "HEAD",
        ])?;
        // A rebase makes its commits from others, and those are in a log too.
        let own: BTreeSet<_> = log
            .lines()
            .filter_map(|line| line.split_once(' '))
            .filter(|(_, how)| !how.starts_with("rebase"))
            .map(|(commit, _)| commit)
            .collect();
        let loose = self.loose(own.iter().copied().chain(detached))?;
        if detached.is_some_and(|commit| loose.contains(commit)) {
            return Ok(true);
        }
        let mut own = own.into_iter().filter(|&commit| loose.contains(commit));
        let Some(first) = own.next() else {
            return Ok(false);
        };
        // The branches stay, and so do their logs. They know what an amend or a rebase replaced.
        let logs = self.ask(&["rev-list", "-g", "--branches"])?;
        let known = self.loose(logs.lines())?;
        Ok(!known.contains(first) || own.any(|commit| !known.contains(commit)))
    }

    /// These commits and all before them, without what is on a branch, remote branch, or tag.
    fn loose<'a>(&self, commits: impl Iterator<Item = &'a str>) -> Answer<HashSet<String>> {
        // Windows limits how long a command can be.
        const AT_ONCE: usize = 400;
        let commits: Vec<_> = commits.collect::<BTreeSet<_>>().into_iter().collect();
        let mut loose = HashSet::new();
        for part in commits.chunks(AT_ONCE) {
            let saved = ["--not", "--branches", "--remotes", "--tags"];
            let found = self.ask(&[&["rev-list"], part, &saved].concat())?;
            loose.extend(found.lines().map(str::to_owned));
        }
        Ok(loose)
    }

    fn read_index(&self, state: &mut State) -> Answer<Vec<String>> {
        let text = self.ask(&["ls-files", "--stage", "-v", "-z"])?;
        let mut tracked = Vec::new();
        for entry in text.split_terminator('\0') {
            // "H 100644 <id> 0<tab>path"
            let (about, path) = entry.split_once('\t').ok_or(Failed)?;
            let (flag, about) = about.split_once(' ').ok_or(Failed)?;
            // Git writes no such path, but it would open one when it compares files.
            if is_network(path) {
                return Err(Failed);
            }
            state.submodule |= about.starts_with("160000");
            state.hidden_edits |= match flag {
                // Left out by a sparse checkout. If the file is there anyway, Git ignores edits to it.
                "S" | "s" => self.folder.join(path).symlink_metadata().is_ok(),
                // Lower case means Git was told to assume that it never changes.
                _ => flag.starts_with(|flag: char| flag.is_ascii_lowercase()),
            };
            tracked.push(self.long_name(path).to_lowercase());
        }
        Ok(tracked)
    }

    /// Git can know a file by a short name such as `LONGDI~1`, which means the same to Windows.
    fn long_name<'a>(&self, path: &'a str) -> Cow<'a, str> {
        let long = || {
            let long = real_path(&self.folder.join(path))?;
            let long = long.strip_prefix(real_path(&self.folder)?).ok()?;
            Some(long.to_str()?.replace('\\', "/"))
        };
        let long = path.contains('~').then(long).flatten();
        long.map_or(Cow::Borrowed(path), Cow::Owned)
    }

    /// Returns the changed files.
    fn read_status(&self, state: &mut State) -> Answer<Vec<String>> {
        let args = [
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--no-ahead-behind",
            "--no-renames",
            "--untracked-files=all",
            "--ignored=matching",
            // Looking into a submodule starts another Git, which would run the programs that the
            // submodule configures. A copy with a submodule has to stay anyway.
            "--ignore-submodules=all",
        ];
        let text = self.ask_with(&self.filters_off()?, &args)?;
        let (mut changed, mut untracked, mut ignored) = (Vec::new(), Vec::new(), Vec::new());
        let mut commit = None;
        for entry in text.split_terminator('\0') {
            let (kind, rest) = entry.split_once(' ').ok_or(Failed)?;
            match kind {
                "#" => {
                    commit = commit.or(rest.strip_prefix("branch.oid "));
                    if let Some(branch) = rest.strip_prefix("branch.head ") {
                        state.branch = (branch != "(detached)").then(|| branch.to_owned());
                    }
                }
                "1" | "u" => {
                    state.edits = true;
                    // The path comes after a fixed number of fields, and can have spaces.
                    let fields = if kind == "1" { 8 } else { 10 };
                    let path = rest.splitn(fields, ' ').nth(fields - 1).ok_or(Failed)?;
                    changed.push(path.to_lowercase());
                }
                "?" | "!" => {
                    let list = if kind == "?" {
                        &mut untracked
                    } else {
                        &mut ignored
                    };
                    list.push(rest.trim_end_matches('/').to_lowercase());
                    state.extras.push(rest.to_owned());
                }
                _ => return Err(Failed),
            }
        }
        state.untracked = Paths::new(untracked);
        state.ignored = Paths::new(ignored);
        if state.branch.is_none() {
            state.detached = Some(commit.ok_or(Failed)?.to_owned());
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_similar_name_is_not_inside() {
        let paths = Paths::new(vec!["app-old/x".into(), "app/x".into(), "app.txt".into()]);
        assert!(paths.has_inside("app"));
        assert!(!paths.has_inside("ap"));
        assert!(!paths.has_inside("app.txt"));
        assert!(paths.has("app/x") && !paths.has("app"));
    }

    #[test]
    fn a_repository_is_known_by_its_project_folder() {
        assert_eq!(
            project_of(Path::new("C:/code/app/.git")),
            Path::new(r"C:\code\app")
        );
        assert_eq!(
            project_of(Path::new("C:/code/app.git")),
            Path::new(r"C:\code\app.git")
        );
    }
}
