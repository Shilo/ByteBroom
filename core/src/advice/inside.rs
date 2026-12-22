//! What a full review gets to read: the files that a delete would lose, because Git does not have
//! them, and what the work was about. Files that may hold a secret are only named.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::{File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use serde::Serialize;

use super::names::Names;
use super::{chats, secrets};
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
/// About what naming one of them takes, in characters.
const FILE_NAME: usize = 100;
/// Characters of one file. The beginning says what it is.
const TEXT: usize = 4_000;
/// Characters of all items together, which is about 250,000 tokens.
const ALL_TEXT: usize = 900_000;
const ITEM_TEXT: usize = 40_000;
/// How much of one item is compared with the project.
const COMPARED: u64 = 200 << 20;
/// Bytes that are only read to see whether a secret starts in the text before them.
const AHEAD: usize = 200;
/// What a browser keeps in the folder of its data.
const BROWSER: [&str; 6] = [
    "Local State",
    "DevToolsActivePort",
    "cookies.sqlite",
    "Default/Preferences",
    "Default/Local Storage",
    "Default/Cache",
];

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inside {
    #[serde(flatten)]
    pub story: Option<Story>,
    pub files: Vec<Found>,
    /// Those that would be lost.
    pub files_in_total: usize,
    /// The main folder of the project has the same files, so nothing of them is lost.
    #[serde(skip_serializing_if = "is_zero")]
    pub files_also_in_project: usize,
}

fn is_zero(number: &usize) -> bool {
    *number == 0
}

impl Inside {
    /// Files whose text is there.
    pub fn read(&self) -> usize {
        self.files.iter().filter(|file| file.text.is_some()).count()
    }

    /// Files that would be lost but whose text is not there.
    pub fn unread(&self) -> usize {
        self.files_in_total - self.read()
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub name: String,
    pub kilobytes: u64,
    /// About the main folder of the project. Only for copies, and only if it is clear.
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
    Different,
    Missing,
}

/// Why the text of a file is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LeftOut {
    MayHoldSecrets,
    /// What somebody wrote with an AI app, or its own files.
    Chat,
    NoText,
    NoRoom,
}

/// Reads all items, by their number. An item that cannot be read is missing, and the AI then only
/// knows what a quick review tells. A stop leaves out the rest.
pub fn read(items: &[Item], names: &Names, stop: &AtomicBool) -> HashMap<u32, Inside> {
    let git = Git::find();
    let is_package = |item: &&Item| item.kind == Kind::Packages;
    let packages = items.iter().filter(is_package);
    let packages: HashSet<PathBuf> = packages.map(|item| PathBuf::from(&item.path)).collect();
    let with_text = items.iter().filter(|item| may_read(item)).count();
    let reader = Reader {
        git,
        packages,
        names,
        room: (ALL_TEXT / with_text.max(1)).min(ITEM_TEXT),
        stop,
    };
    let all = at_once(READERS, items, |item| Some((item.id, reader.item(item)?)));
    all.into_iter().flatten().collect()
}

struct Reader<'a> {
    git: Git,
    /// Those that are items of their own.
    packages: HashSet<PathBuf>,
    names: &'a Names,
    /// Characters of one item.
    room: usize,
    stop: &'a AtomicBool,
}

/// Logs of T3 Code can hold parts of chats, and the data of a test browser holds sign-ins.
fn may_read(item: &Item) -> bool {
    item.kind == Kind::Copies || item.kind == Kind::Temp && item.app == Some(App::Claude)
}

impl Reader<'_> {
    fn item(&self, item: &Item) -> Option<Inside> {
        let folder = Path::new(&item.path);
        // Something else can have taken its place since the scan.
        let is_link = folder.symlink_metadata().ok()?.is_symlink();
        if self.stop.load(SeqCst) || is_link {
            return None;
        }
        match item.kind {
            Kind::Branches => self.branch(item, folder),
            Kind::Copies => self.copy(item, folder),
            Kind::Temp if may_read(item) => self.scratch(folder),
            _ => None,
        }
    }

    fn branch(&self, item: &Item, folder: &Path) -> Option<Inside> {
        let repo = self.git.open(folder.into());
        let commit = self.names.message(&repo.last_commit(&item.name).ok()??);
        let story = Story {
            work_is_in_main_branch: Some(true),
            commits: vec![commit],
            changed_files: Vec::new(),
        };
        Some(Inside {
            story: Some(story),
            ..Inside::default()
        })
    }

    fn copy(&self, item: &Item, folder: &Path) -> Option<Inside> {
        let repo = self.git.open(folder.into());
        let state = repo.state(&repo.place().ok()?).ok()?;
        let mut files = Vec::new();
        for path in &state.extras {
            let is_new = state.untracked.has(&path.to_lowercase());
            let full: PathBuf = folder.join(path).components().collect();
            if !path.ends_with('/') {
                files.push((is_new, full));
            } else if !self.packages.contains(&full) {
                walk::visit_files(&full, &self.packages, |file| {
                    files.push((is_new, file.path()));
                });
            }
        }
        let project = Path::new(&item.project_path);
        let story = repo.story().ok().map(|story| self.told(story));
        let room = self.room.saturating_sub(length(&story));
        Some(Inside {
            story,
            ..self.files(folder, files, Some(project), room)?
        })
    }

    fn scratch(&self, folder: &Path) -> Option<Inside> {
        let mut files = Vec::new();
        walk::visit_files(folder, &self.packages, |file| {
            files.push((true, file.path()));
        });
        self.files(folder, files, None, self.room)
    }

    /// Takes at most about half of the room, but always tells the newest commit.
    fn told(&self, story: Story) -> Story {
        let mut room = self.room / 2;
        let mut fits = |text: &String| {
            let fits = length(text) <= room;
            room = room.saturating_sub(length(text));
            fits
        };
        let mut commits = story.commits.iter().map(|text| self.names.message(text));
        let newest = commits.next().inspect(|text| {
            fits(text);
        });
        let commits = newest.into_iter().chain(commits.take_while(&mut fits));
        Story {
            commits: commits.collect(),
            changed_files: story
                .changed_files
                .iter()
                .map(|name| self.names.name(name))
                .take_while(&mut fits)
                .collect(),
            ..story
        }
    }

    /// `files` say whether they are new, so that nobody told Git to leave them out. `None` after a
    /// stop.
    fn files(
        &self,
        folder: &Path,
        mut files: Vec<(bool, PathBuf)>,
        project: Option<&Path>,
        room: usize,
    ) -> Option<Inside> {
        let files_in_total = files.len();
        // That says nothing about the work, and holds sign-ins.
        let browser = |path: &Path| {
            path.ancestors().find_map(|at| {
                let sign = BROWSER.iter().find(|sign| at.ends_with(sign))?;
                let up = Path::new(sign).components().count();
                at.ancestors().nth(up).map(Path::to_path_buf)
            })
        };
        let browsers: HashSet<_> = files.iter().filter_map(|(_, path)| browser(path)).collect();
        let of_browser = |path: &Path| path.ancestors().any(|at| browsers.contains(at));
        files.retain(|(_, path)| !of_browser(path));

        let when = |path: &Path| path.symlink_metadata().ok().and_then(|meta| changed(&meta));
        // What a person wrote down says more than code and output.
        let is_note = |path: &Path| {
            path.extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("md"))
        };
        files.sort_by_cached_key(|(is_new, path)| Reverse((is_note(path), *is_new, when(path))));

        // Names first. They take little room, and each can be the one that matters.
        let most = FILES.min(room / FILE_NAME / 4).max(1);
        let mut room = room.saturating_sub(most * FILE_NAME);
        let mut left_to_compare = COMPARED;
        let mut found = Vec::new();
        let mut files_also_in_project = 0;
        let real_folder = real_path(folder)?;
        for (_, path) in files {
            if self.stop.load(SeqCst) {
                return None;
            }
            // The others still count, and may not be lost.
            let is_full = found.len() == most;
            if is_full && project.is_none() {
                break;
            }
            // Before anything opens it, because a link can lead to another computer.
            let is_inside = || real_path(&path).is_some_and(|path| path.starts_with(&real_folder));
            if !stays_here(&path) || !is_inside() {
                continue;
            }
            let meta = path.symlink_metadata().ok().filter(Metadata::is_file);
            let (Some(meta), Ok(name)) = (meta, path.strip_prefix(folder)) else {
                continue;
            };
            let compared = project
                .map(|project| compare(&path, &meta, &project.join(name), &mut left_to_compare));
            if compared == Some(Compared::Same) {
                files_also_in_project += 1;
            } else if !is_full {
                found.push(self.file(name, &path, &meta, compared, &mut room));
            }
        }
        Some(Inside {
            story: None,
            files: found,
            files_in_total: files_in_total - files_also_in_project,
            files_also_in_project,
        })
    }

    /// `compared` is there for a copy.
    fn file(
        &self,
        name: &Path,
        path: &Path,
        meta: &Metadata,
        compared: Option<Compared>,
        room: &mut usize,
    ) -> Found {
        let name = name.to_string_lossy().replace('\\', "/");
        let text = text_of(&name, path, meta, compared.is_none(), *room);
        let text = text.map(|text| self.names.text(&text).into_owned());
        *room = room.saturating_sub(text.as_ref().map_or(0, length));
        Found {
            name: self.names.name(&name),
            kilobytes: meta.len().div_ceil(1024),
            in_project: match compared {
                Some(Compared::Different) => Some(InProject::Different),
                Some(Compared::Missing) => Some(InProject::Missing),
                _ => None,
            },
            left_out: text.as_ref().err().copied(),
            text: text.ok(),
        }
    }
}

/// What this takes in the question.
fn length(value: &impl Serialize) -> usize {
    serde_json::to_string(value).map_or(0, |text| text.len())
}

#[derive(PartialEq, Eq)]
enum Compared {
    Same,
    Different,
    Missing,
    /// Too much to read.
    Unclear,
}

/// `room` is how much may still be read.
fn compare(path: &Path, own: &Metadata, other: &Path, room: &mut u64) -> Compared {
    let there = stays_here(other).then(|| other.symlink_metadata().ok());
    let Some(its) = there.flatten().filter(Metadata::is_file) else {
        return Compared::Missing;
    };
    if own.len() != its.len() {
        return Compared::Different;
    }
    if own.len() > *room || [own, &its].into_iter().any(walk::is_only_online) {
        return Compared::Unclear;
    }
    *room -= own.len();
    match (std::fs::read(path), std::fs::read(other)) {
        (Ok(own), Ok(its)) if own == its => Compared::Same,
        (Ok(_), Ok(_)) => Compared::Different,
        _ => Compared::Unclear,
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
    if chats::in_name(name, is_scratch) {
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
    let read = file.take((limit + AHEAD) as u64).read_to_end(&mut bytes);
    read.map_err(|_| LeftOut::NoText)?;
    let is_cut = bytes.len() > limit;
    let whole = decode(&bytes, is_cut).filter(|text| !text.contains('\0'));
    let whole = whole.ok_or(LeftOut::NoText)?;
    if secrets::in_text(&whole) {
        return Err(LeftOut::MayHoldSecrets);
    }
    if chats::in_text(&whole) {
        return Err(LeftOut::Chat);
    }
    let text = decode(&bytes[..limit.min(bytes.len())], is_cut).ok_or(LeftOut::NoText)?;
    // Half of a key at the end would not look like one. Some languages have no spaces.
    let end = |(at, c): (usize, char)| (!c.is_ascii_graphic()).then_some(at + c.len_utf8());
    let text = match text.char_indices().rev().find_map(end) {
        Some(end) if is_cut => text[..end].trim_end(),
        _ if is_cut => return Err(LeftOut::NoText),
        _ => &text,
    };
    let more = if is_cut { "\n(goes on)" } else { "" };
    Ok(format!("{text}{more}"))
}

/// `None` for what is no text.
fn decode(bytes: &[u8], is_cut: bool) -> Option<String> {
    // PowerShell writes these.
    let wide = |from: fn([u8; 2]) -> u16| {
        let (units, _) = bytes[2..].as_chunks();
        let units: Vec<_> = units.iter().copied().map(from).collect();
        String::from_utf16_lossy(&units)
    };
    if bytes.starts_with(&[0xff, 0xfe]) {
        return Some(wide(u16::from_le_bytes));
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return Some(wide(u16::from_be_bytes));
    }
    let text = match std::str::from_utf8(bytes) {
        // The end can be in the middle of a character.
        Err(error) if is_cut && error.error_len().is_none() => {
            std::str::from_utf8(&bytes[..error.valid_up_to()])
        }
        text => text,
    };
    text.ok().map(str::to_owned)
}

#[cfg(test)]
mod tests;
