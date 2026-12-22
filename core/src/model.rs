//! What a scan reports. The window shows exactly this and decides nothing itself.
//! `src/model.ts` mirrors these types; change both together.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Dependencies and build output that tools download or build again.
    Packages,
    /// Linked Git worktrees.
    Copies,
    /// Scratch folders, screenshots, and logs of AI apps.
    Temp,
    /// Local branches whose commits are all in the main branch.
    Branches,
    Chats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub kind: Kind,
    /// The row: a folder, a branch, or a month. A copy has the name of its branch.
    pub name: String,
    /// The name of the copy that these packages are in.
    pub copy: Option<String>,
    /// The heading the row belongs to: a project or an app.
    pub project: String,
    /// Tells apart two projects with the same name.
    pub project_path: String,
    /// The folder to open.
    pub path: String,
    /// Never counts bytes that another item already counts.
    pub bytes: u64,
    /// Files Git does not have (copies), conversations (chats), or files (temp).
    pub count: u32,
    /// The first few files Git does not have, relative to `path`. Names only, never contents.
    pub extras: Vec<String>,
    /// Milliseconds since 1970.
    pub last_changed: Option<u64>,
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
    Items {
        items: Vec<Item>,
    },
    Done {
        summary: Summary,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub drives: Vec<Drive>,
    /// Folders that could not be read.
    pub unreadable: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub name: String,
    pub free: u64,
}
