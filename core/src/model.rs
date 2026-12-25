//! What a scan and a cleanup report. The window shows exactly this and decides nothing itself.
//! `src/model.ts` mirrors these types; change both together.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Dependencies and build output that tools download or build again.
    Packages,
    /// Linked Git worktrees.
    Copies,
    /// Scratch folders, screenshots, and logs of AI apps, and what other programs left in the folder
    /// for temporary files.
    Temp,
    /// Local branches whose commits are all in the main branch.
    Branches,
    /// What tools downloaded and get again when they need it.
    Caches,
    /// What is in the Downloads folder.
    Downloads,
    /// What is in the Recycle Bin.
    Recycled,
    Chats,
}

impl Kind {
    /// Can be anything that a person has, so it is never named to an AI.
    pub fn is_private(self) -> bool {
        matches!(self, Kind::Downloads | Kind::Recycled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum App {
    T3,
    Claude,
    Codex,
    OpenCode,
}

/// Why an item has to stay. The window has one sentence for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Keep {
    /// Changes that were never committed.
    Edits,
    /// Changes that `git status` is told to hide.
    HiddenEdits,
    /// Commits that no branch holds.
    LooseCommits,
    /// A link in another folder leads into it, so something else would break.
    Linked,
    /// A merge, rebase, or similar that was never finished.
    Unfinished,
    /// Another Git project or a submodule inside.
    InnerProject,
    Locked,
    /// A file changed minutes ago, so an agent may be working there.
    Busy,
    /// Git no longer knows this folder, so nothing proves its work is saved.
    Unknown,
    /// Only the owning app can remove it safely.
    OnlyInApp,
    /// A check failed.
    Unchecked,
    /// Found while cleaning: it is not what the scan saw any more.
    Changed,
    /// Found while cleaning: a program has a file in it open.
    InUse,
    /// Found while cleaning: the Recycle Bin cannot take it without losing something.
    BinFull,
    /// Found while cleaning: it does not even fit in an empty Recycle Bin.
    TooBig,
    /// Found while cleaning: this drive has no Recycle Bin that can take it.
    NoBin,
    /// Found while cleaning: Git did not agree to remove it.
    Refused,
    /// Found while cleaning: something went wrong. Part of it can be gone.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Its number in this scan. The window asks to clean numbers, never paths.
    pub id: u32,
    pub kind: Kind,
    /// The row: a folder, a branch, or a month. A copy has the name of its branch.
    pub name: String,
    /// The name of the copy that these packages are in.
    pub copy: Option<String>,
    /// The heading the row belongs to: a project, an app, the folder that something in the Recycle
    /// Bin was in, or a key such as `installers` that the window has a name for.
    pub project: String,
    /// Tells apart two projects with the same name.
    pub project_path: String,
    /// The folder to open. In the Recycle Bin a name that says nothing to a person, who knows it
    /// by `project_path` and `name`.
    pub path: String,
    /// Never counts bytes that another item already counts.
    pub bytes: u64,
    /// Files Git does not have (copies), conversations (chats), or files (temp).
    pub count: u32,
    /// Files that may exist nowhere else, so a person has to choose the item by itself. In a copy:
    /// files that nobody added to Git or told it to ignore. In packages: what no tool can make
    /// again, such as finished releases. In Downloads: all but installers. In the Recycle Bin: Git
    /// projects.
    pub new_files: u32,
    /// For copies the files Git does not have, new ones first, and never more than a person would
    /// read. For packages and in the Recycle Bin all new ones. Relative to `path`, names only, never contents.
    pub extras: Vec<String>,
    /// Milliseconds since 1970. In the Recycle Bin: when it was deleted.
    pub last_changed: Option<u64>,
    /// For packages: when anything in their checkout last changed, all its packages included.
    /// They stay as old as their installation, also in a project that somebody runs every day.
    pub project_changed: Option<u64>,
    /// In the Recycle Bin: the newest date in it, which `last_changed` does not say there. Only
    /// shows whether it is still the same, so the window does not get it.
    #[serde(skip)]
    pub newest: Option<u64>,
    pub app: Option<App>,
    /// `None` means it can be cleaned.
    pub keep: Option<Keep>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum Event {
    /// Sent a few times a second while folders are read.
    Progress {
        folders: u64,
    },
    /// Sent after the folders, while Git checks one project after another.
    Checking {
        done: u32,
        total: u32,
    },
    /// Sent once, after the folders.
    Space {
        space: Space,
    },
    Items {
        items: Vec<Item>,
    },
    Done {
        summary: Summary,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum CleanEvent {
    /// Sent a few times a second before the first item, while an old list is compared with the PC.
    Looking { folders: u64 },
    /// That is over, and the first item is next.
    Looked,
    /// One item is finished: gone, or kept with the reason.
    Cleaned { result: Cleaned },
    /// Free space before and after the cleanup, and what is in the Recycle Bin now. `None` if that
    /// could not be read.
    Done {
        before: Vec<Drive>,
        drives: Vec<Drive>,
        recycled: Option<Vec<Item>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleaned {
    pub id: u32,
    /// Bytes that are free now.
    pub freed: u64,
    /// Bytes that are free once the Recycle Bin is emptied.
    pub binned: u64,
    /// `None` means it is gone.
    pub keep: Option<Keep>,
    /// Where the folder is now, if it could not go back to its old place.
    pub left: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Folders that could not be read.
    pub unreadable: Vec<String>,
}

/// Where the space on the scanned drives went. Without Windows, installed programs, and the Recycle
/// Bin, which a scan does not read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    /// How old a new file can be.
    pub days: u32,
    /// Files that arrived in this time and are still here. Not how much a drive filled up: a new
    /// file can take the place of an old one, and one that only grew does not count.
    pub new_bytes: u64,
    pub new: Vec<Spot>,
    pub bytes: u64,
    pub biggest: Vec<Spot>,
}

/// One place that takes up much space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    /// The biggest folders in it, with their path from there. Not all of them.
    pub parts: Vec<Part>,
    pub hint: Option<Hint>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub name: String,
    pub bytes: u64,
}

/// What only its own app can make smaller. The window has words for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Hint {
    Docker,
    Linux,
    Android,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub name: String,
    pub free: u64,
    pub total: u64,
}
