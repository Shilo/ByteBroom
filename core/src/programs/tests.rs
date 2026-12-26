//! Tests with real programs. All of them are copies of this test program, and each is in a job of
//! its test before it does anything, so it ends with the test in any case.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs, thread};

use tempfile::TempDir;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetMessageW, IsWindow, MSG, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

use super::details::details;
use super::reach::{OnlyJob, Reach};
use super::shown::Stays;
use super::stop::Held;
use super::world::{Running, World};
use super::{Look, look};
use crate::ai_apps::Places;
use crate::recycle::held::Bins;
use crate::scan::tests::set_time;

/// Tells a copy that it is one. The value is one of the marks that `details` has to find.
const MARK: &str = "BYTEBROOM_PRETEND";
const LIMIT: Duration = Duration::from_secs(60);

/// Tells a copy that nobody talks to it, and that it is a server from the start.
const SERVE: &str = "BYTEBROOM_SERVE";
/// A server works as long as its folder has a file with this name.
const WORK: &str = "work";
/// A program with a window leaves this file when it was asked to close.
const CLOSED: &str = "closed";

/// A window that Windows counts as visible, and yet no person sees it: it is nowhere on the screen,
/// draws nothing, and takes no focus.
fn open_window() -> HWND {
    let extra = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
    let style = WS_POPUP | WS_VISIBLE;
    let (class, title) = (w!("STATIC"), w!("ByteBroom test"));
    // SAFETY: the texts are constants, and the class belongs to Windows.
    let window = unsafe {
        CreateWindowExW(
            extra, class, title, style, -9999, -9999, 1, 1, None, None, None, None,
        )
    };
    window.unwrap()
}

/// Until its window is closed.
fn wait_for_close() {
    let mut message = MSG::default();
    // SAFETY: the pointers outlive the calls, and the window belongs to this thread.
    unsafe {
        let window = open_window();
        while IsWindow(Some(window)).as_bool() && GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    }
}

/// Not a test: what a copy does. It obeys one word per line, and then waits for its end.
#[test]
#[ignore = "only for the programs that other tests start"]
fn pretend() {
    if env::var_os(MARK).is_none() {
        return;
    }
    let (mut ports, mut children) = (Vec::new(), Vec::new());
    let listen = || TcpListener::bind("127.0.0.1:0").unwrap();
    let copy = || copy_of(&env::current_exe().unwrap());
    if env::var_os(SERVE).is_some() {
        ports.push(listen());
    }
    for word in std::io::stdin().lines() {
        match word.unwrap().as_str() {
            "listen" => ports.push(listen()),
            "start" => children.push(copy().spawn().unwrap()),
            "serve" => children.push(copy().env(SERVE, "").spawn().unwrap()),
            "leave" => return,
            "window" => {
                wait_for_close();
                return fs::write(CLOSED, "").unwrap();
            }
            "stuck" => _ = open_window(),
            _ => unreachable!(),
        }
    }
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        let now = Instant::now();
        while Path::new(WORK).exists() && now.elapsed() < Duration::from_millis(50) {}
        thread::sleep(Duration::from_millis(50));
    }
}

fn copy_of(program: &Path) -> Command {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command
        .args(["programs::tests::pretend", "--exact", "--ignored"])
        .args(["--nocapture", r#"two words, a "quote" and a \"#])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// A folder with a copy of this program. The fields go in this order: first the job with
/// everything that runs in it, then the file, which Windows gives free only after that.
struct Stage {
    job: OnlyJob,
    reach: Reach,
    program: Copy,
    folder: TempDir,
}

struct Copy(PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let start = Instant::now();
        while fs::remove_file(&self.0).is_err() && start.elapsed() < LIMIT {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Stage {
    fn new() -> Stage {
        let folder = TempDir::new().unwrap();
        let program = Copy(folder.path().join("node.exe"));
        fs::copy(env::current_exe().unwrap(), &program.0).unwrap();
        Stage {
            job: OnlyJob::create(folder.path()).unwrap(),
            reach: Reach::Only(OnlyJob::open(folder.path()).unwrap()),
            program,
            folder,
        }
    }

    fn start(&self) -> Pretend {
        self.start_for("")
    }

    /// Marked as the program of an ended chat.
    fn start_for(&self, chat: &str) -> Pretend {
        let child = copy_of(&self.program.0)
            // Windows gives out only multiples of 4, so this Claude is always gone.
            .env("CLAUDE_PID", "1")
            .env("CLAUDE_CODE_SESSION_ID", chat)
            .env(MARK, "a mark")
            .env("BYTEBROOM_SECRET", "a secret")
            .current_dir(self.folder.path())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        // It does nothing before it is told to.
        self.job.add(&child).unwrap();
        let running = until(|| find(child.id()));
        Pretend { child, running }
    }
}

/// Two servers that chats left behind, and the invented places of these chats.
struct Left {
    stage: Stage,
    places: Places,
    old: Running,
    new: Running,
}

impl Left {
    fn new() -> Left {
        let stage = Stage::new();
        let places = Places {
            home: stage.folder.path().join("home"),
            temp: stage.folder.path().join("temp"),
            downloads: None,
            bins: Bins::default(),
            ..Places::default()
        };
        let chats = places.home.join(".claude/projects/C--app");
        fs::create_dir_all(&chats).unwrap();
        fs::create_dir_all(places.home.join(".claude/sessions")).unwrap();
        let leave = |age| {
            // Other tests run now, and servers of one chat depend on each other.
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let (test, next) = (std::process::id(), NEXT.fetch_add(1, Relaxed));
            let chat = format!("{test:08x}-0000-4000-8000-{next:012x}");
            let file = chats.join(format!("{chat}.jsonl"));
            fs::write(&file, "{}").unwrap();
            set_time(&file, SystemTime::now() - age);
            let mut parent = stage.start_for(&chat);
            parent.say("serve");
            let server = until(|| parent.family().get(1).cloned());
            let world = || World::now().unwrap();
            until(|| world().ports(server.id).first().copied());
            // One that has just started cannot always be read.
            until(|| details(&server, &[]));
            parent.say("leave");
            parent.child.wait().unwrap();
            until(|| world().parent_of(&server).is_none().then_some(()));
            server
        };
        let hour = Duration::from_secs(60 * 60);
        Left {
            old: leave(hour * 9),
            new: leave(hour),
            places,
            stage,
        }
    }

    fn look(&self) -> Look {
        look(&self.places, Some(&self.stage.reach)).unwrap()
    }
}

struct Pretend {
    child: Child,
    running: Running,
}

impl Pretend {
    fn say(&mut self, word: &str) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{word}").unwrap();
    }

    /// Starts a child and waits until it can be seen.
    fn start(&mut self) -> Running {
        let before = self.family().len();
        self.say("start");
        until(|| {
            let mut family = self.family();
            (family.len() > before).then(|| family.pop()).flatten()
        })
    }

    /// Windows gives each of them a `conhost.exe` too.
    fn family(&self) -> Vec<Running> {
        let world = World::now().unwrap();
        let below = world.below(&self.running).into_iter().cloned();
        let mut family: Vec<Running> = below.filter(|program| program.name == "node.exe").collect();
        family.insert(0, self.running.clone());
        family.sort_by_key(|program| program.created);
        family
    }
}

fn until<T>(mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < LIMIT, "waited too long");
        thread::sleep(Duration::from_millis(20));
    }
}

fn find(id: u32) -> Option<Running> {
    let mut programs = World::now().unwrap().programs.into_iter();
    programs.find(|program| program.id == id)
}

fn runs(program: &Running) -> bool {
    find(program.id).is_some_and(|now| now.is(program))
}

fn refusal(members: &[&Running], reach: &Reach) -> Option<Stays> {
    Held::open(members.iter().copied(), reach).err()
}

#[test]
fn reads_what_a_program_was_started_with() {
    let stage = Stage::new();
    let program = stage.start().running;
    assert_eq!(program.name, "node.exe");
    assert!(program.memory > 0);

    let details = until(|| details(&program, &[MARK, "BYTEBROOM_MISSING"]));
    let real = |path: &Path| fs::canonicalize(path).unwrap();
    assert!(real(&details.path) == real(&stage.program.0));
    assert!(real(&details.folder) == real(stage.folder.path()));
    assert!(details.arguments[1..4] == ["programs::tests::pretend", "--exact", "--ignored"]);
    assert!(details.arguments[5..] == [r#"two words, a "quote" and a \"#]);
    assert!(details.variables.len() == 1 && details.variables[MARK] == "a mark");
    assert!(details.same_user);
    assert_eq!(format!("{details:?}"), "Details(not shown)");
}

#[test]
fn tells_nothing_about_another_program_with_the_same_id() {
    let stage = Stage::new();
    let mut program = stage.start().running;
    program.created -= 1;
    assert!(details(&program, &[]).is_none());
}

#[test]
fn a_child_outlives_its_parent() {
    let stage = Stage::new();
    let mut parent = stage.start();
    assert_eq!(parent.family().len(), 1);
    let child = parent.start();
    let world = World::now().unwrap();
    assert!(world.parent_of(&child).unwrap().is(&parent.running));

    parent.say("leave");
    parent.child.wait().unwrap();
    // `Child` still holds the parent, so its id cannot come back.
    until(|| (!runs(&parent.running)).then_some(()));
    let world = World::now().unwrap();
    assert!(runs(&child));
    assert_eq!(world.parent_of(&child), None);
    assert!(world.below(&parent.running).iter().any(|p| p.is(&child)));
}

#[test]
fn sees_who_is_connected() {
    let stage = Stage::new();
    let mut server = stage.start();
    let id = server.running.id;
    let look = || World::now().unwrap();
    assert!(look().ports(id).is_empty());

    server.say("listen");
    let port = until(|| look().ports(id).first().copied());
    let clients = look().clients(id);
    assert!(clients.programs.is_empty() && !clients.others);

    let client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let clients = until(|| Some(look().clients(id)).filter(|c| !c.programs.is_empty()));
    assert_eq!(clients.programs, BTreeSet::from([std::process::id()]));
    assert!(!clients.others);

    drop(client);
    until(|| look().clients(id).programs.is_empty().then_some(()));
}

#[test]
fn ends_a_whole_family_with_the_parents_first() {
    let stage = Stage::new();
    let mut top = stage.start();
    top.say("listen");
    top.start();
    top.start();
    let family = top.family();
    assert_eq!(family.len(), 3);

    let held = Held::open(family.iter().rev(), &stage.reach).unwrap();
    let order: Vec<_> = held.0.iter().map(|(program, _)| program.clone()).collect();
    assert_eq!(order, family);
    assert!(family.iter().all(runs));

    held.end();
    assert_eq!(held.left(), Vec::<&Running>::new());
    // They are still held here, and yet no look finds them any more.
    until(|| (!family.iter().any(runs)).then_some(()));
    assert_eq!(top.child.wait().unwrap().code(), Some(1));
}

/// Such as an Edge that is stopped without that: Windows keeps its tabs in Alt+Tab.
#[test]
fn asks_a_window_to_close_and_touches_no_other() {
    let stage = Stage::new();
    let (mut polite, mut stuck, mut other) = (stage.start(), stage.start(), stage.start());
    polite.say("window");
    stuck.say("stuck");
    other.say("window");
    let has_window = |id| World::now().unwrap().has_window(id);
    for program in [&polite, &stuck, &other] {
        until(|| has_window(program.running.id).then_some(()));
    }

    let held = Held::open([&polite.running, &stuck.running].into_iter(), &stage.reach).unwrap();
    held.close();
    until(|| stage.folder.path().join(CLOSED).exists().then_some(()));
    assert_eq!(polite.child.wait().unwrap().code(), Some(0));
    // It does not answer, so it has to be stopped.
    assert!(!held.ends_within(Duration::from_millis(100)));
    assert!(runs(&stuck.running));
    held.end();
    assert!(held.ends_within(LIMIT) && held.left().is_empty());
    assert!(runs(&other.running) && has_window(other.running.id));
}

#[test]
fn refuses_what_is_not_the_program_that_was_seen() {
    let stage = Stage::new();
    let program = stage.start();
    assert_eq!(refusal(&[&program.running], &stage.reach), None);
    let mut other = program.running.clone();
    other.created -= 1;
    assert_eq!(refusal(&[&other], &stage.reach), Some(Stays::Changed));
    assert!(runs(&program.running));
}

#[test]
fn refuses_a_program_that_has_ended() {
    let stage = Stage::new();
    let mut program = stage.start();
    program.say("leave");
    // `Child` still holds it, so Windows still opens it.
    program.child.wait().unwrap();
    let refused = refusal(&[&program.running], &stage.reach);
    assert_eq!(refused, Some(Stays::Changed));
    assert!(details(&program.running, &[]).is_none());
    let Pretend { child, running } = program;
    drop(child);
    assert!(details(&running, &[]).is_none());
    let refused = refusal(&[&running], &stage.reach);
    assert_eq!(refused, Some(Stays::Changed));
}

#[test]
fn stops_a_left_server_and_nothing_else() {
    let left = Left::new();
    let look = left.look();
    let rows = look.shown().rows;
    let stays: BTreeSet<_> = rows.iter().map(|row| row.stays).collect();
    assert_eq!(stays, BTreeSet::from([None, Some(Stays::ChatInUse)]));
    assert_eq!(rows.len(), 2);
    let id = |stays| rows.iter().find(|row| row.stays == stays).unwrap().id;
    let (old, new) = (id(None), id(Some(Stays::ChatInUse)));

    // A number from another look means nothing.
    assert!(
        look.stop(&[old + 100], &left.places, &left.stage.reach)
            .is_empty()
    );
    assert!(runs(&left.old));

    let mut results = look.stop(&[old, new], &left.places, &left.stage.reach);
    results.sort_by_key(|result| result.id);
    let outcome: Vec<_> = results.iter().map(|r| (r.id, r.count, r.stays)).collect();
    let mut expected = [(old, 1, None), (new, 0, Some(Stays::ChatInUse))];
    expected.sort_by_key(|result| result.0);
    assert_eq!(outcome, expected);
    assert!(results.iter().any(|result| result.memory > 0));
    assert!(!runs(&left.old) && runs(&left.new));

    // It is gone, so the same number cannot stop anything any more.
    let again = look.stop(&[old], &left.places, &left.stage.reach);
    assert_eq!((again[0].count, again[0].stays), (0, Some(Stays::Changed)));
}

#[test]
fn never_stops_a_row_that_was_shown_as_staying() {
    let left = Left::new();
    let look = left.look();
    let rows = look.shown().rows;
    let id = rows.iter().find(|row| row.stays.is_some()).unwrap().id;
    // Its chat gets quiet after the look.
    let chats = left.places.home.join(".claude/projects/C--app");
    for file in fs::read_dir(chats).unwrap() {
        let night = Duration::from_secs(9 * 60 * 60);
        set_time(&file.unwrap().path(), SystemTime::now() - night);
    }
    let results = look.stop(&[id], &left.places, &left.stage.reach);
    let outcome = (results[0].count, results[0].stays);
    assert_eq!(outcome, (0, Some(Stays::ChatInUse)));
    assert!(runs(&left.new));
}

#[test]
fn keeps_a_server_that_does_something_after_the_look() {
    let left = Left::new();
    let look = left.look();
    let rows = look.shown().rows;
    let id = rows.iter().find(|row| row.stays.is_none()).unwrap().id;
    fs::write(left.stage.folder.path().join(WORK), "").unwrap();
    let results = look.stop(&[id], &left.places, &left.stage.reach);
    let outcome = (results[0].count, results[0].memory, results[0].stays);
    assert_eq!(outcome, (0, 0, Some(Stays::Working)));
    assert!(runs(&left.old));
}

#[test]
fn keeps_a_server_that_this_build_may_not_stop() {
    let left = Left::new();
    let look = left.look();
    let rows = look.shown().rows;
    let id = rows.iter().find(|row| row.stays.is_none()).unwrap().id;
    let other = Stage::new();
    let results = look.stop(&[id], &left.places, &other.reach);
    assert_eq!(results[0].stays, Some(Stays::Refused));
    assert!(runs(&left.old));
}

#[test]
fn reaches_only_programs_in_its_own_job() {
    let (stage, other) = (Stage::new(), Stage::new());
    let inside = stage.start().running;
    let outside = other.start().running;
    let me = until(|| find(std::process::id()));
    for stranger in [&outside, &me] {
        // One stranger is enough to leave the others alone.
        for members in [&[stranger][..], &[&inside, stranger]] {
            assert_eq!(refusal(members, &stage.reach), Some(Stays::Refused));
        }
    }
    assert!(runs(&inside) && runs(&outside));
}

#[test]
fn a_job_is_made_once_and_ends_with_its_programs() {
    let folder = TempDir::new().unwrap();
    let kind = |job: std::io::Result<OnlyJob>| job.err().map(|error| error.kind());
    assert!(OnlyJob::open(folder.path()).is_err());
    let missing = folder.path().join("missing");
    assert_eq!(kind(OnlyJob::create(&missing)), Some(ErrorKind::NotFound));

    let stage = Stage::new();
    let taken = OnlyJob::create(stage.folder.path());
    assert_eq!(kind(taken), Some(ErrorKind::AlreadyExists));
    let mut top = stage.start();
    let child = top.start();
    drop(stage);
    until(|| (!runs(&top.running) && !runs(&child)).then_some(()));
}
