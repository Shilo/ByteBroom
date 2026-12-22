//! Starts pretend leftovers, to try out stopping them with a development build. That one can stop
//! only what this example started.
//!
//! `cargo run --example leftovers -- <folder>`, then start the app with that folder in
//! `BYTEBROOM_ONLY`. Everything ends when Enter is pressed here or when this is closed.
//! The pretend programs are copies of this example, and all their chats are invented.

use std::error::Error;
use std::fs::FileTimes;
use std::io::{Write, stdin};
use std::net::TcpListener;
use std::os::windows::fs::FileTimesExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};

use bytebroom_core::programs::reach::OnlyJob;
use bytebroom_core::programs::world::World;
use serde_json::json;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HOUR: Duration = Duration::from_secs(60 * 60);
/// Windows gives out only multiples of 4, so this program is always gone.
const GONE: u32 = 1;

fn main() -> Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["pretend", "start", what] => start_and_leave(what),
        ["pretend", what] => pretend(what),
        [folder] => run(Path::new(folder)),
        _ => Err("name one folder".into()),
    }
}

fn run(folder: &Path) -> Result<()> {
    let sessions = folder.join("home/.claude/sessions");
    let chats = folder.join("home/.claude/projects/pretend");
    let project = folder.join("home/pretend-shop");
    for folder in [&sessions, &chats, &project, &folder.join("temp")] {
        fs::create_dir_all(folder)?;
    }
    fs::write(project.join("server.js"), "")?;
    let job = OnlyJob::create(folder)
        .map_err(|error| format!("maybe this already runs for the same folder: {error}"))?;
    let (node, claude) = (folder.join("node.exe"), folder.join("claude.exe"));
    for copy in [&node, &claude] {
        fs::copy(env::current_exe()?, copy)?;
    }

    let claude = start(&job, &claude, &project, &["wait"], &[])?;
    let session = sessions.join(format!("{}.json", claude.id()));
    for (number, (what, owner, quiet_for, text)) in [
        (
            "serve",
            GONE,
            HOUR * 9,
            "A server of an ended chat, may be stopped",
        ),
        (
            "serve",
            claude.id(),
            HOUR * 9,
            "A server of a quiet open chat, may be stopped",
        ),
        (
            "serve",
            GONE,
            HOUR,
            "A server of a chat that ended an hour ago, stays",
        ),
        ("work", GONE, HOUR * 9, "A busy server, stays"),
        ("wait", GONE, HOUR * 9, "A script without a port, not shown"),
    ]
    .into_iter()
    .enumerate()
    {
        let chat = format!("00000000-0000-4000-8000-{number:012}");
        let transcript = fs::File::create(chats.join(format!("{chat}.jsonl")))?;
        let used = SystemTime::now() - quiet_for;
        // A new file counts as used, also with an old date in it.
        transcript.set_times(FileTimes::new().set_modified(used).set_created(used))?;
        if owner == claude.id() {
            fs::write(&session, open_session(owner, &chat, &project, quiet_for)?)?;
        }
        let owner = owner.to_string();
        let marks = [("CLAUDE_PID", &*owner), ("CLAUDE_CODE_SESSION_ID", &chat)];
        // The one that starts it has to be gone, as for a real one.
        start(&job, &node, &project, &["start", what], &marks)?.wait()?;
        println!("{text}.");
    }
    println!("Press Enter to end them.");
    stdin().read_line(&mut String::new())?;
    fs::remove_file(session)?;
    Ok(())
}

/// What Claude Code writes about an open chat, as far as ByteBroom reads it.
fn open_session(id: u32, chat: &str, folder: &Path, quiet_for: Duration) -> Result<String> {
    let world = World::now().ok_or("Windows does not tell what runs")?;
    let claude = world.programs.iter().find(|program| program.id == id);
    let quiet_since = SystemTime::now() - quiet_for;
    let session = json!({
        "pid": id,
        "sessionId": chat,
        "cwd": folder,
        "procStart": claude.ok_or("the pretend chat ended")?.created.to_string(),
        "kind": "interactive",
        "status": "idle",
        "statusUpdatedAt": quiet_since.duration_since(UNIX_EPOCH)?.as_millis() as u64,
    });
    Ok(session.to_string())
}

/// The program waits for a line, so that it can start nothing before it is in the job.
fn start(
    job: &OnlyJob,
    program: &Path,
    folder: &Path,
    what: &[&str],
    marks: &[(&str, &str)],
) -> Result<Child> {
    let mut child = copy_of(program, what)
        .current_dir(folder)
        // This example can be started from an AI app too, and would hand on the marks of that.
        .env_clear()
        // Windows needs it for network connections.
        .envs(env::var_os("SystemRoot").map(|folder| ("SystemRoot", folder)))
        .envs(marks.iter().copied())
        .stdin(Stdio::piped())
        .spawn()?;
    job.add(&child)?;
    writeln!(child.stdin.as_mut().ok_or("no input")?)?;
    Ok(child)
}

fn copy_of(program: &Path, what: &[&str]) -> Command {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command
        .arg("pretend")
        .args(what)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn start_and_leave(what: &str) -> Result<()> {
    // Without a line, this one is not in the job.
    if stdin().read_line(&mut String::new())? == 0 {
        return Err("not told to start".into());
    }
    copy_of(&env::current_exe()?, &[what]).spawn()?;
    Ok(())
}

fn pretend(what: &str) -> Result<()> {
    let _server = match what {
        "serve" | "work" => Some(TcpListener::bind("127.0.0.1:0")?),
        _ => None,
    };
    loop {
        // About a fifth of one processor core.
        let start = Instant::now();
        while what == "work" && start.elapsed() < Duration::from_millis(20) {}
        thread::sleep(Duration::from_millis(80));
    }
}
