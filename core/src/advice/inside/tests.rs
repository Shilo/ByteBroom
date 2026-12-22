use std::fs;

use super::*;
use crate::scan::tests::{Lab, of};

fn look(items: &[Item]) -> HashMap<u32, Inside> {
    read(items, &Names::of("ada"), &AtomicBool::new(false))
}

fn with_reader<T>(room: usize, job: impl FnOnce(&Reader) -> T) -> T {
    job(&Reader {
        git: Git::find(),
        packages: HashSet::new(),
        names: &Names::of("ada"),
        room,
        stop: &AtomicBool::new(false),
    })
}

/// What a full review gets to read of the one copy.
fn look_at_copy(lab: &Lab) -> Inside {
    let item = lab.scan_copy();
    look(std::slice::from_ref(&item)).remove(&item.id).unwrap()
}

/// A folder where Claude Code keeps files for a while.
fn scratch(lab: &Lab) -> Item {
    lab.copy("copy");
    let path = lab.path("scratch");
    Item {
        kind: Kind::Temp,
        app: Some(App::Claude),
        path: path.to_str().unwrap().into(),
        ..lab.scan_copy()
    }
}

fn file<'a>(inside: &'a Inside, name: &str) -> &'a Found {
    let mut files = inside.files.iter();
    files.find(|file| file.name == name).expect(name)
}

#[test]
fn reads_what_a_copy_would_lose_and_compares_it_with_the_project() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/docs/notes.md", "Call the printer on Monday.");
    lab.write("copy/scratch/log.txt", "one");
    lab.write("app/scratch/log.txt", "two");
    lab.write("copy/.env", "PASSWORD=correcthorse");
    lab.write("app/.env", "PASSWORD=correcthorse");
    let inside = look_at_copy(&lab);

    let notes = file(&inside, "docs/notes.md");
    assert_eq!(notes.in_project, Some(InProject::Missing));
    assert_eq!(notes.text.as_deref(), Some("Call the printer on Monday."));
    let log = file(&inside, "scratch/log.txt");
    assert_eq!(log.in_project, Some(InProject::Different));
    assert_eq!(log.text.as_deref(), Some("one"));
    // Nothing of it is lost.
    assert!(inside.files.iter().all(|file| file.name != ".env"));
    assert_eq!(inside.files_also_in_project, 1);
    // Files that are in Git are safe there.
    assert!(inside.files.iter().all(|file| file.name != "package.json"));
    assert_eq!((inside.read(), inside.unread()), (2, 0));
    // New files come first, because nobody told Git to leave them out.
    assert_eq!(inside.files[0].name, "docs/notes.md");
}

#[test]
fn packages_that_are_items_of_their_own_are_not_part_of_a_copy() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/node_modules/x/index.js", "x");
    lab.write("copy/notes.md", "x");
    let inside = |items: &[Item]| {
        let copy = &of(items, Kind::Copies)[0];
        look(items).remove(&copy.id).unwrap().files_in_total
    };
    let items = lab.scan();
    assert_eq!(inside(&items), 1);
    // Without them, only their names tell what they are.
    assert_eq!(inside(&of(&items, Kind::Copies)), 2);
}

#[test]
fn a_file_that_may_hold_a_secret_is_only_named() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/.env", "PORT=80");
    lab.write("copy/setup.md", "Sign in with password: hunter22.");
    let inside = look_at_copy(&lab);
    for name in [".env", "setup.md"] {
        let found = file(&inside, name);
        assert_eq!(found.left_out, Some(LeftOut::MayHoldSecrets), "{name}");
        assert_eq!(found.text, None);
    }
    assert_eq!((inside.read(), inside.unread()), (0, 2));
    let sent = serde_json::to_string(&inside).unwrap();
    assert!(!sent.contains("hunter22") && !sent.contains("PORT"));
}

#[test]
fn a_secret_behind_the_beginning_is_not_sent_in_parts() {
    let lab = Lab::new();
    lab.copy("copy");
    let key = format!("password={}", "k".repeat(200));
    let words = |count| "word ".repeat(count);
    // The limit is right after the word "password".
    let cut = format!("{}\n{key}\n", words(TEXT / 5 - 2));
    lab.write("copy/cut.md", &cut);
    lab.write("copy/long.md", &format!("{}\n{key}\n", words(TEXT / 4)));
    lab.write("copy/one-line.md", &"k".repeat(TEXT * 2));
    let inside = look_at_copy(&lab);
    let cut = file(&inside, "cut.md");
    assert_eq!(cut.left_out, Some(LeftOut::MayHoldSecrets));
    let text = file(&inside, "long.md").text.as_deref().unwrap();
    assert!(text.ends_with("word\n(goes on)"));
    assert!(text.len() <= TEXT + 20);
    let line = file(&inside, "one-line.md");
    assert_eq!(line.left_out, Some(LeftOut::NoText));
}

#[test]
fn never_follows_a_link_out_of_the_folder() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("private/diary.md", "Dear diary");
    lab.write("copy/notes.md", "x");
    lab.junction("copy/scratch", "private");
    let inside = look_at_copy(&lab);
    let sent = serde_json::to_string(&inside).unwrap();
    assert!(!sent.contains("diary"), "{sent}");

    // Also not one that comes from Git's list.
    let (folder, diary) = (lab.path("copy"), lab.path("copy/scratch/diary.md"));
    let listed = vec![(true, diary)];
    let found = with_reader(1000, |reader| reader.files(&folder, listed, None, 1000));
    assert!(found.unwrap().files.is_empty());
    // Nor on the side of the project.
    lab.write("copy/other/diary.md", "Dear diary");
    lab.junction("app/other", "private");
    assert_eq!(look_at_copy(&lab).files_also_in_project, 1);
}

#[test]
fn a_folder_that_became_a_link_is_not_read() {
    let lab = Lab::new();
    lab.write("private/diary.md", "Dear diary");
    lab.junction("scratch", "private");
    assert!(look(&[scratch(&lab)]).is_empty());
}

#[test]
fn the_one_file_that_is_lost_is_not_hidden_by_those_that_are_not() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/only.txt", "x");
    std::thread::sleep(std::time::Duration::from_millis(20));
    for number in 0..FILES + 10 {
        for folder in ["app", "copy"] {
            lab.write(&format!("{folder}/{number}.md"), "same");
        }
    }
    let inside = look_at_copy(&lab);
    assert_eq!(file(&inside, "only.txt").text.as_deref(), Some("x"));
    assert_eq!((inside.files_in_total, inside.unread()), (1, 0));
    assert_eq!(inside.files_also_in_project, FILES + 10);
}

#[test]
fn counts_only_files_that_would_be_lost() {
    let lab = Lab::new();
    lab.copy("copy");
    for number in 0..FILES + 5 {
        lab.write(&format!("copy/{number}.md"), "x");
        for folder in ["app", "copy"] {
            lab.write(&format!("{folder}/{number}.txt"), "same");
        }
    }
    let inside = look_at_copy(&lab);
    assert_eq!((inside.read(), inside.unread()), (FILES, 5));
    assert_eq!(inside.files_also_in_project, FILES + 5);
}

#[test]
fn a_branch_that_is_called_like_an_option_changes_no_file() {
    let lab = Lab::new();
    lab.write("app/notes.txt", "Three months of work");
    lab.git(
        "app",
        &["update-ref", "refs/heads/--output=notes.txt", "HEAD"],
    );
    let branch = Item {
        kind: Kind::Branches,
        name: "--output=notes.txt".into(),
        path: lab.path("app").to_str().unwrap().into(),
        ..scratch(&lab)
    };
    let story = look(&[branch]).into_values().next().unwrap().story.unwrap();
    assert_eq!(story.commits, ["work"]);
    let notes = fs::read_to_string(lab.path("app/notes.txt")).unwrap();
    assert_eq!(notes, "Three months of work");
}

#[test]
fn what_a_browser_keeps_does_not_take_the_place_of_other_files() {
    let lab = Lab::new();
    // The last one ran without a window.
    let signs = [
        "chrome/Local State",
        "firefox/cookies.sqlite",
        "hidden/Default/Local Storage/leveldb/1.log",
    ];
    for sign in signs {
        lab.write(&format!("scratch/{sign}"), "x");
    }
    for number in 0..FILES {
        for browser in ["chrome", "firefox", "hidden"] {
            lab.write(&format!("scratch/{browser}/Default/{number}.md"), "x");
        }
    }
    lab.write("scratch/plan.txt", "Step one");
    let item = scratch(&lab);
    let inside = look(std::slice::from_ref(&item)).remove(&item.id).unwrap();
    assert_eq!(inside.files.len(), 1);
    assert_eq!(inside.files[0].text.as_deref(), Some("Step one"));
    assert_eq!(inside.unread(), 3 * FILES + 3);
}

#[test]
fn text_of_other_kinds_is_read_too() {
    let lab = Lab::new();
    lab.copy("copy");
    let wide: Vec<u8> = "\u{feff}Paper boat"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(lab.path("copy/powershell.txt"), wide).unwrap();
    lab.write("copy/japanese.txt", &"\u{7d19}".repeat(TEXT));
    let inside = look_at_copy(&lab);
    let text = |name| file(&inside, name).text.as_deref().unwrap();
    assert!(text("powershell.txt").contains("Paper boat"));
    assert!(text("japanese.txt").starts_with("\u{7d19}\u{7d19}"));
}

#[test]
fn nothing_says_who_the_person_is() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/log.txt", r"Saved C:\Users\ada\boat.png");
    let inside = look_at_copy(&lab);
    let log = file(&inside, "log.txt").text.as_deref();
    assert_eq!(log, Some(r"Saved C:\Users\me\boat.png"));
}

#[test]
fn reads_scratch_files_but_no_chats() {
    let lab = Lab::new();
    lab.write("scratch/1a/scratchpad/plan.md", "Step one");
    lab.write("scratch/1a/scratchpad/picture.png", "\0\u{1}");
    lab.write("scratch/1a/scratchpad/chat.jsonl", "{}");
    lab.write(
        "scratch/1a/scratchpad/export.md",
        "## User\nHi\n## Assistant\nHello",
    );
    lab.write("scratch/1a/tasks/helper.output", "{}");
    let item = scratch(&lab);
    let inside = look(std::slice::from_ref(&item)).remove(&item.id).unwrap();
    let left_out = |name: &str| file(&inside, &format!("1a/{name}")).left_out;
    let plan = file(&inside, "1a/scratchpad/plan.md");
    assert_eq!(plan.text.as_deref(), Some("Step one"));
    assert_eq!(plan.in_project, None);
    assert_eq!(left_out("scratchpad/picture.png"), Some(LeftOut::NoText));
    assert_eq!(left_out("scratchpad/chat.jsonl"), Some(LeftOut::Chat));
    assert_eq!(left_out("scratchpad/export.md"), Some(LeftOut::Chat));
    assert_eq!(left_out("tasks/helper.output"), Some(LeftOut::Chat));
}

#[test]
fn logs_of_t3_code_and_data_of_test_browsers_are_not_read() {
    let lab = Lab::new();
    lab.write("scratch/server.log", "hello");
    let item = scratch(&lab);
    for app in [Some(App::T3), None] {
        let item = Item {
            app,
            ..item.clone()
        };
        assert!(look(&[item]).is_empty(), "{app:?}");
    }
}

#[test]
fn many_files_share_the_room() {
    let lab = Lab::new();
    let long = "word ".repeat(TEXT);
    lab.write("scratch/plan.md", "Step one");
    for number in 0..39 {
        lab.write(&format!("scratch/{number}.log"), &long);
    }
    let item = scratch(&lab);
    let inside = look(std::slice::from_ref(&item)).remove(&item.id).unwrap();
    assert_eq!((inside.files.len(), inside.files_in_total), (FILES, 40));
    let text = inside.files.iter().filter_map(|file| file.text.as_ref());
    let text: usize = text.map(String::len).sum();
    assert!(text > ITEM_TEXT / 2 && text < ITEM_TEXT + 1000, "{text}");
    // The oldest file, but one that a person wrote.
    assert_eq!(inside.files[0].text.as_deref(), Some("Step one"));
    assert_eq!(inside.files[FILES - 1].left_out, Some(LeftOut::NoRoom));
    assert_eq!(inside.read() + inside.unread(), 40);
}

#[test]
fn a_very_long_list_leaves_little_room_for_each_item() {
    let lab = Lab::new();
    for number in 0..FILES {
        lab.write(&format!("scratch/{number}.log"), &"word ".repeat(TEXT));
    }
    let item = scratch(&lab);
    // As with 1,100 items.
    let room = ALL_TEXT / 1100;
    let inside = with_reader(room, |reader| reader.item(&item)).unwrap();
    let sent = serde_json::to_string(&inside).unwrap();
    assert!(
        inside.read() > 0 && sent.len() < room + 200,
        "{}",
        sent.len()
    );
}

#[test]
fn a_long_story_leaves_room_for_files() {
    let lab = Lab::new();
    lab.copy("copy");
    for number in 0..5 {
        lab.write(&format!("copy/{number}.ts"), "x");
        lab.git("copy", &["add", "-A"]);
        let message = format!("{number} {}", "word ".repeat(100));
        lab.git("copy", &["commit", "-q", "-m", &message]);
    }
    lab.write("copy/notes.md", &"\"word\"\n".repeat(TEXT));
    let item = lab.scan_copy();
    let room = 2000;
    let inside = with_reader(room, |reader| reader.item(&item)).unwrap();
    let sent = serde_json::to_string(&inside).unwrap();
    let story = inside.story.as_ref().unwrap();
    assert!((1..5).contains(&story.commits.len()) && story.commits[0].starts_with("4 "));
    assert_eq!(inside.read(), 1);
    assert!(sent.len() < room * 2, "{}", sent.len());
}

#[test]
fn a_stop_reads_nothing_more() {
    let lab = Lab::new();
    lab.copy("copy");
    let stop = AtomicBool::new(true);
    assert!(read(&[lab.scan_copy()], &Names::of("ada"), &stop).is_empty());
}

#[test]
fn tells_what_the_work_was_about() {
    let lab = Lab::new();
    lab.copy("copy");
    let story = look_at_copy(&lab).story.unwrap();
    assert_eq!(story.work_is_in_main_branch, Some(true));
    assert_eq!(story.commits, ["work"]);

    let commit = |message| {
        lab.git("copy", &["add", "-A"]);
        lab.git("copy", &["commit", "-q", "-m", message]);
    };
    lab.write("copy/src/boat.ts", "x");
    commit("add a paper boat");
    lab.write("copy/src/boat.ts", "y");
    commit("change the admin password to hunter22xy");
    let story = look_at_copy(&lab).story.unwrap();
    assert_eq!(story.work_is_in_main_branch, Some(false));
    assert_eq!(story.commits, ["(left out)", "add a paper boat"]);
    assert_eq!(story.changed_files, ["src/boat.ts"]);
}

#[test]
fn a_finished_branch_has_its_last_commit() {
    let lab = Lab::new();
    lab.git("app", &["branch", "done"]);
    // Without a branch on a server or a second checkout, `main` is not clear.
    lab.git("app", &["clone", "-q", ".", "../clone"]);
    lab.git("clone", &["branch", "merged"]);
    let branch = of(&lab.scan(), Kind::Branches).remove(0);
    let story = look(&[branch]).into_values().next().unwrap().story.unwrap();
    assert_eq!(story.commits, ["work"]);
}

#[test]
fn never_runs_a_configured_program_and_changes_nothing() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/notes.md", "x");
    let item = lab.scan_copy();
    let marker = lab.path("marker");
    lab.trap("copy", &marker);
    let index = lab.path("app/.git/worktrees/copy/index");
    let before = fs::read(&index).unwrap();
    look(&[item]);
    assert!(!marker.exists());
    assert_eq!(fs::read(&index).unwrap(), before);
}
