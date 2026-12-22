//! Asks the installed Git about checkouts and branches. Only `change` writes.
//!
//! A repository can configure programs for Git to run. Every call here switches those off, so
//! that looking at a downloaded project never starts anything from it.

pub mod branches;
pub mod change;
pub mod checkout;
pub mod reach;

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::reach::stays_here;

const LIMIT: Duration = Duration::from_secs(60);

/// Git could not answer, so nothing may be concluded.
#[derive(Debug, PartialEq, Eq)]
pub struct Failed;

pub type Answer<T> = Result<T, Failed>;

pub struct Git {
    /// The full path. `None` when Git is not installed.
    program: Option<PathBuf>,
    limit: Duration,
}

/// One checkout, or Git's own folder.
pub struct Repo<'a> {
    git: &'a Git,
    folder: PathBuf,
    /// Whether Git stays on this PC when it runs here.
    here: bool,
}

type Setting = (String, &'static str);

impl Git {
    /// On Windows, `git` on the PATH is a small program that starts the real one, and stopping
    /// it would leave the real one running. So this looks up the real one.
    pub fn find() -> Git {
        let mut git = Git {
            program: on_path(&std::env::var_os("PATH").unwrap_or_default()),
            limit: LIMIT,
        };
        let real = git
            .run(&std::env::temp_dir(), &[], &["--exec-path"])
            .ok()
            .and_then(|(_, folder)| String::from_utf8(folder).ok())
            .map(|folder| Path::new(folder.trim()).join("git.exe"))
            .filter(|program| program.is_file());
        git.program = real.or(git.program);
        git
    }

    pub fn open(&self, folder: PathBuf) -> Repo<'_> {
        Repo {
            git: self,
            here: reach::check(&folder).is_ok(),
            folder,
        }
    }

    /// Returns the exit code and what Git printed.
    fn run(&self, folder: &Path, config: &[Setting], args: &[&str]) -> Answer<(i32, Vec<u8>)> {
        let mut command = Command::new(self.program.as_ref().ok_or(Failed)?);
        isolate(&mut command, config);
        // With a broken `.git`, Git would go on to the repository around it, which nobody checked.
        if let Some(around) = folder.parent() {
            command.env("GIT_CEILING_DIRECTORIES", around);
        }
        let mut child = command
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            // Can hold private paths, and nothing reads it.
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Failed)?;

        let end = Instant::now() + self.limit;
        let mut pipe = child.stdout.take().ok_or(Failed)?;
        let (send, output) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let read = pipe.read_to_end(&mut text);
            // Nobody listens any more after the time limit.
            let _ = send.send(read.map(|_| text));
        });
        let output = output.recv_timeout(self.limit);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let text = output.map_err(|_| Failed)?.map_err(|_| Failed)?;
                    return Ok((status.code().ok_or(Failed)?, text));
                }
                Ok(None) if output.is_ok() && Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                _ => {
                    // It may have ended by itself in the meantime.
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Failed);
                }
            }
        }
    }
}

impl Repo<'_> {
    fn run(&self, config: &[Setting], args: &[&str]) -> Answer<(i32, Vec<u8>)> {
        if self.here {
            self.git.run(&self.folder, config, args)
        } else {
            Err(Failed)
        }
    }

    /// Returns what Git printed, if it succeeded.
    fn ask(&self, args: &[&str]) -> Answer<String> {
        self.ask_with(&[], args)
    }

    fn ask_with(&self, config: &[Setting], args: &[&str]) -> Answer<String> {
        let (code, text) = self.run(config, args)?;
        if code == 0 {
            String::from_utf8(text).map_err(|_| Failed)
        } else {
            Err(Failed)
        }
    }

    /// Settings that switch off every program Git would run to compare file contents.
    fn filters_off(&self) -> Answer<Vec<Setting>> {
        let filters = self.configured(r"^filter\.")?;
        let off = [
            ("clean", ""),
            ("smudge", ""),
            ("process", ""),
            ("required", "false"),
        ];
        Ok(filters
            .iter()
            .flat_map(|filter| off.map(|(key, value)| (format!("{filter}.{key}"), value)))
            .collect())
    }

    /// The sections with a setting that matches, such as `filter.lfs`.
    fn configured(&self, pattern: &str) -> Answer<BTreeSet<String>> {
        let find = ["config", "--name-only", "-z", "--get-regexp", pattern];
        let (code, names) = self.run(&[], &find)?;
        // Git answers 1 when nothing is configured.
        if code > 1 {
            return Err(Failed);
        }
        let names = String::from_utf8(names).map_err(|_| Failed)?;
        Ok(names
            .split('\0')
            .filter_map(|name| Some(name.rsplit_once('.')?.0.to_owned()))
            .collect())
    }
}

/// Windows by itself would first look beside `bytebroom.exe`, which can be the downloads folder.
fn on_path(path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|folder| folder.is_absolute() && stays_here(folder))
        .map(|folder| folder.join("git.exe"))
        .find(|program| program.is_file())
}

fn isolate(command: &mut Command, config: &[Setting]) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
    let program = command.get_program().to_string_lossy().into_owned();
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().to_uppercase().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command.envs([
        // Otherwise `git status` rewrites the index.
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_NO_LAZY_FETCH", "1"),
        // Both can make lost work look like part of a branch.
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_GRAFT_FILE", "/dev/null"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_PAGER", ""),
        // A user can have Git write a log of every command.
        ("GIT_TRACE2", "0"),
        ("GIT_TRACE2_EVENT", "0"),
        ("GIT_TRACE2_PERF", "0"),
        ("LC_ALL", "C"),
    ]);
    let fixed = [
        ("core.fsmonitor", "false"),
        // Nothing can be inside a file. Git takes `/dev/null` for a folder on the current drive.
        ("core.hooksPath", program.as_str()),
        ("core.untrackedCache", "false"),
        // Without it, Git skips files with long paths and still reports success.
        ("core.longpaths", "true"),
    ];
    let config = config.iter().map(|(key, value)| (key.as_str(), *value));
    let mut count = 0;
    // Unlike `-c`, this has no trouble with special characters in names.
    for (key, value) in fixed.into_iter().chain(config) {
        command.env(format!("GIT_CONFIG_KEY_{count}"), key);
        command.env(format!("GIT_CONFIG_VALUE_{count}"), value);
        count += 1;
    }
    command.env("GIT_CONFIG_COUNT", count.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_real_git() {
        assert!(Git::find().program.unwrap().is_absolute());
    }

    #[test]
    fn takes_git_only_from_a_full_path() {
        // On the drive of the current folder. TEMP can be on another one.
        let program = std::env::current_exe().unwrap();
        let folder = tempfile::tempdir_in(program.parent().unwrap()).unwrap();
        let program = folder.path().join("git.exe");
        std::fs::write(&program, "").unwrap();
        // The same folder, as seen from the current one.
        let here = std::env::current_dir().unwrap();
        let up = "../".repeat(here.components().count());
        let below_drive: PathBuf = folder.path().components().skip(2).collect();
        let relative = Path::new(&up).join(below_drive);
        assert!(relative.join("git.exe").is_file());

        let path = |folders: &[&Path]| std::env::join_paths(folders).unwrap();
        assert_eq!(on_path(&path(&[&relative, Path::new("")])), None);
        let both = path(&[&relative, folder.path()]);
        assert_eq!(on_path(&both), Some(program));
    }

    #[test]
    fn stops_a_call_at_its_time_limit() {
        let git = Git {
            limit: Duration::from_millis(300),
            ..Git::find()
        };
        let started = Instant::now();
        let answer = git.run(
            &std::env::temp_dir(),
            &[("alias.wait".into(), "!sleep 3")],
            &["wait"],
        );
        assert_eq!(answer, Err(Failed));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_missing_git_is_a_failure() {
        let git = Git {
            program: None,
            limit: LIMIT,
        };
        assert!(git.open(std::env::temp_dir()).place().is_err());
    }

    #[test]
    fn the_place_without_hooks_cannot_hold_any() {
        let mut command = Command::new(Git::find().program.unwrap());
        isolate(&mut command, &[]);
        let set: Vec<_> = command.get_envs().collect();
        let value = |name: &str| set.iter().find(|(key, _)| *key == name).unwrap().1.unwrap();
        let count: usize = value("GIT_CONFIG_COUNT").to_str().unwrap().parse().unwrap();
        let hooks = (0..count)
            .find(|n| value(&format!("GIT_CONFIG_KEY_{n}")) == "core.hooksPath")
            .map(|n| Path::new(value(&format!("GIT_CONFIG_VALUE_{n}"))))
            .unwrap();
        // A relative path would mean the scanned folder.
        assert!(hooks.is_absolute() && hooks.is_file(), "{hooks:?}");
    }
}
