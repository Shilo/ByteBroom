//! Scratch folders, screenshots, and logs of AI apps, and what test browsers and other programs left
//! in the folder for temporary files.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::copies::{join_headings, project_of};
use super::{
    CLAUDE, Found, Known, Places, T3, busy_or_unchecked, claude, for_each, inside, is_newer, name,
    real, same, text, whole,
};
use crate::clean::set_aside::first_name;
use crate::model::{App, Item, Kind};
use crate::walk::{self, Size};

/// T3 Code makes these once and then expects them.
const T3_FOLDERS: [&str; 2] = ["browser-artifacts", "logs"];

/// A program that still needs its temporary files touched them after this. Windows itself deletes
/// what is a week old.
const LEFT_BEHIND: Duration = Duration::from_secs(2 * 24 * 60 * 60);
/// What nobody knows is looked at one by one, and nobody does that for a thousand small folders.
const WORTH_A_LOOK: u64 = 100 << 20;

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
    let mut folders = found.folders(&real(&places.temp));
    // `scratch` judges what is in there, chat by chat.
    folders.retain(|folder| !name(folder).eq_ignore_ascii_case("claude"));
    for part in for_each(&folders, |folder| {
        let mut found = Found::default();
        let item = in_temp(&mut found, places, known, &home, folder);
        found.items.extend(item);
        found
    }) {
        found.add(part);
    }
    found
}

/// One folder that is directly in the folder for temporary files.
fn in_temp(
    found: &mut Found,
    places: &Places,
    known: &Known,
    home: &Path,
    folder: &Path,
) -> Option<Item> {
    let Some(tool) = browser_tool(folder) else {
        return left_behind(found, places, known, home, folder);
    };
    // The tool that starts a test browser deletes its data when it closes the browser, so they stay
    // if it was stopped before that.
    let item = temp_item(found, known, home, App::Claude, folder)?;
    Some(Item {
        project: tool.into(),
        app: None,
        ..item
    })
}

/// What a program left when it ended. `None` for what is too new or too small, and for what an
/// installer still needs.
fn left_behind(
    found: &mut Found,
    places: &Places,
    known: &Known,
    home: &Path,
    folder: &Path,
) -> Option<Item> {
    // Somebody can use any folder for temporary files, also one with more in it.
    let around = name(folder.parent()?).to_lowercase();
    let waits = |path: &PathBuf| inside(path, folder) || inside(folder, path);
    if !["temp", "tmp"].contains(&&*around) || places.pending.iter().any(waits) {
        return None;
    }
    let mut own = Found::default();
    let item = temp_item(&mut own, known, home, App::Claude, folder)?;
    let maker = maker_of(folder);
    let size = Size {
        newest: item.last_changed,
        ..Size::default()
    };
    if is_newer(&size, LEFT_BEHIND) || maker.is_none() && item.bytes < WORTH_A_LOOK {
        return None;
    }
    found.add(own);
    Some(Item {
        project: maker.unwrap_or_default().into(),
        // It can be the only copy of something.
        new_files: if maker.is_some() {
            0
        } else {
            item.count.max(1)
        },
        app: None,
        ..item
    })
}

/// Who made this, if everything in it is known to be of no use any more.
fn maker_of(folder: &Path) -> Option<&'static str> {
    let own = name(folder);
    let own = first_name(&own);
    let has_file = |name| {
        let found = folder.join(name).symlink_metadata();
        found.is_ok_and(|found| found.is_file())
    };
    let has_number = |start, is_part: fn(char) -> bool| {
        let end = own.strip_prefix(start);
        end.is_some_and(|end| !end.is_empty() && end.chars().all(is_part))
    };
    // The installer copies itself here for each update and each look for one, under a name such as
    // "3bdbeocg.r4m".
    let is_random = own.len() == 12 && own.as_bytes()[8] == b'.';
    if is_random && has_file("vs_installer.exe") && has_file("vs_installer.version.json") {
        Some("Visual Studio")
    } else if has_number("flutter_tools.", |c| c.is_ascii_hexdigit()) && own.len() == 22 {
        Some("Flutter")
    } else if has_number("msedge_url_fetcher_", |c| c.is_ascii_digit() || c == '_') {
        Some("Microsoft Edge")
    } else {
        None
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
    let known = Known::around(folder);
    let home = real(&places.home);
    let found = &mut Found::default();
    let temp = real(&places.temp);
    if same(folder.parent()?.as_os_str(), temp.as_os_str()) {
        return in_temp(found, places, &known, &home, folder);
    }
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

fn temp_item(
    found: &mut Found,
    known: &Known,
    home: &Path,
    app: App,
    folder: &Path,
) -> Option<Item> {
    whole(found, known, home, Kind::Temp, app, folder)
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
    use crate::model::Keep;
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

    /// Some files that together are as big as this.
    fn left(home: &Home, folder: &str, megabytes: u64, hours: u64) {
        let path = home.temp_file(&format!("{folder}/deep/data"), 0);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_len(megabytes << 20).unwrap();
        drop(file);
        set_age(&path, Duration::from_secs(hours * 3600));
    }

    fn rows(home: &Home) -> Vec<(String, String, u32, Option<Keep>)> {
        let found = temp(&home.places, &Known::default());
        assert_eq!(found.unreadable, Vec::<PathBuf>::new());
        let rows = found.items.into_iter().map(|item| {
            let again = temp_again(&home.places, Path::new(&item.path)).unwrap();
            assert_eq!(
                Item {
                    id: item.id,
                    ..again
                },
                item
            );
            (item.name, item.project, item.new_files, item.keep)
        });
        let mut rows: Vec<_> = rows.collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }

    #[test]
    fn only_known_leftovers_need_no_look() {
        let home = Home::new();
        let installer = |name: &str, hours: u64| {
            for file in ["vs_installer.exe", "vs_installer.version.json"] {
                let path = home.temp_file(&format!("{name}/{file}"), 5);
                set_age(&path, Duration::from_secs(hours * 3600));
            }
        };
        installer("3bdbeocg.r4m", 49);
        installer("new-installer.exe", 49);
        installer("abcdefgh.new", 47);
        left(&home, "flutter_tools.1ab8fff9", 1, 49);
        left(&home, "msedge_url_fetcher_1234_5678", 1, 49);
        // What a stopped cleanup left keeps its maker.
        left(&home, "flutter_tools.4e5f6a7b (ByteBroom)", 1, 49);
        left(&home, "somebody", 100, 49);
        left(&home, "somebody-new", 100, 47);
        left(&home, "somebody-small", 99, 49);
        // Somebody can name their own folder almost like this.
        for own in [
            "flutter_tools_plan",
            "flutter_tools.old",
            "flutter_tools.deadbeef2",
            "msedge_url_fetcher_notes",
        ] {
            left(&home, own, 1, 49);
        }

        let row = |name: &str, maker: &str, look| (name.to_string(), maker.to_string(), look, None);
        assert_eq!(
            rows(&home),
            [
                row("3bdbeocg.r4m", "Visual Studio", 0),
                row("flutter_tools.1ab8fff9", "Flutter", 0),
                row("flutter_tools.4e5f6a7b (ByteBroom)", "Flutter", 0),
                row("msedge_url_fetcher_1234_5678", "Microsoft Edge", 0),
                row("somebody", "", 1),
            ]
        );
    }

    #[test]
    fn leaves_alone_what_an_installer_moves_at_the_next_start() {
        let mut home = Home::new();
        for name in ["flutter_tools.00000001", "flutter_tools.00000002", "waits"] {
            left(&home, name, 100, 49);
        }
        let inside = home.places.temp.join("flutter_tools.00000001").join("deep");
        home.places.pending = vec![inside.join("DATA"), home.places.temp.join("waits")];
        let names: Vec<_> = rows(&home).into_iter().map(|(name, ..)| name).collect();
        assert_eq!(names, ["flutter_tools.00000002"]);
        // As if Windows did not tell what waits.
        home.places.pending = vec![home.places.temp.clone()];
        assert!(rows(&home).is_empty());
    }

    #[test]
    fn keeps_leftovers_with_a_project_and_takes_no_other_folder_for_temp() {
        let mut home = Home::new();
        left(&home, "with-project", 100, 49);
        let known = Known {
            checkouts: vec![home.places.temp.join("with-project").join("deep")],
            ..Known::default()
        };
        let items = temp(&home.places, &known).items;
        assert_eq!(items[0].keep, Some(Keep::InnerProject));

        let work = home.places.temp.with_file_name("work");
        fs::rename(&home.places.temp, &work).unwrap();
        home.places.temp = work;
        assert!(temp(&home.places, &Known::default()).items.is_empty());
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
