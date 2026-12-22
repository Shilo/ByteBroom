//! Folders that belong to AI apps: copies they made, temporary files, and chats.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::model::{App, Item};

/// Where this user's folders are. Tests pass throwaway ones.
#[derive(Clone, Debug)]
pub struct Places {
    pub home: PathBuf,
    pub temp: PathBuf,
}

/// What the Git scan already knows, so that no byte is counted twice.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// Every folder that holds a `.git`.
    pub checkouts: Vec<PathBuf>,
    /// Folders that other items already count: packages and copies.
    pub counted: HashSet<PathBuf>,
}

/// Items, and folders that could not be read.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub items: Vec<Item>,
    pub unreadable: Vec<PathBuf>,
}

/// The app that made the copy at this path, judged by where it is.
pub fn maker(_places: &Places, _copy: &Path) -> Option<App> {
    None
}

/// Folders where an app keeps its copies, but with no `.git`, so nothing proves their work is saved.
pub fn forgotten(_places: &Places, _known: &Known) -> Found {
    Found::default()
}

pub fn temp(_places: &Places, _known: &Known) -> Found {
    Found::default()
}

pub fn chats(_places: &Places) -> Found {
    Found::default()
}
