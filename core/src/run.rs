//! Runs a program that gets all it needs through its input, and waits for its answer. The `curl`
//! of Windows is one, so ByteBroom needs no network code of its own.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::job::Job;
use crate::reach::windows_folder;

/// Far more than any real answer.
const LONGEST: u64 = 4 << 20;
/// How long an app that ended may still hold on to its output through a program that it left.
const LEFT_OPEN: Duration = Duration::from_secs(2);

/// Never a file of this name from another folder, because it can get a key.
pub fn curl() -> Option<PathBuf> {
    let curl = windows_folder()?.join("System32").join("curl.exe");
    curl.is_file().then_some(curl)
}

/// Everything else comes through the input, because other programs can read a command line.
/// `--disable` leaves out the person's own settings for `curl`.
pub const CURL_ARGUMENTS: [&str; 3] = ["--disable", "--config", "-"];

/// `check` sees each line of the answer, and an error from it ends the program.
pub fn run(
    program: &Path,
    arguments: &[&str],
    text: String,
    folder: &Path,
    stop: &AtomicBool,
    limit: Duration,
    check: impl Fn(&str) -> Result<(), String>,
) -> Result<String, String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Before the app gets anything.
    if stop.load(SeqCst) {
        return Err("stopped".into());
    }
    // Ends the app and all it started, however this function is left.
    let job = Job::create(None).map_err(|error| error.to_string())?;
    let mut child = Command::new(program)
        .args(arguments)
        .current_dir(folder)
        // Otherwise a script such as `codex.cmd` would first look for `node` in `folder`.
        .env("NoDefaultCurrentDirectoryInExePath", "1")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // Can hold private paths, and nothing reads it.
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Err(error) = job.add(&child) {
        let _ = child.kill();
        return Err(error.to_string());
    }

    let (mut input, output) = (child.stdin.take(), child.stdout.take());
    std::thread::spawn(move || {
        // An app that ends early does not read it all.
        let _ = input.as_mut().map(|to| to.write_all(text.as_bytes()));
    });
    let output = output.ok_or("the app has no output")?;
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output.take(LONGEST)).lines() {
            // Nobody listens any more after a stop.
            if send.send(line).is_err() {
                return;
            }
        }
    });

    let end = Instant::now() + limit;
    let mut text = String::new();
    let mut ended = None;
    loop {
        if stop.load(SeqCst) {
            return Err("stopped".into());
        }
        if Instant::now() > end {
            return Err("the app took too long".into());
        }
        match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(line)) => {
                check(&line)?;
                text.push_str(&line);
                text.push('\n');
            }
            Ok(Err(error)) => return Err(error.to_string()),
            Err(RecvTimeoutError::Timeout) => {
                if ended.is_none() && child.try_wait().is_ok_and(|status| status.is_some()) {
                    ended = Some(Instant::now());
                }
                if ended.is_some_and(|ended| ended.elapsed() > LEFT_OPEN) {
                    return Ok(text);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(text),
        }
    }
}
