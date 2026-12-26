//! What the window shows about programs. It gets names and numbers, never a command line.
//! `src/programs-model.ts` mirrors these types; change both together.

use serde::Serialize;

use crate::model::App;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    /// A browser of an agent that keeps nothing of a person.
    Browser,
    /// Shows a project on this PC while somebody works on it.
    Server,
}

/// Why a program stays. The window has one sentence for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stays {
    /// Somebody is connected to it, or was a moment ago, or it is connected to another computer.
    Connected,
    /// It started not long ago.
    New,
    /// It has a window that a person can see.
    Window,
    /// The chat that started it did something not long ago.
    ChatInUse,
    /// Another open chat works in the same project.
    OtherChat,
    /// Another program of the same chat has to stay, and it may need this one.
    Together,
    /// It uses the processor or writes files.
    Working,
    /// A check failed.
    Unchecked,
    /// Found while stopping: it is not what the person saw any more.
    Changed,
    /// Found while stopping: Windows did not allow it, or a part of it still runs.
    Refused,
}

/// One row: a server, or all test browsers of one project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// Its number in this look. The window asks to stop numbers.
    pub id: u32,
    pub what: What,
    /// How many programs of this kind the row stands for. What they started themselves is
    /// counted in `memory` only.
    pub count: u32,
    pub app: App,
    pub project: Option<String>,
    /// For a server: what it runs, such as `vite` or `server.js`.
    pub runs: Option<String>,
    /// For a server: where a browser finds it on this PC.
    pub ports: Vec<u16>,
    /// Bytes of memory that are free once it is stopped.
    pub memory: u64,
    /// When the oldest one started, in milliseconds since 1970.
    pub started: u64,
    /// When its chat last did something, in milliseconds since 1970.
    pub chat_used: Option<u64>,
    /// It has a window. A person has to check that nobody uses it, so "Stop all" leaves it out.
    pub look_first: bool,
    /// `None` means that a person may stop it.
    pub stays: Option<Stays>,
}

/// An AI app that is open, with everything it started. Only the app can end those.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenApp {
    pub app: App,
    pub memory: u64,
    /// The programs that hold most of the memory, by file name, with how many there are.
    pub most: Vec<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub rows: Vec<Row>,
    pub apps: Vec<OpenApp>,
}

/// What became of one row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopped {
    pub id: u32,
    pub count: u32,
    pub memory: u64,
    /// Why the rest of the row still runs.
    pub stays: Option<Stays>,
}
