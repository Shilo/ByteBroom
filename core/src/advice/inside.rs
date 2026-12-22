//! What a full review gets to read: the files that a delete would lose, because Git does not have
//! them, and what the work was about. Files that may hold a secret are only named.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::{File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use serde::Serialize;

use super::secrets;
use crate::at_once::at_once;
use crate::git::Git;
use crate::git::story::Story;
use crate::model::{App, Item, Kind};
use crate::reach::stays_here;
use crate::walk::drives::real_path;
use crate::walk::{self, changed};

/// How many items are read at once. Most of the time is waiting for Git and the disk.
const READERS: usize = 8;
/// Files of one item that are named: notes first, then the newest.
const FILES: usize = 30;
/// Characters of one file. The beginning says what it is.
const TEXT: usize = 4_000;
/// Characters of all items together, which is about 250,000 tokens.
const ALL_TEXT: usize = 900_000;
const ITEM_TEXT: usize = 40_000;
/// Larger files are not compared with the project.
const COMPARED: u64 = 50 << 20;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inside {
    #[serde(flatten)]
    pub story: Option<Story>,
    pub files: Vec<Found>,
    pub files_in_total: usize,
}

impl Inside {
    /// Files whose text is there.
    pub fn read(&self) -> usize {
        self.files.iter().filter(|file| file.text.is_some()).count()
    }

    /// Files that would be lost but whose text is not there.
    pub fn unread(&self) -> usize {
        let is_same = |file: &&Found| file.in_project == Some(InProject::Same);
        self.files_in_total - self.read() - self.files.iter().filter(is_same).count()
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub name: String,
    pub kilobytes: u64,
    /// The same file in the main folder of the project. Only for copies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_project: Option<InProject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_out: Option<LeftOut>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InProject {
    /// So nothing is lost with it, and its text is not read.
    Same,
    Different,
    Missing,
}

/// Why the text of a file is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LeftOut {
    MayHoldSecrets,
    /// What somebody wrote with an AI app.
    Chat,
    NoText,
    NoRoom,
}

/// Reads all items, by their number. An item that cannot be read is missing, and the AI then only
/// knows what a quick review tells. A stop leaves out the rest.
pub fn read(items: &[Item], stop: &AtomicBool) -> HashMap<u32, Inside> {
    let git = Git::find();
    let is_package = |item: &&Item| item.kind == Kind::Packages;
    let packages = items.iter().filter(is_package);
    let packages: HashSet<PathBuf> = packages.map(|item| PathBuf::from(&item.path)).collect();
    let with_text = items.iter().filter(|item| may_read(item)).count();
    let room = (ALL_TEXT / with_text.max(1)).clamp(TEXT / 2, ITEM_TEXT);

    let all = at_once(READERS, items, |item| {
        let inside = (!stop.load(SeqCst)).then(|| read_one(item, &git, &packages, room));
        inside.flatten().map(|inside| (item.id, inside))
    });
    all.into_iter().flatten().collect()
}

/// Logs of T3 Code can hold parts of chats, and the data of a test browser holds sign-ins.
fn may_read(item: &Item) -> bool {
    item.kind == Kind::Copies || item.kind == Kind::Temp && item.app == Some(App::Claude)
}

fn read_one(item: &Item, git: &Git, packages: &HashSet<PathBuf>, room: usize) -> Option<Inside> {
    let folder = Path::new(&item.path);
    if item.kind == Kind::Branches {
        let commit = git.open(folder.into()).last_commit(&item.name).ok()??;
        let story = Story {
            work_is_in_main_branch: Some(true),
            commits: vec![without_secrets(commit)],
            changed_files: Vec::new(),
        };
        return Some(Inside {
            story: Some(story),
            ..Inside::default()
        });
    }
    if !may_read(item) {
        return None;
    }
    let mut story = None;
    let mut files = Vec::new();
    if item.kind == Kind::Copies {
        let repo = git.open(folder.into());
        let state = repo.state(&repo.place().ok()?).ok()?;
        for path in &state.extras {
            let is_new = state.untracked.has(&path.to_lowercase());
            let full: PathBuf = folder.join(path).components().collect();
            if !path.ends_with('/') {
                files.push((is_new, full));
            } else if !packages.contains(&full) {
                walk::visit_files(&full, packages, |file| files.push((is_new, file.path())));
            }
        }
        story = repo.story().ok().map(|story| Story {
            commits: story.commits.into_iter().map(without_secrets).collect(),
            ..story
        });
    } else {
        walk::visit_files(folder, packages, |file| files.push((true, file.path())));
    }

    let files_in_total = files.len();
    let when = |path: &Path| path.symlink_metadata().ok().and_then(|meta| changed(&meta));
    // What a person wrote down says more than code and output.
    let is_note = |path: &Path| {
        path.extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("md"))
    };
    files.sort_by_cached_key(|(is_new, path)| Reverse((is_note(path), *is_new, when(path))));
    let project = (item.kind == Kind::Copies).then(|| Path::new(&item.project_path));
    let mut room = room;
    let files = files.iter().take(FILES);
    let files = files.filter_map(|(_, path)| read_file(folder, path, project, &mut room));
    Some(Inside {
        story,
        files: files.collect(),
        files_in_total,
    })
}

fn without_secrets(commit: String) -> String {
    if secrets::in_text(&commit) {
        "(left out)".into()
    } else {
        commit
    }
}

/// `None` for what is no file of this folder, such as a link that leads out of it.
fn read_file(
    folder: &Path,
    path: &Path,
    project: Option<&Path>,
    room: &mut usize,
) -> Option<Found> {
    // Before anything opens it, because a link can lead to another computer.
    if !stays_here(path) || !real_path(path)?.starts_with(real_path(folder)?) {
        return None;
    }
    let meta = path.symlink_metadata().ok().filter(|meta| meta.is_file())?;
    let inside = path.strip_prefix(folder).ok()?;
    let name = inside.to_string_lossy().replace('\\', "/");
    let in_project = project.map(|project| compare(path, &meta, &project.join(inside)));
    let found = Found {
        kilobytes: meta.len().div_ceil(1024),
        in_project,
        ..Found::default()
    };
    let (text, left_out) = if in_project == Some(InProject::Same) {
        (None, None)
    } else {
        match text_of(&name, path, &meta, project.is_none(), *room) {
            Ok(text) => {
                *room -= text.len().min(*room);
                (Some(text), None)
            }
            Err(why) => (None, Some(why)),
        }
    };
    Some(Found {
        name,
        text,
        left_out,
        ..found
    })
}

fn compare(path: &Path, own: &Metadata, other: &Path) -> InProject {
    let there = stays_here(other).then(|| other.symlink_metadata().ok());
    let Some(its) = there.flatten().filter(Metadata::is_file) else {
        return InProject::Missing;
    };
    let is_same = own.len() == its.len()
        && its.len() <= COMPARED
        && ![own, &its].into_iter().any(walk::is_only_online)
        && std::fs::read(path).is_ok_and(|own| std::fs::read(other).is_ok_and(|its| own == its));
    if is_same {
        InProject::Same
    } else {
        InProject::Different
    }
}

/// The beginning of a file.
fn text_of(
    name: &str,
    path: &Path,
    meta: &Metadata,
    is_scratch: bool,
    room: usize,
) -> Result<String, LeftOut> {
    if secrets::in_name(name) {
        return Err(LeftOut::MayHoldSecrets);
    }
    // Claude Code keeps the output of its helpers, which are chats too, in `tasks`.
    let is_chat = name.to_lowercase().ends_with(".jsonl")
        || is_scratch && name.split('/').any(|part| part == "tasks");
    if is_chat {
        return Err(LeftOut::Chat);
    }
    if walk::is_only_online(meta) {
        return Err(LeftOut::NoText);
    }
    let mut bytes = Vec::new();
    let file = File::open(path).map_err(|_| LeftOut::NoText)?;
    let limit = TEXT.min(room);
    if limit == 0 {
        return Err(LeftOut::NoRoom);
    }
    let read = file.take(limit as u64 + 1).read_to_end(&mut bytes);
    read.map_err(|_| LeftOut::NoText)?;
    let is_cut = bytes.len() > limit;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // The end can be in the middle of a character.
        Err(error) if is_cut && error.error_len().is_none() => {
            std::str::from_utf8(&bytes[..error.valid_up_to()]).map_err(|_| LeftOut::NoText)?
        }
        Err(_) => return Err(LeftOut::NoText),
    };
    if text.contains('\0') {
        return Err(LeftOut::NoText);
    }
    // Half of a key at the end would not look like one.
    let text = match text.rfind(char::is_whitespace) {
        Some(end) if is_cut => &text[..end],
        _ if is_cut => return Err(LeftOut::NoText),
        _ => text,
    };
    if secrets::in_text(text) {
        return Err(LeftOut::MayHoldSecrets);
    }
    let more = if is_cut { "\n(goes on)" } else { "" };
    Ok(format!("{text}{more}"))
}

#[cfg(test)]
mod tests;
