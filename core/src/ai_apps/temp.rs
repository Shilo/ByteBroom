//! Scratch folders, screenshots, logs, and what test browsers left. Only places where an app itself
//! deletes old files.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

use super::copies::{join_headings, project_of};
use super::{
    CLAUDE, Found, Known, Places, T3, busy_or_unchecked, claude, for_each, inside, item, name,
    real, same, text,
};
use crate::clean::set_aside::first_name;
use crate::model::{App, Item, Keep, Kind};
use crate::walk::tree::{Tree, is_repository};
use crate::walk::{self, Size};

/// T3 Code makes these once and then expects them.
const T3_FOLDERS: [&str; 2] = ["browser-artifacts", "logs"];

pub fn temp(places: &Places, known: &Known) -> Found {
    let home = real(&places.home);
    let mut found = Found::default();
    scratch(&mut found, known, &home, &real(&places.temp).join("claude"));
    join_headings(&home, &mut found.items);

    let data = t3_data(&home);
    for folder in found.folders(&data) {
        // Also one that a cleanup renamed and then could not finish.
        if T3_FOLDERS.contains(&first_name(&name(&folder)))
            && let Some(item) = temp_item(&mut found, known, &home, App::T3, &folder)
        {
            found.items.push(Item {
                project: T3.into(),
                project_path: text(&data),
                ..item
            });
        }
    }
    browsers(&mut found, known, &home, &real(&places.temp));
    found
}

/// The data of test browsers. The tool that starts one deletes them when it closes the browser, so
/// they stay if it was stopped before that.
fn browsers(found: &mut Found, known: &Known, home: &Path, temp: &Path) {
    let mut folders = found.folders(temp);
    // `scratch` judges what is in there, chat by chat.
    folders.retain(|folder| !name(folder).eq_ignore_ascii_case("claude"));
    for part in for_each(&folders, |folder| {
        let mut found = Found::default();
        if let Some(tool) = browser_tool(folder)
            && let Some(item) = temp_item(&mut found, known, home, App::Claude, folder)
        {
            found.items.push(Item {
                project: tool.into(),
                app: None,
                ..item
            });
        }
        found
    }) {
        found.add(part);
    }
}

fn browser_tool(folder: &Path) -> Option<&'static str> {
    let name = name(folder);
    let is_from = |tool| name.starts_with(tool) && name.contains("profile-");
    if is_from("playwright_") {
        Some("Playwright")
    } else if is_from("puppeteer_dev_") {
        Some("Puppeteer")
    } else {
        // Never follows a link.
        let has = |name| folder.join(name).symlink_metadata().ok();
        let has_file = |name| has(name).is_some_and(|found| found.is_file());
        // The browser writes this file if it was told to take commands at any free port.
        let is_controlled = has_file("DevToolsActivePort");
        // With a port that somebody chose it does not, but its data look the same.
        let is_browser =
            has_file("Local State") && has("Default").is_some_and(|found| found.is_dir());
        (is_controlled || is_browser).then_some("Chromium")
    }
}

/// Judges one of these folders again, right before it is cleaned.
pub fn temp_again(places: &Places, folder: &Path) -> Option<Item> {
    let tree = Tree::walk(&[folder.to_path_buf()], &AtomicUsize::new(0));
    let above = folder.ancestors().skip(1).filter(|f| is_repository(f));
    let known = Known {
        checkouts: above
            .map(Path::to_path_buf)
            .chain(tree.repositories())
            .collect(),
        ..Known::default()
    };
    let home = real(&places.home);
    let found = &mut Found::default();
    let item = temp_item(found, &known, &home, App::Claude, folder)?;
    let owners = SessionOwners::read(found, &home);
    Some(chat_keeps(found, &owners, item))
}

/// Whether the app expects this folder to exist, even if it is empty.
pub fn needs_folder(places: &Places, folder: &Path) -> bool {
    let data = t3_data(&real(&places.home));
    T3_FOLDERS
        .iter()
        .any(|name| same(folder.as_os_str(), data.join(name).as_os_str()))
}

fn t3_data(home: &Path) -> PathBuf {
    home.join(".t3").join("userdata")
}

/// One row for each folder Claude Code worked in. Its scratch folders are named after a hash of
/// that folder, but hold one folder for each session, and the session's transcript has the same ID.
fn scratch(found: &mut Found, known: &Known, home: &Path, root: &Path) {
    let mut parts = Vec::new();
    for folder in found.folders(root) {
        // `s` mixes the sessions of every project, so one row could not be judged.
        if name(&folder) == "s" {
            parts.extend(found.folders(&folder));
        } else {
            parts.push(folder);
        }
    }
    let owners = SessionOwners::read(found, home);
    for part in for_each(&parts, |part| {
        let mut found = Found::default();
        let item = scratch_item(&mut found, known, home, root, &owners, part);
        found.items.extend(item);
        found
    }) {
        found.add(part);
    }
}

/// Not only what a chat wrote here counts: it can work for a long time and need these files later.
fn chat_keeps(found: &mut Found, owners: &SessionOwners, item: Item) -> Item {
    let keep = || busy_or_unchecked(&owners.chats(found, Path::new(&item.path)));
    Item {
        keep: item.keep.or_else(keep),
        ..item
    }
}

fn scratch_item(
    found: &mut Found,
    known: &Known,
    home: &Path,
    root: &Path,
    owners: &SessionOwners,
    part: &Path,
) -> Option<Item> {
    let item = temp_item(found, known, home, App::Claude, part)?;
    let item = chat_keeps(found, owners, item);
    Some(match owners.working_folder(found, part) {
        Some(worked_in) => {
            let (project, project_path) = project_of(home, &worked_in);
            Item {
                name: name(&worked_in),
                project,
                project_path: text(&project_path),
                ..item
            }
        }
        None => Item {
            name: text(part.strip_prefix(root).unwrap_or(part)),
            project: CLAUDE.into(),
            project_path: text(root),
            ..item
        },
    })
}

/// `None` when the folder holds no files, or when other items count all of it.
fn temp_item(
    found: &mut Found,
    known: &Known,
    home: &Path,
    app: App,
    folder: &Path,
) -> Option<Item> {
    if known.counts(folder) {
        return None;
    }
    let size = walk::measure(folder, &known.counted);
    found.unreadable.extend_from_slice(&size.unreadable);
    if size.files == 0 && size.unreadable.is_empty() {
        return None;
    }
    // A `.git` in the home folder would otherwise keep every temporary file.
    let in_project = known
        .checkouts
        .iter()
        .any(|c| inside(folder, c) && !inside(home, c));
    let keep = if in_project || known.has_checkout_in(folder) {
        Some(Keep::InnerProject)
    } else {
        busy_or_unchecked(&size)
    };
    Some(Item {
        keep,
        ..item(Kind::Temp, app, folder, &size)
    })
}

struct SessionOwners {
    projects: Vec<(PathBuf, Vec<String>)>,
    /// Session ID to its place in `projects`.
    by_session: HashMap<String, usize>,
}

impl SessionOwners {
    fn read(found: &mut Found, home: &Path) -> Self {
        let folders = found.folders(&claude::projects_root(home));
        // `chats` reports the ones that cannot be read.
        let sessions = for_each(&folders, |project| {
            claude::sessions(&mut Found::default(), project)
        });
        let projects: Vec<_> = folders.into_iter().zip(sessions).collect();
        let by_session = projects
            .iter()
            .enumerate()
            .flat_map(|(i, (_, sessions))| sessions.iter().map(move |id| (id.clone(), i)))
            .collect();
        Self {
            projects,
            by_session,
        }
    }

    fn working_folder(&self, found: &mut Found, scratch: &Path) -> Option<PathBuf> {
        let owner = found
            .folders(scratch)
            .iter()
            .find_map(|session| self.by_session.get(&name(session)))?;
        let (project, sessions) = &self.projects[*owner];
        claude::working_folder(project, sessions)
    }

    /// What the chats with files in this scratch folder wrote themselves, helper agents included.
    fn chats(&self, found: &mut Found, scratch: &Path) -> Size {
        let mut size = Size::default();
        for folder in found.folders(scratch) {
            let id = name(&folder);
            // A chat that moved to another folder is in two projects.
            let projects = self.projects.iter().filter(|(_, ids)| ids.contains(&id));
            for (project, _) in projects {
                let transcript = project.join(format!("{id}.jsonl"));
                match transcript.symlink_metadata() {
                    Ok(meta) => size.add_file(&meta),
                    Err(_) => size.unreadable.push(transcript),
                }
                let helpers = project.join(&id);
                if helpers.is_dir() {
                    size.add(walk::measure(&helpers, &HashSet::new()));
                }
            }
        }
        size
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Home, set_age};
    use super::*;
    use std::fs;
    use std::time::Duration;

    const ID: &str = "0a1b2c3d-0000-4000-8000-000000000001";

    #[test]
    fn names_a_scratch_folder_after_the_folder_it_worked_in() {
        let home = Home::new();
        let worked_in = home.places.home.join(".t3").join("worktrees");
        let worked_in = worked_in.join("app").join("copy-1");
        let encoded = text(&worked_in).replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        home.transcript(
            &format!(".claude/projects/{encoded}/{ID}.jsonl"),
            &worked_in,
        );
        home.temp_file(&format!("claude/0123456789abcdef/{ID}/scratchpad/a"), 10);

        let items = temp(&home.places, &Known::default()).items;

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].project, "app");
        assert_eq!(items[0].name, "copy-1");
        assert_eq!((items[0].bytes, items[0].count), (10, 1));
        assert_eq!(items[0].keep, None);
        assert!(items[0].path.ends_with("0123456789abcdef"));
    }

    #[test]
    fn keeps_the_folder_name_when_the_chat_is_gone() {
        let home = Home::new();
        home.temp_file("claude/0123456789abcdef/a", 1);
        home.temp_file("claude/s/001/scratchpad/a", 1);
        home.temp_file("claude/s/002/scratchpad/a", 1);
        fs::create_dir_all(home.places.temp.join("claude/empty/inner")).unwrap();

        let items = temp(&home.places, &Known::default()).items;

        let s = Path::new("s");
        let names: Vec<_> = items.iter().map(|i| i.name.clone()).collect();
        assert_eq!(
            names,
            [
                "0123456789abcdef".to_string(),
                text(&s.join("001")),
                text(&s.join("002"))
            ]
        );
        assert!(items.iter().all(|i| i.project == CLAUDE));
    }

    #[test]
    fn finds_captures_and_logs_and_nothing_else_in_t3() {
        let home = Home::new();
        home.file(".t3/userdata/browser-artifacts/a.png", 10);
        home.file(".t3/userdata/logs/provider/a.log", 20);
        home.file(".t3/userdata/attachments/a.png", 40);
        home.file(".codex/visualizations/a.png", 80);
        home.file(".codex/generated_images/a.png", 160);

        let items = temp(&home.places, &Known::default()).items;

        let rows: Vec<_> = items.iter().map(|i| (i.name.as_str(), i.bytes)).collect();
        assert_eq!(rows, [("browser-artifacts", 10), ("logs", 20)]);
        assert!(items.iter().all(|i| i.project == T3 && i.keep.is_none()));
    }

    #[test]
    fn finds_what_test_browsers_left_and_no_other_browser() {
        let home = Home::new();
        home.temp_file("playwright_chromiumdev_profile-a1B2c3/Local State", 10);
        home.temp_file("puppeteer_dev_chrome_profile-a1B2c3/Default/History", 20);
        // An agent that starts Edge by itself chooses any name.
        home.temp_file("look-at-page/DevToolsActivePort", 1);
        home.temp_file("look-at-page/Default/History", 39);
        // One that chooses the port too leaves this.
        home.temp_file("edge-9222/Local State", 60);
        home.temp_file("edge-9222/Default/History", 20);
        // `scratch` judges what the chats have in here, chat by chat.
        home.temp_file("claude/DevToolsActivePort", 1);
        home.temp_file("some-app/Local State", 80);
        home.temp_file("other-app/Default/a.txt", 80);
        home.temp_file("playwright-report/index.html", 160);

        let items = temp(&home.places, &Known::default()).items;

        let mut rows: Vec<_> = items.iter().map(|i| (&*i.project, i.bytes)).collect();
        rows.sort_unstable();
        assert_eq!(
            rows,
            [
                ("Chromium", 40),
                ("Chromium", 80),
                ("Playwright", 10),
                ("Puppeteer", 20)
            ]
        );
        for item in items {
            assert!(item.app.is_none() && item.keep.is_none());
            let again = temp_again(&home.places, Path::new(&item.path)).unwrap();
            assert_eq!((again.bytes, again.keep), (item.bytes, None));
        }
    }

    #[cfg(windows)]
    #[test]
    fn does_not_follow_a_link_in_place_of_an_app_folder() {
        let home = Home::new();
        let own = home.file("documents/a", 10);
        let data = home.places.home.join(".t3").join("userdata");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(home.places.home.join(".codex")).unwrap();
        fs::create_dir_all(&home.places.temp).unwrap();
        for link in [
            data.join("logs"),
            home.places.temp.join("claude"),
            home.places.home.join(".codex").join("sessions"),
        ] {
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(own.parent().unwrap())
                .output()
                .unwrap();
            assert!(made.status.success());
        }
        assert!(temp(&home.places, &Known::default()).items.is_empty());
        assert!(super::super::chats(&home.places).items.is_empty());
    }

    #[test]
    fn keeps_a_project_inside_or_around() {
        let home = Home::new();
        home.temp_file("claude/with/deep/repo/a", 1);
        home.temp_file("claude/without/a", 1);
        home.file(".t3/userdata/logs/a", 1);
        let known = Known {
            checkouts: vec![
                home.places.temp.join("claude/with/deep/repo"),
                home.places.home.join(".t3"),
            ],
            ..Known::default()
        };
        let keeps: Vec<_> = temp(&home.places, &known)
            .items
            .into_iter()
            .map(|i| (i.name, i.keep))
            .collect();
        assert_eq!(
            keeps,
            [
                ("with".to_string(), Some(Keep::InnerProject)),
                ("without".to_string(), None),
                ("logs".to_string(), Some(Keep::InnerProject)),
            ]
        );
    }

    #[test]
    fn a_git_folder_in_the_home_folder_keeps_nothing() {
        let home = Home::new();
        home.temp_file("claude/one/a", 1);
        home.file(".t3/userdata/logs/a", 1);
        let known = Known {
            checkouts: vec![
                home.places.home.clone(),
                home.places.home.parent().unwrap().to_path_buf(),
            ],
            ..Known::default()
        };
        let items = temp(&home.places, &known).items;
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|i| i.keep.is_none()));
    }

    #[test]
    fn keeps_what_changed_minutes_ago() {
        let home = Home::new();
        let minutes = |m: u64| Duration::from_secs(m * 60);
        set_age(&home.temp_file("claude/new/a", 1), minutes(9));
        set_age(&home.temp_file("claude/old/a", 1), minutes(11));
        let items = temp(&home.places, &Known::default()).items;
        assert_eq!(items[0].keep, Some(Keep::Busy));
        assert_eq!(items[1].keep, None);
    }

    #[test]
    fn does_not_count_twice() {
        let home = Home::new();
        home.temp_file("claude/one/a", 1);
        home.temp_file("claude/one/packages/a", 100);
        home.temp_file("claude/two/a", 1);
        let root = home.places.temp.join("claude");
        let known = Known {
            counted: HashSet::from([root.join("one").join("packages"), root.join("two")]),
            ..Known::default()
        };
        let items = temp(&home.places, &known).items;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].bytes, 1);
    }
}
