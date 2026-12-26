//! Invented programs and chats. Each test changes one thing about a program that may be stopped.

use std::collections::HashMap;
use std::fs;

use tempfile::TempDir;

use super::*;
use crate::clean::tests::rights;
use crate::programs::again;
use crate::programs::chats::Open;
use crate::programs::world::Connection;
use crate::recycle::held::Bins;
use crate::recycle::tests::junction;
use crate::scan::tests::set_time;

const CHAT: &str = "0a1b2c3d-0000-4000-8000-000000000001";
const OTHER: &str = "0a1b2c3d-0000-4000-8000-000000000002";
const HOUR: Duration = Duration::from_secs(60 * 60);
const SERVER: u32 = 100;
const BROWSER: u32 = 200;
const APP: u32 = 900;

/// A server on port 5173 and a test browser with the control port 9222. Both may be stopped:
/// their chat was used nine hours ago, and the programs that started them are gone.
struct Case {
    folder: TempDir,
    now: World,
    /// An earlier look, and how long ago it was.
    earlier: Option<(World, Duration)>,
    details: HashMap<u32, Details>,
    open: Vec<Open>,
    unclear: bool,
}

impl Case {
    fn new() -> Case {
        let mut case = Case {
            folder: TempDir::new().unwrap(),
            now: World::default(),
            earlier: None,
            details: HashMap::new(),
            open: Vec::new(),
            unclear: false,
        };
        case.transcript(CHAT, HOUR * 9);
        case.start(SERVER, 4, "node.exe", &["node_modules/vite/bin/vite.js"]);
        case.listen(SERVER, 5173);
        let profile = case.folder.path().join("temp/profile");
        fs::create_dir_all(&profile).unwrap();
        let vite = case.project().join("node_modules/vite/bin");
        fs::create_dir_all(&vite).unwrap();
        fs::write(vite.join("vite.js"), "").unwrap();
        let profile = format!("--user-data-dir={}", profile.display());
        case.start(BROWSER, 4, "msedge.exe", &["--headless=new", &profile]);
        case.start(BROWSER + 1, BROWSER, "msedge.exe", &["--type=renderer"]);
        case.listen(BROWSER, 9222);
        case
    }

    fn project(&self) -> PathBuf {
        self.folder.path().join("code/app")
    }

    fn transcript(&self, chat: &str, age: Duration) {
        let folder = self.folder.path().join("home/.claude/projects/C--app");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("{chat}.jsonl"));
        fs::write(&file, "{}").unwrap();
        set_time(&file, SystemTime::now() - age);
    }

    /// Started two hours ago by the chat.
    fn start(&mut self, id: u32, parent: u32, name: &str, arguments: &[&str]) {
        self.now.programs.push(Running {
            id,
            parent,
            created: ago(HOUR * 2) + u64::from(id),
            name: name.into(),
            ..Running::default()
        });
        let arguments = std::iter::once(&name).chain(arguments);
        let details = Details {
            path: Path::new(r"C:\programs").join(name).join(name),
            arguments: arguments.map(ToString::to_string).collect(),
            folder: self.project(),
            variables: HashMap::from([
                (CLAUDE_PID, "8".to_owned()),
                (CLAUDE_CHAT, CHAT.to_owned()),
            ]),
            elevated: false,
            same_user: true,
        };
        self.details.insert(id, details);
    }

    fn program(&mut self, id: u32) -> &mut Running {
        let mut programs = self.now.programs.iter_mut();
        programs.find(|program| program.id == id).unwrap()
    }

    fn details(&mut self, id: u32) -> &mut Details {
        self.details.get_mut(&id).unwrap()
    }

    fn mark(&mut self, id: u32, name: &'static str, value: &str) {
        self.details(id).variables.insert(name, value.to_owned());
    }

    fn listen(&mut self, id: u32, port: u16) {
        let local = ([127, 0, 0, 1], port).into();
        let remote = None;
        self.now.connections.push(Connection { id, local, remote });
    }

    fn connect(&mut self, client: u32, server: u32, port: u16) {
        let (here, there) = (
            ([127, 0, 0, 1], 50_000).into(),
            ([127, 0, 0, 1], port).into(),
        );
        for (id, local, remote) in [(client, here, there), (server, there, here)] {
            let remote = Some(remote);
            self.now.connections.push(Connection { id, local, remote });
        }
    }

    /// Another test browser of the same chat, that started this long ago.
    fn another_browser(&mut self, id: u32, time: Duration) {
        let details = &self.details[&BROWSER];
        let (arguments, variables) = (details.arguments.clone(), details.variables.clone());
        self.start(id, 4, "msedge.exe", &[]);
        self.listen(id, id as u16);
        self.program(id).created = ago(time);
        self.details(id).arguments = arguments;
        self.details(id).variables = variables;
    }

    /// Remembers this moment as the earlier look.
    fn look(&mut self, ago: Duration) {
        let programs = self.now.programs.clone();
        let world = World {
            programs,
            ..World::default()
        };
        self.earlier = Some((world, ago));
    }

    fn open(&mut self, program: u32, chat: &str, folder: PathBuf, quiet_for: Duration) {
        let since = (SystemTime::now() - quiet_for).duration_since(UNIX_EPOCH);
        self.open.push(Open {
            program,
            session: chat.into(),
            folder,
            since: since.unwrap().as_millis() as u64,
        });
    }

    fn families(&self) -> Vec<Family> {
        let places = Places {
            home: self.folder.path().join("home"),
            temp: self.folder.path().join("temp"),
            downloads: None,
            bins: Bins::default(),
            ..Places::default()
        };
        let mut chats = Chats::read(&places.home, &self.now);
        chats.open.clone_from(&self.open);
        chats.unclear = self.unclear;
        let earlier = self.earlier.as_ref().map(|(world, ago)| (world, *ago));
        families(&super::Case {
            earlier: earlier.as_slice(),
            now: &self.now,
            chats: &chats,
            places: &places,
            time: SystemTime::now(),
            read: &|program| {
                let details = self.details.get(&program.id)?;
                Some(Details {
                    path: details.path.clone(),
                    arguments: details.arguments.clone(),
                    folder: details.folder.clone(),
                    variables: details.variables.clone(),
                    ..*details
                })
            },
        })
    }

    /// `None` if the program is not shown at all.
    fn verdict(&self, top: u32) -> Option<Verdict> {
        let families = self.families();
        let family = families.iter().find(|family| family.top().id == top)?;
        Some(family.stays.map_or(Verdict::MayStop, Verdict::Stays))
    }

    fn server(&self) -> Option<Verdict> {
        self.verdict(SERVER)
    }

    fn browser(&self) -> Option<Verdict> {
        self.verdict(BROWSER)
    }
}

#[derive(Debug, PartialEq)]
enum Verdict {
    MayStop,
    Stays(Stays),
}
use Verdict::{MayStop, Stays as Stay};

fn ago(time: Duration) -> u64 {
    let since = (SystemTime::now() - time).duration_since(UNIX_EPOCH);
    (since.unwrap().as_millis() as u64 + 11_644_473_600_000) * 10_000
}

/// A case with one change.
fn with(change: impl FnOnce(&mut Case)) -> Case {
    let mut case = Case::new();
    change(&mut case);
    case
}

#[test]
fn finds_a_left_server_and_a_left_browser() {
    let case = Case::new();
    let families = case.families();
    let [browser, server] = &families[..] else {
        panic!("found {}", families.len())
    };
    assert_eq!((browser.what, browser.stays), (What::Browser, None));
    assert_eq!(browser.members.len(), 2);
    assert_eq!((server.what, server.stays), (What::Server, None));
    assert_eq!(server.runs.as_deref(), Some("vite"));
    assert_eq!(server.ports, [5173]);
    assert_eq!(server.app, App::Claude);
    assert!(server.used.is_some());
}

// Both kinds

#[test]
fn never_lists_what_a_running_program_started() {
    let case = with(|case| {
        case.start(4, 0, "bash.exe", &["-c", "npm run dev"]);
        case.program(4).created = ago(HOUR * 3);
    });
    assert_eq!((case.server(), case.browser()), (None, None));
}

#[test]
fn never_lists_programs_without_the_mark_of_a_chat() {
    let case = with(|case| {
        for id in [SERVER, BROWSER] {
            case.details(id).variables.clear();
        }
    });
    assert_eq!((case.server(), case.browser()), (None, None));
    // Editors put this one on what a person types.
    let case = with(|case| _ = case.details(SERVER).variables.remove(CLAUDE_PID));
    assert_eq!(case.server(), None);
}

#[test]
fn never_lists_what_it_cannot_read_or_what_has_more_rights() {
    let case = with(|case| case.details.clear());
    assert_eq!((case.server(), case.browser()), (None, None));
    let case = with(|case| {
        case.details(SERVER).elevated = true;
        case.details(BROWSER).same_user = false;
    });
    assert_eq!((case.server(), case.browser()), (None, None));
    let case = with(|case| case.now.session = 1);
    assert_eq!((case.server(), case.browser()), (None, None));
}

#[test]
fn keeps_what_has_a_window() {
    let case = with(|case| case.now.windows.extend([SERVER, BROWSER + 1]));
    assert_eq!(case.server(), Some(Stay(Stays::Window)));
    assert_eq!(case.browser(), Some(Stay(Stays::Window)));
    // A terminal keeps the number of the program that opened it, also after that one has ended.
    let case = with(|case| _ = case.now.windows.insert(4));
    assert_eq!(case.server(), Some(Stay(Stays::Window)));
}

#[test]
fn keeps_what_somebody_is_connected_to() {
    let case = with(|case| {
        case.start(APP, 0, "brave.exe", &[]);
        case.connect(APP, SERVER, 5173);
        case.connect(APP, BROWSER, 9222);
    });
    assert_eq!(case.server(), Some(Stay(Stays::Connected)));
    assert_eq!(case.browser(), Some(Stay(Stays::Connected)));
}

#[test]
fn keeps_what_somebody_was_connected_to() {
    let end = |port| {
        (
            ([127, 0, 0, 1], 50_000).into(),
            ([127, 0, 0, 1], port).into(),
        )
    };
    let case = with(|case| case.now.closing.push(end(5173)));
    assert_eq!(case.server(), Some(Stay(Stays::Connected)));
    assert_eq!(case.browser(), Some(MayStop));
    let case = with(|case| case.now.closing.push(end(9222)));
    assert_eq!(case.browser(), Some(Stay(Stays::Connected)));
}

// Browsers

#[test]
fn never_lists_a_browser_of_a_person() {
    for arguments in [
        vec!["msedge.exe"],
        vec!["msedge.exe", "--headless"],
        vec!["msedge.exe", "--headless", r"--user-data-dir=C:\Users"],
    ] {
        let arguments = arguments.into_iter().map(String::from).collect();
        let case = with(|case| case.details(BROWSER).arguments = arguments);
        assert_eq!(case.browser(), None);
    }
    // The last one counts.
    let kept = r"--user-data-dir=C:\code\bot\session";
    let case = with(|case| case.details(BROWSER).arguments.push(kept.into()));
    assert_eq!(case.browser(), None);
    // The browser of Playwright can keep a login too.
    let case = with(|case| {
        for id in [BROWSER, BROWSER + 1] {
            case.program(id).name = BROWSERS[0].into();
        }
        case.details(BROWSER).arguments[2] = kept.into();
    });
    assert_eq!(case.browser(), None);
}

#[test]
fn never_lists_a_browser_that_nobody_could_control_or_that_runs_something_else() {
    let case = with(|case| case.now.connections.clear());
    assert_eq!(case.browser(), None);
    let case = with(|case| case.start(BROWSER + 2, BROWSER, "node.exe", &[]));
    assert_eq!(case.browser(), None);
}

/// Tests also start Edge with a window, and often on a desktop that nobody sees.
fn unhide(case: &mut Case) {
    case.details(BROWSER).arguments.remove(1);
    // Nothing has to control it: a person or a screen reader could still use it.
    case.now.connections.retain(|end| end.id != BROWSER);
}

fn with_open_window(change: impl FnOnce(&mut Case)) -> Case {
    with(|case| {
        unhide(case);
        case.now.windows.insert(BROWSER);
        change(case);
    })
}

#[test]
fn a_test_browser_with_a_window_needs_a_look_first() {
    let look = |case: &Case| case.families().iter().any(|family| family.look_first);
    let case = with_open_window(|_| {});
    assert_eq!(case.browser(), Some(MayStop));
    assert!(look(&case));
    // Nobody can see this one.
    let case = with(unhide);
    assert_eq!(case.browser(), Some(MayStop));
    assert!(!look(&case));
    assert!(!look(&Case::new()));
}

#[test]
fn a_test_browser_that_is_not_hidden_stays_until_its_chat_is_quiet() {
    for change in [unhide, |case: &mut Case| {
        unhide(case);
        case.now.windows.insert(BROWSER);
    }] {
        // Also an old one, however many the chat has started since then.
        let case = with(|case| {
            change(case);
            case.transcript(CHAT, HOUR * 7);
            for id in 0..=LAST_BROWSERS as u32 {
                case.another_browser(300 + id, HOUR);
            }
        });
        assert_eq!(case.browser(), Some(Stay(Stays::ChatInUse)));
        let case = with(|case| {
            change(case);
            case.details(BROWSER).variables = HashMap::from([(CODEX_CHAT, "x".to_owned())]);
        });
        assert_eq!(case.browser(), Some(Stay(Stays::Unchecked)));
        let case = with(|case| {
            change(case);
            case.program(BROWSER).created = ago(Duration::from_secs(14 * 60));
        });
        assert_eq!(case.browser(), Some(Stay(Stays::New)));
        let case = with(|case| {
            change(case);
            case.listen(BROWSER, 9222);
            case.start(APP, 0, "node.exe", &["test.js"]);
            case.connect(APP, BROWSER, 9222);
        });
        assert_eq!(case.browser(), Some(Stay(Stays::Connected)));
        // The window of a terminal in which a person can type.
        let case = with(|case| {
            change(case);
            case.now.windows.insert(4);
        });
        assert_eq!(case.browser(), Some(Stay(Stays::Window)));
    }
}

#[test]
fn never_lists_a_browser_with_a_window_that_a_person_opened() {
    // Without the mark of a chat, and with the data of a person.
    let case = with_open_window(|case| case.details(BROWSER).variables.clear());
    assert_eq!(case.browser(), None);
    let case = with_open_window(|case| _ = case.details(BROWSER).arguments.pop());
    assert_eq!(case.browser(), None);
    for folder in [
        r"C:\Users\sam\AppData\Local\Microsoft\Edge\User Data",
        // Tools for agents keep logins here.
        r"C:\Users\sam\AppData\Local\ms-playwright\mcp-chrome",
        r"C:\Users\sam\.cache\chrome-devtools-mcp\chrome-profile",
    ] {
        let case = with_open_window(|case| {
            let folder = format!("--user-data-dir={folder}");
            case.details(BROWSER).arguments.push(folder);
        });
        assert_eq!(case.browser(), None, "{folder}");
    }
    // Something else that the browser left behind, such as its crash reporter.
    let case = with(|case| {
        unhide(case);
        let part = "--type=crashpad-handler".into();
        case.details(BROWSER).arguments.push(part);
    });
    assert_eq!(case.browser(), None);
}

/// A person agreed to stop something that nobody could see.
#[test]
fn a_browser_that_got_a_window_is_not_what_the_person_saw() {
    let mut case = with(unhide);
    let seen = case.families().remove(0);
    assert_eq!(seen.what, What::Browser);
    case.now.windows.insert(BROWSER);
    let refused = |seen, case: &Case| again(seen, Some(&case.families())).err();
    assert_eq!(refused(&seen, &case), Some(Stays::Window));
    let seen = case.families().remove(0);
    assert_eq!(refused(&seen, &case), None);
}

#[test]
fn a_browser_can_keep_its_data_in_a_build_folder() {
    let with_data_in = |folder: &str, proof: Option<&str>| {
        with(|case| {
            let folder = case.project().join(folder);
            fs::create_dir_all(&folder).unwrap();
            if let Some(proof) = proof {
                fs::write(case.project().join(proof), "").unwrap();
            }
            let data = format!("--user-data-dir={}", folder.display());
            case.details(BROWSER).arguments.push(data);
        })
        .browser()
    };
    let cargo = Some("Cargo.toml");
    assert_eq!(with_data_in("target/edge", cargo), Some(MayStop));
    let node = Some("package.json");
    assert_eq!(
        with_data_in("node_modules/.cache/edge", node),
        Some(MayStop)
    );
    // It can hold a login that a bot needs.
    assert_eq!(with_data_in("target/edge", None), None);
    assert_eq!(with_data_in("session", cargo), None);
    // It would not be in the folder but the folder itself.
    assert_eq!(with_data_in("target", cargo), None);
    // Part of a finished program.
    let inside = "resources/app/node_modules/edge";
    assert_eq!(
        with_data_in(inside, Some("resources/app/package.json")),
        None
    );
}

#[test]
fn a_browser_can_have_helpers_from_its_own_folder() {
    let case = with(|case| {
        case.start(BROWSER + 2, BROWSER, "conhost.exe", &[]);
        case.start(BROWSER + 3, BROWSER, "identity_helper.exe", &[]);
        let helper = r"C:\programs\msedge.exe\143.0\identity_helper.exe";
        case.details(BROWSER + 3).path = helper.into();
    });
    assert_eq!(case.browser(), Some(MayStop));
}

/// Git Bash waits for every program of Windows that it started, also after its own starter ended.
#[test]
fn finds_a_browser_below_the_shells_that_wait_for_it() {
    const TOP: u32 = 80;
    let shells = |case: &mut Case| {
        case.start(TOP, 4, "bash.exe", &["-c", "msedge &"]);
        case.start(TOP + 1, TOP, "conhost.exe", &[]);
        case.program(TOP).created = ago(HOUR * 3);
        case.program(BROWSER).parent = TOP;
    };
    let case = with(shells);
    assert_eq!(case.verdict(TOP), Some(MayStop));
    let case = with(|case| {
        shells(case);
        case.program(BROWSER).created = ago(Duration::from_secs(14 * 60));
    });
    assert_eq!(case.verdict(TOP), Some(Stay(Stays::New)));
    let case = with(|case| {
        shells(case);
        case.start(TOP + 2, TOP, "node.exe", &["test.js"]);
    });
    assert_eq!(case.verdict(TOP), None);
    let case = with(|case| {
        shells(case);
        case.details(TOP).arguments = vec!["bash".into(), "-i".into()];
    });
    assert_eq!(case.verdict(TOP), None);
}

/// A script of a chat runs for hours below one shell and starts one browser after the other.
#[test]
fn the_age_of_a_browser_is_not_the_age_of_its_shell() {
    let case = with(|case| {
        case.transcript(CHAT, Duration::ZERO);
        case.another_browser(300, HOUR * 2);
        for id in 1..LAST_BROWSERS as u32 {
            case.another_browser(300 + id, HOUR);
        }
        case.start(80, 4, "bash.exe", &["-c", "test.sh"]);
        case.program(80).created = ago(HOUR * 5);
        let browser = case.program(BROWSER);
        browser.parent = 80;
        browser.created = ago(Duration::from_secs(20 * 60));
    });
    assert_eq!(case.verdict(80), Some(Stay(Stays::ChatInUse)));
    assert_eq!(case.verdict(300), Some(MayStop));
}

#[test]
fn a_new_browser_stays() {
    let case = with(|case| case.program(BROWSER).created = ago(Duration::from_secs(14 * 60)));
    assert_eq!(case.browser(), Some(Stay(Stays::New)));
}

#[test]
fn only_the_last_browsers_of_a_chat_need_the_chat_to_be_quiet() {
    // Other apps do not say when a chat was used.
    let codex = HashMap::from([(CODEX_CHAT, "x".to_owned())]);
    let claude = Case::new().details[&BROWSER].variables.clone();
    for (marks, last) in [(claude, Stays::ChatInUse), (codex, Stays::Unchecked)] {
        let mut case = with(|case| {
            case.transcript(CHAT, Duration::ZERO);
            case.details(BROWSER).variables.clone_from(&marks);
        });
        // Helpers that work side by side can each have one.
        for id in 1..LAST_BROWSERS as u32 {
            case.another_browser(BROWSER + 50 * id, HOUR);
        }
        assert_eq!(case.browser(), Some(Stay(last)));
        // One of another chat says nothing about this one.
        case.another_browser(500, HOUR);
        case.mark(500, T3_CHAT, "other");
        assert_eq!(case.browser(), Some(Stay(last)));
        case.another_browser(550, HOUR);
        assert_eq!(case.browser(), Some(MayStop));
        for id in [250, 400, 500, 550] {
            assert_eq!(case.verdict(id), Some(Stay(last)), "{id}");
        }
    }
}

/// `/branch` goes on in a chat with a new name, and the old one is never written again.
#[test]
fn the_last_browsers_stay_if_nobody_knows_which_chats_are_open() {
    let started = |time| {
        with(|case| {
            case.start(8, 0, "claude.exe", &[]);
            case.program(8).created = ago(time);
        })
    };
    for mut case in [with(|case| case.unclear = true), started(HOUR * 3)] {
        assert_eq!(case.browser(), Some(Stay(Stays::Unchecked)));
        // The worst days still have an answer.
        for id in 1..=LAST_BROWSERS as u32 {
            case.another_browser(BROWSER + 50 * id, HOUR);
        }
        assert_eq!(case.browser(), Some(MayStop));
    }
    // Another program has its number now.
    assert_eq!(started(HOUR).browser(), Some(MayStop));
}

#[test]
fn the_last_browser_stays_while_its_claude_code_goes_on_in_another_chat() {
    let case = with(|case| {
        case.transcript(OTHER, Duration::ZERO);
        case.open(8, OTHER, r"C:\else".into(), Duration::ZERO);
    });
    assert_eq!(case.browser(), Some(Stay(Stays::ChatInUse)));
}

// Servers

#[test]
fn never_lists_a_server_with_anything_else_in_it() {
    for (name, arguments) in [
        ("postgres.exe", &[][..]),
        ("claude.exe", &[]),
        ("git.exe", &[]),
        // Nobody can see what it does.
        ("bash.exe", &["-c", "x"]),
        ("msedge.exe", &["--headless"]),
        // A person types in these.
        ("cmd.exe", &[]),
        ("cmd.exe", &["/k", "cd", "/code/app"]),
    ] {
        let case = with(|case| case.start(SERVER + 1, SERVER, name, arguments));
        assert_eq!(case.server(), None, "{name}");
    }
    let case = with(|case| {
        case.start(SERVER + 1, SERVER, "cmd.exe", &["/d", "/s", "/c", "vite"]);
        case.start(SERVER + 2, SERVER + 1, "node.exe", &["vite.js"]);
        case.start(SERVER + 3, SERVER + 2, "esbuild.exe", &[]);
        case.start(SERVER + 4, SERVER, "conhost.exe", &[]);
    });
    assert_eq!(case.server(), Some(MayStop));
}

/// `npm run dev &` in Git Bash. Only what is not Git Bash has the marks of the chat.
#[test]
fn finds_a_server_below_the_shells_that_wait_for_it() {
    const TOP: u32 = 80;
    let shells = |case: &mut Case| {
        case.start(TOP, 4, "bash.exe", &["-c", "npm run dev &"]);
        case.start(TOP + 1, TOP, "bash.exe", &["npm", "run", "dev"]);
        for id in [TOP, TOP + 1] {
            case.details(id).variables.clear();
            case.program(id).created = ago(HOUR * 3) + u64::from(id) * 1_000_000;
        }
        case.program(SERVER).parent = TOP + 1;
    };
    assert_eq!(with(shells).verdict(TOP), Some(MayStop));
    // The tool of Claude Code for PowerShell.
    let case = with(|case| {
        shells(case);
        case.program(TOP + 1).name = "pwsh.exe".into();
        case.details(TOP + 1).arguments = ["pwsh", "-NoProfile", "-Command", "npm run dev"]
            .map(String::from)
            .to_vec();
    });
    assert_eq!(case.verdict(TOP), Some(MayStop));
    for typed in [
        &["pwsh"][..],
        &["pwsh", "-NoExit", "-Command", "x"],
        &["pwsh", "-NoLogo"],
    ] {
        let case = with(|case| {
            shells(case);
            case.program(TOP).name = "pwsh.exe".into();
            case.details(TOP).arguments = typed.iter().map(ToString::to_string).collect();
        });
        assert_eq!(case.verdict(TOP), None, "{typed:?}");
    }
    for typed in [
        &["bash"][..],
        &["bash", "--login"],
        &["bash", "-li"],
        &["bash", "-i", "x"],
        &["bash", "-ic", "x"],
        &["bash", "--rcfile", "x"],
        &["bash", "-o", "igncr", "-i"],
    ] {
        let case = with(|case| {
            shells(case);
            case.details(TOP).arguments = typed.iter().map(ToString::to_string).collect();
        });
        assert_eq!(case.verdict(TOP), None, "{typed:?}");
    }
    let case = with(|case| {
        shells(case);
        case.start(TOP + 2, TOP, "node.exe", &["deploy.js"]);
    });
    assert_eq!(case.verdict(TOP), None);
    let case = with(|case| {
        shells(case);
        case.details(SERVER).variables.clear();
    });
    assert_eq!(case.verdict(TOP), None);
}

#[test]
fn never_lists_servers_of_two_chats_as_one() {
    let two = |case: &mut Case| {
        case.start(SERVER + 1, SERVER, "node.exe", &["api.js"]);
        case.listen(SERVER + 1, 3000);
    };
    assert_eq!(with(two).server(), Some(MayStop));
    let case = with(|case| {
        two(case);
        case.mark(SERVER + 1, CLAUDE_CHAT, OTHER);
    });
    assert_eq!(case.server(), None);
}

/// A server can run chats itself, such as a web page for agents.
#[test]
fn never_lists_a_server_that_another_chat_works_below() {
    let below = |case: &mut Case| case.start(SERVER + 1, SERVER, "node.exe", &["build.js"]);
    assert_eq!(with(below).server(), Some(MayStop));
    for mark in [CLAUDE_CHAT, T3_CHAT, CODEX_CHAT, OPEN_CODE_CHAT] {
        let case = with(|case| {
            below(case);
            case.mark(SERVER + 1, mark, OTHER);
        });
        assert_eq!(case.server(), None, "{mark}");
    }
    // Claude Code from npm is `node.exe` too, and has the marks of the chat that started it.
    let case = with(|case| {
        below(case);
        case.transcript(OTHER, HOUR * 9);
        case.open(
            SERVER + 1,
            OTHER,
            case.folder.path().join("elsewhere"),
            HOUR * 9,
        );
    });
    assert_eq!(case.server(), None);
}

/// A server that starts something after 8 quiet hours is in use again.
#[test]
fn a_server_with_a_new_program_is_not_what_the_person_saw() {
    let seen = |change: fn(&mut Case)| {
        let mut case = with(|case| case.start(SERVER + 1, SERVER, "node.exe", &["worker.js"]));
        let seen = case.families().pop().unwrap();
        change(&mut case);
        again(&seen, Some(&case.families())).err()
    };
    assert_eq!(seen(|_| {}), None);
    let new = |case: &mut Case| case.start(SERVER + 2, SERVER, "node.exe", &["worker.js"]);
    assert_eq!(seen(new), Some(Stays::Changed));
    // One less can still go, and Windows starts this one by itself.
    assert_eq!(seen(|case| _ = case.now.programs.pop()), None);
    assert_eq!(
        seen(|case| case.start(SERVER + 2, SERVER, "conhost.exe", &[])),
        None
    );
}

/// Edge starts and ends its own helpers all the time, also when nobody uses it.
#[test]
fn a_browser_with_a_new_helper_is_still_what_the_person_saw() {
    const TOP: u32 = 80;
    let mut case = with(|case| {
        case.start(TOP, 4, "bash.exe", &["-c", "while true; do msedge; done"]);
        case.program(TOP).created = ago(HOUR * 3);
        case.program(BROWSER).parent = TOP;
    });
    let seen = case.families().remove(0);
    assert_eq!(seen.what, What::Browser);
    case.start(BROWSER + 2, BROWSER, "msedge.exe", &["--type=utility"]);
    assert_eq!(again(&seen, Some(&case.families())).err(), None);
    // The shell started another browser since then.
    case.program(BROWSER).created += 1;
    let refused = again(&seen, Some(&case.families())).err();
    assert_eq!(refused, Some(Stays::Changed));
}

#[test]
fn never_lists_a_script_a_debugger_or_a_shared_helper() {
    let case = with(|case| case.now.connections.clear());
    assert_eq!(case.server(), None);
    let case = with(|case| case.details(SERVER).arguments.push("--inspect=0".into()));
    assert_eq!(case.server(), None);
    let case = with(|case| case.mark(SERVER, NODE_OPTIONS, "--no-warnings --inspect"));
    assert_eq!(case.server(), None);
    let case = with(|case| case.mark(SERVER, PM2, "x"));
    assert_eq!(case.server(), None);
}

#[test]
fn a_server_stays_while_its_chat_is_in_use() {
    let case = with(|case| case.transcript(CHAT, HOUR * 7));
    assert_eq!(case.server(), Some(Stay(Stays::ChatInUse)));
    let case = with(|case| case.open(8, CHAT, case.project(), HOUR * 7));
    assert_eq!(case.server(), Some(Stay(Stays::ChatInUse)));
    let case = with(|case| case.open(8, CHAT, case.project(), HOUR * 9));
    assert_eq!(case.server(), Some(MayStop));
}

#[test]
fn a_server_stays_while_its_claude_code_goes_on_in_another_chat() {
    let elsewhere = |program| with(|case| case.open(program, OTHER, r"C:\else".into(), HOUR));
    assert_eq!(elsewhere(8).server(), Some(Stay(Stays::ChatInUse)));
    assert_eq!(elsewhere(12).server(), Some(MayStop));
}

/// What a chat starts gets its marks, and hands them on. So a Codex that Claude Code started has
/// the marks of both.
#[test]
fn a_claude_chat_says_nothing_about_a_chat_of_another_app() {
    for mark in [CODEX_CHAT, OPEN_CODE_CHAT] {
        let case = with(|case| {
            for id in [SERVER, BROWSER] {
                case.mark(id, mark, "x");
            }
        });
        assert_eq!(case.server(), Some(Stay(Stays::Unchecked)));
        assert_eq!(case.browser(), Some(Stay(Stays::Unchecked)));
    }
}

#[test]
fn a_server_stays_if_nobody_knows_its_chat() {
    let case = with(|case| case.mark(SERVER, CLAUDE_CHAT, OTHER));
    assert_eq!(case.server(), Some(Stay(Stays::Unchecked)));
    let case = with(|case| case.unclear = true);
    assert_eq!(case.server(), Some(Stay(Stays::Unchecked)));
    // Its Claude Code runs and is not in the list of open chats, so the list says too little.
    let started = |time| {
        with(|case| {
            case.start(8, 0, "claude.exe", &[]);
            case.program(8).created = ago(time);
        })
    };
    assert_eq!(started(HOUR * 3).server(), Some(Stay(Stays::Unchecked)));
    // Another program has its number now.
    assert_eq!(started(HOUR).server(), Some(MayStop));
}

#[test]
fn a_server_with_a_connection_to_another_computer_stays() {
    let far = |remote: [u8; 4]| {
        with(|case| {
            case.now.connections.push(Connection {
                id: SERVER,
                local: ([192, 0, 2, 1], 50_000).into(),
                remote: Some((remote, 443).into()),
            });
        })
    };
    assert_eq!(far([192, 0, 2, 7]).server(), Some(Stay(Stays::Connected)));
    // A database on this PC does not need the server.
    assert_eq!(far([127, 0, 0, 1]).server(), Some(MayStop));
}

#[test]
fn a_left_browser_does_not_keep_the_server_that_it_shows() {
    let case = with(|case| case.connect(BROWSER + 1, SERVER, 5173));
    assert_eq!(case.server(), Some(MayStop));
    let case = with(|case| {
        case.connect(BROWSER + 1, SERVER, 5173);
        case.program(BROWSER).created = ago(Duration::ZERO);
        case.program(BROWSER + 1).created = ago(Duration::ZERO);
    });
    assert_eq!(case.server(), Some(Stay(Stays::Connected)));
    // An older browser of a chat at work can still look at it.
    let case = with(|case| {
        case.transcript(OTHER, Duration::ZERO);
        case.mark(BROWSER, CLAUDE_CHAT, OTHER);
        for id in 0..LAST_BROWSERS as u32 {
            case.another_browser(300 + id, HOUR);
        }
        case.connect(BROWSER + 1, SERVER, 5173);
    });
    assert_eq!(case.browser(), Some(MayStop));
    assert_eq!(case.server(), Some(Stay(Stays::Connected)));
    // A person can look at it in a window.
    let case = with_open_window(|case| case.connect(BROWSER + 1, SERVER, 5173));
    assert_eq!(case.browser(), Some(MayStop));
    assert_eq!(case.server(), Some(Stay(Stays::Connected)));
}

#[test]
fn a_server_that_does_something_stays() {
    let (short, second, hour) = (Duration::from_millis(1), Duration::from_secs(1), HOUR);
    // A core gives 10,000,000 units each second, and Windows counts in steps of 156,250.
    for (ago, cpu, written, verdict) in [
        (second, 500_000, 0, MayStop),
        (second, 500_100, 0, Stay(Stays::Working)),
        (second, 0, 4096, MayStop),
        (second, 0, 4097, Stay(Stays::Working)),
        (short, 156_250, 0, MayStop),
        // Storybook writes 46 bytes each second for nobody.
        (hour, 0, 46 * 3600, MayStop),
        (hour, 0, 1025 * 3600, Stay(Stays::Working)),
    ] {
        let case = with(|case| {
            case.look(ago);
            case.program(SERVER).cpu = cpu;
            case.program(SERVER).written = written;
        });
        assert_eq!(case.server(), Some(verdict), "{ago:?} {cpu} {written}");
    }
    // Everything that a new child did, it did just now.
    let case = with(|case| {
        case.look(second);
        case.start(SERVER + 1, SERVER, "node.exe", &[]);
        case.program(SERVER + 1).cpu = 600_000;
    });
    assert_eq!(case.server(), Some(Stay(Stays::Working)));
}

#[test]
fn a_server_stays_while_another_chat_works_in_its_project() {
    let another = |path: &str, quiet_for| {
        with(|case| {
            case.transcript(OTHER, quiet_for);
            case.open(12, OTHER, case.folder.path().join(path), quiet_for);
        })
        .server()
    };
    for path in ["code/app", "code/app/src", "code"] {
        assert_eq!(another(path, HOUR), Some(Stay(Stays::OtherChat)), "{path}");
        assert_eq!(another(path, HOUR * 9), Some(MayStop), "{path}");
    }
    assert_eq!(another("code/app-two", HOUR), Some(MayStop));
    // Above the home folder, so it says nothing about this project.
    assert_eq!(another("", HOUR), Some(MayStop));
}

#[test]
fn a_server_stays_unchecked_while_an_open_chat_cannot_be_read() {
    for (program, folder) in [(12, "code/app"), (8, "elsewhere")] {
        let case = with(|case| {
            case.transcript(OTHER, HOUR * 9);
            case.open(program, OTHER, case.folder.path().join(folder), HOUR * 9);
        });
        assert_eq!(case.server(), Some(MayStop), "{folder}");
        let helpers = case.folder.path().join("home/.claude/projects/C--app");
        let helpers = helpers.join(OTHER);
        fs::create_dir(&helpers).unwrap();
        rights(&helpers, &["/deny", "*S-1-1-0:(RD)"]);
        let server = case.server();
        rights(&helpers, &["/reset"]);
        assert_eq!(server, Some(Stay(Stays::Unchecked)), "{folder}");
    }
}

#[test]
fn a_server_stays_for_a_chat_whose_folder_is_gone() {
    let case = with(|case| {
        let link = case.folder.path().join("link");
        junction(&link, &case.folder.path().join("code"));
        case.transcript(OTHER, HOUR);
        case.open(12, OTHER, link.join("app/deleted/folder"), HOUR);
    });
    assert_eq!(case.server(), Some(Stay(Stays::OtherChat)));
}

#[test]
fn servers_of_a_chat_stay_together() {
    let case = with(|case| case.start(300, 4, "python.exe", &["test.py"]));
    assert_eq!(case.server(), Some(Stay(Stays::Together)));
    let case = with(|case| {
        case.start(300, 4, "python.exe", &["test.py"]);
        case.mark(300, CLAUDE_CHAT, OTHER);
    });
    assert_eq!(case.server(), Some(MayStop));
    // Nobody knows which chat this one belongs to.
    let mut case = with(|case| {
        case.start(300, 4, "python3.12.exe", &["test.py"]);
        case.details.remove(&300);
    });
    assert_eq!(case.server(), Some(Stay(Stays::Unchecked)));
    // It is only just starting, or has ended meanwhile.
    case.program(300).created = ago(Duration::from_secs(1));
    assert_eq!(case.server(), Some(MayStop));
    // It hands on the address of the server to other people.
    let case = with(|case| case.start(300, 4, "cloudflared.exe", &["tunnel"]));
    assert_eq!(case.server(), Some(Stay(Stays::Together)));

    let second = |case: &mut Case| {
        case.start(300, 4, "node.exe", &["server.js"]);
        case.listen(300, 3000);
    };
    let case = with(second);
    assert_eq!(case.verdict(300), Some(MayStop));
    assert_eq!(case.server(), Some(MayStop));
    let case = with(|case| {
        second(case);
        case.now.windows.insert(300);
    });
    assert_eq!(case.verdict(300), Some(Stay(Stays::Window)));
    assert_eq!(case.server(), Some(Stay(Stays::Together)));
}

#[test]
fn names_the_tool_or_the_file_and_never_another_argument() {
    let runs = |arguments: &[&str]| {
        let case = with(|case| {
            for file in [
                "server.js",
                "node_modules/.pnpm/vite@8/node_modules/vite/bin/vite.js",
                "node_modules/@remix-run/dev/cli.js",
                "node_modules/.bin/vite",
            ] {
                let file = case.project().join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, "").unwrap();
            }
            let arguments = std::iter::once(&"node").chain(arguments);
            case.details(SERVER).arguments = arguments.map(ToString::to_string).collect();
        });
        let families = case.families();
        families.last().unwrap().runs.clone()
    };
    let vite = r"node_modules\.pnpm\vite@8\node_modules\vite\bin\vite.js";
    assert_eq!(runs(&[vite, "--port", "1"]).as_deref(), Some("vite"));
    // How the start files of npm write it.
    let vite = r"node_modules\.bin\\..\vite\bin\vite.js";
    assert_eq!(runs(&[vite]).as_deref(), Some("vite"));
    let scoped = r"node_modules\@remix-run\dev\cli.js";
    assert_eq!(runs(&[scoped]).as_deref(), Some("@remix-run/dev"));
    assert_eq!(
        runs(&["--no-warnings", "server.js"]).as_deref(),
        Some("server.js")
    );
    // Not a file on this PC. Asking another computer for it would show that one a password hash.
    let far = r"\\localhost\C$\Windows\win.ini";
    assert_eq!(runs(&[far]), None);
    assert_eq!(runs(&["--token", "secret"]), None);
    assert_eq!(runs(&["-e", "secret()"]), None);
    let code = "require('./node_modules/ws');serve({token:'secret'});fetch('https://x')";
    assert_eq!(runs(&["-e", code]), None);
}
