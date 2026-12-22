//! Local branches that are already part of the main branch.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::Path;

use super::{Answer, Failed, Repo};

const LOCAL: &str = "refs/heads/";
const REMOTE: &str = "refs/remotes/origin/";
/// People expect these to stay, also when the remote names another main branch.
const LASTING: [&str; 4] = ["main", "master", "develop", "trunk"];

#[derive(Debug, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    /// The last commit, in milliseconds since 1970.
    pub changed: Option<u64>,
    /// What Git keeps for it alone. Its commits are in the main branch, so they stay.
    pub bytes: u64,
}

/// A local or remote branch.
struct Ref<'a> {
    name: &'a str,
    leads_to: &'a str,
    used_in: &'a str,
    seconds: &'a str,
}

impl Repo<'_> {
    /// The refs that hold the main branch. Empty when it is not clear which one that is.
    pub(super) fn main_holders(&self) -> Answer<Vec<String>> {
        let text = self.ask(&REFS)?;
        let refs = text.lines().map(Ref::read).collect::<Answer<Vec<_>>>()?;
        Ok(main_branch(&refs).map_or(Vec::new(), |(_, holders)| holders))
    }

    /// Finished branches that no checkout uses. Empty when the main branch is not clear.
    pub fn finished_branches(&self, shared: &Path) -> Answer<Vec<Branch>> {
        let text = self.ask(&REFS)?;
        let refs = text.lines().map(Ref::read).collect::<Answer<Vec<_>>>()?;
        let Some((main, holders)) = main_branch(&refs) else {
            return Ok(Vec::new());
        };
        let paused = paused_branches(shared)?;
        let unused: Vec<_> = refs
            .iter()
            .filter_map(|branch| Some((branch.name.strip_prefix(LOCAL)?, branch)))
            .filter(|(name, branch)| {
                *name != main
                    && !LASTING.contains(name)
                    && branch.used_in.is_empty()
                    && !paused.contains(*name)
            })
            .collect();
        if unused.is_empty() {
            return Ok(Vec::new());
        }

        let merged: Vec<_> = holders
            .iter()
            .map(|name| format!("--merged={name}"))
            .collect();
        let mut args = vec!["for-each-ref", "--format=%(refname)"];
        args.extend(merged.iter().map(String::as_str));
        args.push("refs/heads");
        let text = self.ask(&args)?;
        let merged: HashSet<&str> = text.lines().collect();
        Ok(unused
            .into_iter()
            .filter(|(_, branch)| merged.contains(branch.name))
            .map(|(name, branch)| Branch {
                name: name.to_owned(),
                bytes: bytes(shared, name),
                changed: branch
                    .seconds
                    .parse()
                    .ok()
                    .map(|seconds: u64| seconds * 1000),
            })
            .collect())
    }
}

/// Lists the branches for `Ref`.
const REFS: [&str; 4] = [
    "for-each-ref",
    "--format=%(refname)%00%(symref)%00%(worktreepath)%00%(committerdate:unix)",
    "refs/heads",
    "refs/remotes/origin",
];

/// The file with the name of a branch, and its history log. Git deletes both with the branch.
fn bytes(shared: &Path, name: &str) -> u64 {
    let files = [LOCAL, "logs/refs/heads/"]
        .iter()
        .filter_map(|part| std::fs::symlink_metadata(shared.join(part).join(name)).ok());
    files
        .filter(|file| file.is_file())
        .map(|file| file.len())
        .sum()
}

impl Ref<'_> {
    fn read(line: &str) -> Answer<Ref<'_>> {
        let [name, leads_to, used_in, seconds] = line.split('\0').collect::<Vec<_>>()[..] else {
            return Err(Failed);
        };
        Ok(Ref {
            name,
            leads_to,
            used_in,
            seconds,
        })
    }
}

/// The main branch's name, and the local and remote refs that hold it. Work in either is safe.
fn main_branch<'a>(refs: &[Ref<'a>]) -> Option<(&'a str, Vec<String>)> {
    let named_by_remote = refs
        .iter()
        .find(|branch| branch.name == "refs/remotes/origin/HEAD")
        .and_then(|branch| branch.leads_to.strip_prefix(REMOTE));
    named_by_remote
        .into_iter()
        .chain(["main", "master"])
        .map(|name| {
            let mut holders = vec![format!("{LOCAL}{name}"), format!("{REMOTE}{name}")];
            holders.retain(|holder| refs.iter().any(|branch| branch.name == holder));
            (name, holders)
        })
        .find(|(_, holders)| !holders.is_empty())
}

/// Branches in the middle of a rebase or bisect. No checkout shows them as used, but one is.
fn paused_branches(shared: &Path) -> Answer<HashSet<String>> {
    let mut folders = vec![shared.to_path_buf()];
    match std::fs::read_dir(shared.join("worktrees")) {
        Ok(entries) => {
            for entry in entries {
                folders.push(entry.map_err(|_| Failed)?.path());
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(Failed),
    }
    let mut names = HashSet::new();
    for folder in folders {
        for file in [
            "rebase-merge/head-name",
            "rebase-merge/update-refs",
            "rebase-apply/head-name",
            "BISECT_START",
        ] {
            let text = match std::fs::read_to_string(folder.join(file)) {
                Ok(text) => text,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(_) => return Err(Failed),
            };
            names.extend(
                text.lines()
                    .map(|line| line.strip_prefix(LOCAL).unwrap_or(line).to_owned()),
            );
        }
    }
    Ok(names)
}
