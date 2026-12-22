//! Conversations. No database is opened, and no chat text is read.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use super::copies::{join_headings, project_of};
use super::{
    CLAUDE, CODEX, Found, OPEN_CODE, Places, T3, busy_or_unchecked, claude, for_each, item, name,
    real, text,
};
use crate::model::{App, Item, Keep, Kind};
use crate::walk::{self, Size};

pub fn chats(places: &Places) -> Found {
    let home = real(&places.home);
    let mut found = Found::default();
    claude_chats(&mut found, &home);
    codex_sessions(&mut found, &home.join(".codex").join("sessions"));
    codex_archive(&mut found, &home.join(".codex").join("archived_sessions"));

    let data = home.join(".t3").join("userdata");
    // Also `state.sqlite`, the database of older versions.
    database(&mut found, App::T3, T3, &data, |file| {
        file.starts_with("state") && file.contains(".sqlite")
    });
    let data = home.join(".local").join("share").join("opencode");
    database(&mut found, App::OpenCode, OPEN_CODE, &data, |file| {
        file.starts_with("opencode") && file.contains(".db")
    });
    found
}

fn claude_chats(found: &mut Found, home: &Path) {
    let root = claude::projects_root(home);
    let folders = found.folders(&root);
    for part in for_each(&folders, |folder| claude_project(home, &root, folder)) {
        found.add(part);
    }
    join_headings(home, &mut found.items);
}

fn claude_project(home: &Path, root: &Path, folder: &Path) -> Found {
    let mut found = Found::default();
    // Only what is known to be a chat. What Claude Code remembers about a project is here too,
    // and must never be deleted.
    let mut size = Size::default();
    for entry in found.list(folder) {
        let name = entry.file_name().to_string_lossy().into_owned();
        match entry.metadata() {
            Ok(meta) if meta.is_file() && name.ends_with(".jsonl") => size.add_file(&meta),
            Ok(meta) if meta.is_dir() && claude::is_session(&name) => {
                size.add(walk::measure(&entry.path(), &HashSet::new()));
            }
            Ok(_) => {}
            Err(_) => size.unreadable.push(entry.path()),
        }
    }
    found.unreadable.extend_from_slice(&size.unreadable);
    if size.files == 0 {
        return found;
    }
    let sessions = claude::sessions(&mut found, folder);
    let (row, project, project_path) = match claude::working_folder(folder, &sessions) {
        Some(worked_in) => {
            let (project, path) = project_of(home, &worked_in);
            (name(&worked_in), project, text(&path))
        }
        None => (name(folder), CLAUDE.into(), text(root)),
    };
    found.items.push(Item {
        name: row,
        project,
        project_path,
        count: count(sessions.len()),
        keep: busy_or_unchecked(&size),
        ..item(Kind::Chats, App::Claude, folder, &size)
    });
    found
}

/// `sessions/2026/12/22/rollout-<time>-<conversation>.jsonl.zst`
fn codex_sessions(found: &mut Found, root: &Path) {
    for year in found.folders(root) {
        for month in found.folders(&year) {
            let size = walk::measure(&month, &HashSet::new());
            found.unreadable.extend_from_slice(&size.unreadable);
            if size.files == 0 {
                continue;
            }
            let mut conversations = HashSet::new();
            for day in found.folders(&month) {
                for file in found.list(&day) {
                    conversations.extend(conversation(&file.file_name().to_string_lossy()));
                }
            }
            let row = format!("{}-{}", name(&year), name(&month));
            let item = codex_item(row, root, &month, &size, conversations.len());
            found.items.push(item);
        }
    }
}

/// The archive is one flat folder, so the month comes from the file names.
fn codex_archive(found: &mut Found, root: &Path) {
    let mut months = BTreeMap::<String, (Size, HashSet<String>)>::new();
    for file in found.list(root) {
        let file_name = file.file_name().to_string_lossy().into_owned();
        if let (Some(id), Some(month)) = (conversation(&file_name), file_name.get(8..15))
            && let Ok(meta) = file.metadata()
            && meta.is_file()
        {
            let (size, conversations) = months.entry(month.to_string()).or_default();
            size.add_file(&meta);
            conversations.insert(id);
        }
    }
    for (month, (size, conversations)) in months {
        let row = format!("{} {month}", name(root));
        let item = codex_item(row, root, root, &size, conversations.len());
        found.items.push(item);
    }
}

fn codex_item(row: String, root: &Path, path: &Path, size: &Size, conversations: usize) -> Item {
    Item {
        name: row,
        project: CODEX.into(),
        project_path: root.parent().map(text).unwrap_or_default(),
        count: count(conversations),
        keep: busy_or_unchecked(size),
        ..item(Kind::Chats, App::Codex, path, size)
    }
}

/// The ID in `rollout-2026-12-22T01-15-00-<id>.jsonl`. A long conversation has more files,
/// which add `_<another id>`.
fn conversation(file: &str) -> Option<String> {
    let id = file.strip_prefix("rollout-")?.get(20..56)?;
    claude::is_session(id).then(|| id.to_string())
}

/// One row for an app that keeps all chats in a database. The file's size is all we look at.
fn database(found: &mut Found, app: App, label: &str, data: &Path, part: fn(&str) -> bool) {
    let mut size = Size::default();
    for file in found.list(data) {
        if part(&file.file_name().to_string_lossy())
            && let Ok(meta) = file.metadata()
            && meta.is_file()
        {
            size.add_file(&meta);
        }
    }
    if size.files > 0 {
        found.items.push(Item {
            name: label.into(),
            project: label.into(),
            project_path: text(data),
            // Only the database knows how many.
            count: 0,
            keep: Some(Keep::OnlyInApp),
            ..item(Kind::Chats, app, data, &size)
        });
    }
}

fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Home, set_age};
    use super::*;
    use std::fs;
    use std::time::Duration;

    const ONE: &str = "0a1b2c3d-0000-4000-8000-000000000001";
    const TWO: &str = "0a1b2c3d-0000-4000-8000-000000000002";

    fn encoded(path: &Path) -> String {
        text(path).replace(|c: char| !c.is_ascii_alphanumeric(), "-")
    }

    #[test]
    fn groups_claude_chats_by_project() {
        let home = Home::new();
        let app = home.places.home.join("code_1").join("my.app");
        let copy = home.places.home.join(".t3").join("worktrees");
        let copy = copy.join("my.app").join("copy-1");
        for (folder, id) in [(&app, ONE), (&app, TWO), (&copy, ONE)] {
            let project = format!(".claude/projects/{}", encoded(folder));
            home.transcript(&format!("{project}/{id}.jsonl"), folder);
            home.file(&format!("{project}/{id}/subagents/agent-1.jsonl"), 1000);
        }

        let mut items = chats(&home.places).items;
        items.sort_by_key(|i| i.count);

        assert_eq!(items.len(), 2);
        // The copy joins the heading of the one project with its name.
        for item in &items {
            assert_eq!(item.project, "my.app");
            assert_eq!(item.project_path, text(&app));
        }
        assert_eq!((items[0].name.as_str(), items[0].count), ("copy-1", 1));
        assert_eq!((items[1].name.as_str(), items[1].count), ("my.app", 2));
        assert!(items[1].bytes > 2000);
    }

    #[test]
    fn never_counts_memory() {
        let home = Home::new();
        home.file(&format!(".claude/projects/C--a/{ONE}.jsonl"), 10);
        home.file(".claude/projects/C--a/memory/MEMORY.md", 1000);
        home.file(".claude/projects/C--b/memory/MEMORY.md", 1000);

        let items = chats(&home.places).items;

        assert_eq!(items.len(), 1);
        // No working folder in the transcript, so the folder name has to do.
        assert_eq!((items[0].name.as_str(), items[0].bytes), ("C--a", 10));
        assert_eq!(items[0].project, CLAUDE);
    }

    #[test]
    fn counts_only_files_that_belong_to_chats() {
        let home = Home::new();
        home.file(".claude/projects/C--a/Memory/notes.md", 1000);
        home.file(".claude/projects/C--a/notes.md", 1000);
        assert!(chats(&home.places).items.is_empty());

        home.file(&format!(".claude/projects/C--a/{ONE}/subagents/x"), 10);
        home.file(".claude/projects/C--a/agent-a160c6609ae5448e6.jsonl", 5);
        let items = chats(&home.places).items;
        assert_eq!((items[0].bytes, items[0].count), (15, 0));
    }

    #[test]
    fn groups_codex_chats_by_month() {
        let home = Home::new();
        let file = |id: &str| format!("rollout-2026-11-05T01-02-03-{id}.jsonl.zst");
        home.file(&format!(".codex/sessions/2026/11/05/{}", file(ONE)), 10);
        let second_part = file(&format!("{ONE}_{TWO}"));
        home.file(&format!(".codex/sessions/2026/11/06/{second_part}"), 10);
        home.file(&format!(".codex/archived_sessions/{}", file(TWO)), 5);

        let items = chats(&home.places).items;

        let rows: Vec<_> = items
            .iter()
            .map(|i| (i.name.as_str(), i.bytes, i.count))
            .collect();
        assert_eq!(
            rows,
            [("2026-11", 20, 1), ("archived_sessions 2026-11", 5, 1)]
        );
        assert!(items.iter().all(|i| i.project == CODEX && i.keep.is_none()));
    }

    #[test]
    fn keeps_a_chat_that_is_still_going() {
        let home = Home::new();
        let chat = home.file(&format!(".claude/projects/C--a/{ONE}.jsonl"), 1);
        set_age(&chat, Duration::from_secs(60));
        assert_eq!(chats(&home.places).items[0].keep, Some(Keep::Busy));
    }

    #[test]
    fn shows_database_sizes_only() {
        let home = Home::new();
        home.file(".t3/userdata/statev2.sqlite", 100);
        home.file(".t3/userdata/statev2.sqlite-wal", 20);
        home.file(".t3/userdata/server-owner.sqlite", 7);
        home.file(".t3/userdata/settings.json", 7);
        home.file(".local/share/opencode/opencode.db", 30);
        home.file(".local/share/opencode/opencode.db-wal", 4);
        fs::create_dir_all(home.places.home.join(".local/share/opencode/snapshot")).unwrap();

        let items = chats(&home.places).items;

        let rows: Vec<_> = items.iter().map(|i| (i.name.as_str(), i.bytes)).collect();
        assert_eq!(rows, [("T3 Code", 120), ("OpenCode", 34)]);
        assert!(items.iter().all(|i| i.keep == Some(Keep::OnlyInApp)));
    }
}
