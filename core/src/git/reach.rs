//! Which files Git would open for a folder. A downloaded project can point Git at another computer.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{Answer, Failed};
use crate::reach::{is_network, stays_here};

/// How far Git follows from one store of objects to the next.
const STORES: u32 = 5;

/// Fails if Git could reach another computer from this folder, or if that is not clear.
/// The folder is a checkout, or Git's own folder.
pub fn check(folder: &Path) -> Answer<()> {
    // Git would look for a repository further up, and a semicolon breaks the limit set for that.
    if folder.to_string_lossy().contains(';') {
        return Err(Failed);
    }
    let dot_git = folder.join(".git");
    here(&dot_git)?;
    if dot_git.is_dir() {
        repository(&dot_git)?;
    } else {
        let text = read(&dot_git)?;
        if let Some(path) = text.strip_prefix("gitdir:") {
            repository(&named(folder, path)?)?;
        }
    }
    repository(folder)
}

fn repository(own: &Path) -> Answer<()> {
    // Without it, Git looks at nothing else in here.
    if own.join("HEAD").symlink_metadata().is_err() {
        return Ok(());
    }
    here(&own.join("HEAD"))?;
    let shared = named(own, &read(&own.join("commondir"))?)?;
    for folder in [own, &shared] {
        for file in ["config", "config.worktree"] {
            settings(&read(&folder.join(file))?)?;
        }
    }
    objects(&shared.join("objects"), STORES)?;

    // Git and ByteBroom compare the folders of all copies with the one they look for.
    let copies = shared.join("worktrees");
    here(&copies)?;
    let mut folders = vec![own.to_path_buf()];
    match std::fs::read_dir(&copies) {
        Ok(entries) => folders.extend(entries.flatten().map(|entry| entry.path())),
        Err(error) if is_missing(&error) => {}
        Err(_) => return Err(Failed),
    }
    for folder in folders {
        let copy = std::fs::read(folder.join("gitdir")).unwrap_or_default();
        if is_network(String::from_utf8_lossy(&copy).trim()) {
            return Err(Failed);
        }
    }
    Ok(())
}

/// Objects can also be in the stores of other repositories.
fn objects(store: &Path, more: u32) -> Answer<()> {
    here(store)?;
    for line in read(&store.join("info/alternates"))?.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // A quoted path can spell a slash as a number.
        if more == 0 || line.starts_with('"') {
            return Err(Failed);
        }
        objects(&named(store, line)?, more - 1)?;
    }
    Ok(())
}

/// Git's settings can name files. They can also include other settings, which could name more.
fn settings(text: &str) -> Answer<()> {
    let text = text
        .replace("\\\r\n", "")
        .replace("\\\n", "")
        .replace('"', "")
        .replace(r"\\", r"\")
        .to_lowercase();
    // Not worth a real parser: a line that only looks like a network path is refused too.
    let leaves = |line: &str| {
        line.match_indices('=').any(|(at, _)| {
            let value = line[at + 1..].trim_start();
            let path = value.trim_start_matches(":(optional)");
            is_network(path)
                || value
                    .split_once("://")
                    .is_some_and(|(_, path)| is_network(path))
        })
    };
    if text.contains("[include") || text.lines().any(leaves) {
        Err(Failed)
    } else {
        Ok(())
    }
}

/// The path that a file in `base` names.
fn named(base: &Path, text: &str) -> Answer<PathBuf> {
    let path = text.trim();
    if is_network(path) {
        return Err(Failed);
    }
    let path = base.join(path);
    here(&path)?;
    Ok(path)
}

/// A missing file is empty.
fn read(file: &Path) -> Answer<String> {
    here(file)?;
    match std::fs::read(file) {
        Ok(text) => Ok(String::from_utf8_lossy(&text).into_owned()),
        Err(error) if is_missing(&error) => Ok(String::new()),
        Err(_) => Err(Failed),
    }
}

fn is_missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn here(path: &Path) -> Answer<()> {
    if stays_here(path) {
        Ok(())
    } else {
        Err(Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_network_paths_in_settings() {
        for text in [
            "[core]\n\tworktree = //pc/x",
            "[core] worktree=\"//pc/x\"",
            "[core]\nexcludesFile = \\\\\\\\pc\\\\x",
            "[core]\nexcludesFile = /\\\n/pc/x",
            "[core]\nexcludesFile = \"/\"/pc/x",
            "[core]\nattributesFile = :(optional)//pc/x",
            "[extensions]\nrefStorage = files:////pc/x",
            "[Include]\npath = x",
            "[includeIf \"gitdir:x\"]\npath = x",
        ] {
            assert!(settings(text).is_err(), "{text}");
        }
        let usual = "[core]\n\tworktree = ../x\n\texcludesFile = C:\\\\Users\\\\x\n\
            [remote \"origin\"]\n\turl = https://example.com/x.git\n\tfetch = +refs/heads/*:refs/x/*\n";
        assert!(settings(usual).is_ok());
    }
}
