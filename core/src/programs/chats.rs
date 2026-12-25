//! Which Claude chats are in use. Reads only what Claude Code writes about its open chats, and
//! when a chat last wrote something. Never what is in a chat.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::world::World;
use crate::ai_apps::claude;
use crate::walk;

/// People go on with a chat after a night, also if its Claude Code has ended meanwhile.
const QUIET: Duration = Duration::from_secs(8 * 60 * 60);
/// The programs that Claude Code can run as. The last two are for the one from npm.
const CLAUDE: [&str; 3] = ["claude.exe", "node.exe", "bun.exe"];

pub struct Chats {
    /// One for each project, with the transcripts of its chats.
    folders: Vec<PathBuf>,
    /// What was read of a chat. Dozens of programs can belong to one.
    past: RefCell<HashMap<String, Past>>,
    pub open: Vec<Open>,
    /// Claude Code runs, but what it wrote about a chat cannot be read. Then nobody knows which
    /// chats are open.
    pub unclear: bool,
}

/// What the files of a chat say.
#[derive(Clone, Default)]
struct Past {
    /// When the chat or one of its helpers last wrote something. `None` if that is not certain.
    written: Option<u64>,
    /// It has files, but not all of them can be read.
    unreadable: bool,
    worked_in: Option<PathBuf>,
}

/// A chat that a running Claude Code has open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// The number of its Claude Code. It stays the same when a person goes on in a new chat.
    pub program: u32,
    pub session: String,
    /// The folder it works in.
    pub folder: PathBuf,
    /// When it was last at work, in milliseconds since 1970. A chat that waits for a permission is
    /// at work too.
    pub since: u64,
}

pub fn is_quiet(used: u64, now: SystemTime) -> bool {
    // A date in the future says that a clock was wrong, and nothing about the chat.
    let used = UNIX_EPOCH.checked_add(Duration::from_millis(used));
    let quiet_for = used.and_then(|used| now.duration_since(used).ok());
    quiet_for.is_some_and(|time| time >= QUIET)
}

impl Chats {
    pub fn read(home: &Path, world: &World) -> Chats {
        let folder = home.join(".claude");
        let folders = fs::read_dir(claude::projects_root(home)).and_then(|folders| {
            let folders = folders.map(|folder| Ok(folder?.path()));
            folders.collect::<Result<_, _>>()
        });
        let mut chats = Chats {
            // Without them, no chat can be found, so none counts as quiet.
            folders: folders.unwrap_or_default(),
            past: RefCell::default(),
            open: Vec::new(),
            unclear: false,
        };
        // Every Claude Code that marks its programs has this folder.
        let Ok(files) = fs::read_dir(folder.join("sessions")) else {
            chats.unclear = true;
            return chats;
        };
        for file in files {
            let Ok(file) = file else {
                chats.unclear = true;
                continue;
            };
            let path = file.path();
            let id: Option<u32> = path
                .file_stem()
                .and_then(|name| name.to_str()?.parse().ok());
            let (Some(id), Some("json")) = (id, path.extension().and_then(|end| end.to_str()))
            else {
                continue;
            };
            let Some(owner) = world.programs.iter().find(|program| program.id == id) else {
                // Left behind by a Claude Code that crashed.
                continue;
            };
            let read = fs::read(&path).ok();
            match read.and_then(|text| open(id, &serde_json::from_slice(&text).ok()?)) {
                // Another program has the number now.
                Some((created, _)) if created.abs_diff(owner.created) > 10_000 => {}
                Some((_, chat)) => chats.open.push(chat),
                None => chats.unclear |= CLAUDE.contains(&&*owner.name),
            }
        }
        chats
    }

    /// When the chat was last used, in milliseconds since 1970. `None` if it wrote nothing that can
    /// be found, so nobody can say.
    pub fn used(&self, session: &str) -> Option<u64> {
        let written = self.past(session).written?;
        let open = self.open.iter().filter(|chat| chat.session == session);
        Some(open.map(|chat| chat.since).fold(written, u64::max))
    }

    /// When an open chat was last used. A new one has written nothing yet. `None` if some of its
    /// files cannot be read, because it can be at work then.
    pub fn used_now(&self, chat: &Open) -> Option<u64> {
        let is_known = !self.past(&chat.session).unreadable;
        is_known.then(|| self.used(&chat.session).unwrap_or(chat.since))
    }

    /// The folder the chat was started in, from its first lines.
    pub fn worked_in(&self, session: &str) -> Option<PathBuf> {
        self.past(session).worked_in
    }

    fn past(&self, session: &str) -> Past {
        let mut past = self.past.borrow_mut();
        let past = past.entry(session.to_owned());
        past.or_insert_with(|| self.read_past(session)).clone()
    }

    fn read_past(&self, session: &str) -> Past {
        // It comes from a program, so it could be any text, also a path.
        if !claude::is_session(session) {
            return Past::default();
        }
        let transcript = format!("{session}.jsonl");
        // A chat that moved to another folder is in both.
        let folders = self.folders.iter();
        let folders: Vec<_> = folders
            .filter(|folder| !is_missing(&folder.join(&transcript)))
            .collect();
        let written: Option<Vec<_>> = folders
            .iter()
            .map(|folder| written(folder, session))
            .collect();
        let first = folders.first();
        Past {
            unreadable: written.is_none(),
            written: written.and_then(|times| times.into_iter().max()),
            worked_in: first
                .and_then(|folder| claude::working_folder(folder, &[session.to_owned()])),
        }
    }
}

/// Not the same as a file that Windows does not let us look at.
fn is_missing(path: &Path) -> bool {
    path.try_exists().is_ok_and(|exists| !exists)
}

fn written(folder: &Path, session: &str) -> Option<u64> {
    let transcript = fs::metadata(folder.join(format!("{session}.jsonl"))).ok()?;
    if !transcript.is_file() {
        return None;
    }
    let own = walk::changed(&transcript);
    let helpers = folder.join(session);
    if is_missing(&helpers) {
        return own;
    }
    let helpers = walk::measure(&helpers, &HashSet::new());
    helpers
        .unreadable
        .is_empty()
        .then(|| own.max(helpers.newest))?
}

/// When its Claude Code was started, in the units of `Running::created`, and the chat.
fn open(program: u32, file: &Value) -> Option<(u64, Open)> {
    let created = file["procStart"].as_str()?.parse().ok()?;
    let since = if file["status"].as_str()? == "idle" {
        file["statusUpdatedAt"].as_u64()?
    } else {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis() as u64
    };
    let chat = Open {
        program,
        session: file["sessionId"].as_str()?.to_owned(),
        folder: file["cwd"].as_str()?.into(),
        since,
    };
    Some((created, chat))
}

#[cfg(test)]
mod tests {
    use super::super::world::Running;
    use super::*;
    use crate::clean::tests::rights;
    use crate::scan::tests::set_time;
    use serde_json::json;
    use tempfile::TempDir;

    const CHAT: &str = "0a1b2c3d-0000-4000-8000-000000000001";
    const HOUR: Duration = Duration::from_secs(60 * 60);

    struct Home(TempDir);

    impl Home {
        fn new() -> Home {
            Home(TempDir::new().unwrap())
        }

        fn write(&self, path: &str, text: &str) -> PathBuf {
            let path = self.0.path().join(".claude").join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        fn transcript(&self, path: &str, age: Duration) {
            let path = self.write(&format!("projects/C--app/{path}"), "{}");
            set_time(&path, SystemTime::now() - age);
        }

        fn session(&self, id: u32, created: u64, age: Duration) {
            let since = (SystemTime::now() - age)
                .duration_since(UNIX_EPOCH)
                .unwrap();
            let text = json!({
                "sessionId": CHAT,
                "procStart": created.to_string(),
                "cwd": r"C:\app",
                "status": "idle",
                "statusUpdatedAt": since.as_millis() as u64,
            });
            self.write(&format!("sessions/{id}.json"), &text.to_string());
        }

        fn chats(&self) -> Chats {
            let claude = Running {
                id: 8,
                created: 134_424_170_082_803_796,
                name: "claude.exe".into(),
                ..Running::default()
            };
            let world = World {
                programs: vec![claude],
                ..World::default()
            };
            Chats::read(self.0.path(), &world)
        }

        fn is_quiet(&self) -> Option<bool> {
            Some(is_quiet(self.chats().used(CHAT)?, SystemTime::now()))
        }
    }

    #[test]
    fn a_chat_is_quiet_after_a_night() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 7);
        assert_eq!(home.is_quiet(), Some(false));
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 9);
        assert_eq!(home.is_quiet(), Some(true));
        home.session(8, 134_424_170_082_803_790, HOUR * 9);
        assert_eq!(home.is_quiet(), Some(true));
        home.session(8, 134_424_170_082_803_790, HOUR * 7);
        assert_eq!(home.is_quiet(), Some(false));
        assert!(!is_quiet(u64::MAX / 2_000_000, SystemTime::now()));
    }

    #[test]
    fn the_open_chats_are_unknown_without_their_folder() {
        let home = Home::new();
        assert!(home.chats().unclear);
        home.session(12, 134_424_170_082_803_796, HOUR);
        assert!(!home.chats().unclear);
    }

    #[test]
    fn a_chat_that_is_not_idle_is_in_use() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 9);
        home.session(8, 134_424_170_082_803_796, HOUR * 9);
        assert_eq!(home.is_quiet(), Some(true));
        // For example, it waits for a permission since yesterday.
        let file = home.0.path().join(".claude/sessions/8.json");
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replace("idle", "busy")).unwrap();
        assert_eq!(home.is_quiet(), Some(false));
        // Nanoseconds, or whatever comes next.
        assert!(!is_quiet(u64::MAX, SystemTime::now()));
    }

    #[test]
    fn a_chat_that_moved_to_another_folder_counts_with_its_newest_file() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 9);
        let moved = home.write(&format!("projects/D--moved/{CHAT}.jsonl"), "{}");
        assert_eq!(home.is_quiet(), Some(false));
        set_time(&moved, SystemTime::now() - HOUR * 9);
        assert_eq!(home.is_quiet(), Some(true));
    }

    #[test]
    fn a_new_chat_is_in_use_before_it_wrote_anything() {
        let home = Home::new();
        home.session(8, 134_424_170_082_803_796, HOUR);
        let chats = home.chats();
        let used = chats.used_now(&chats.open[0]).unwrap();
        assert!(!is_quiet(used, SystemTime::now()));
        assert_eq!(chats.open[0].program, 8);
    }

    #[test]
    fn helpers_keep_their_chat_in_use() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 9);
        home.transcript(&format!("{CHAT}/subagents/agent-1.jsonl"), HOUR);
        assert_eq!(home.is_quiet(), Some(false));
    }

    #[test]
    fn an_open_chat_whose_transcript_cannot_be_looked_at_is_unknown() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR);
        home.session(8, 134_424_170_082_803_796, HOUR * 9);
        let folder = home.0.path().join(".claude/projects/C--app");
        let transcript = folder.join(format!("{CHAT}.jsonl"));
        // Windows shows the date of a file to whoever may read either the file or its folder.
        rights(&transcript, &["/deny", "*S-1-1-0:(RA)"]);
        rights(&folder, &["/deny", "*S-1-1-0:(RD)"]);
        let chats = home.chats();
        let used = chats.used_now(&chats.open[0]);
        rights(&folder, &["/reset"]);
        rights(&transcript, &["/reset"]);
        assert_eq!(used, None);
    }

    #[test]
    fn a_chat_without_a_transcript_is_unknown() {
        let home = Home::new();
        assert_eq!(home.is_quiet(), None);
        home.session(8, 134_424_170_082_803_796, HOUR * 9);
        assert_eq!(home.is_quiet(), None);
        home.write("secret.jsonl", "{}");
        assert_eq!(home.chats().used(r"..\secret"), None);
        // A folder is no transcript.
        let folder = format!(".claude/projects/C--app/{CHAT}.jsonl");
        fs::create_dir_all(home.0.path().join(folder)).unwrap();
        assert_eq!(home.is_quiet(), None);
    }

    #[test]
    fn ignores_what_ended_programs_left_and_notices_what_it_cannot_read() {
        let home = Home::new();
        // The number belongs to another program now, or to none.
        home.session(8, 134_424_170_000_000_000, HOUR);
        home.session(9, 134_424_170_082_803_796, HOUR);
        home.write("sessions/9.json", "{");
        home.write("sessions/8.key", "secret");
        let chats = home.chats();
        assert!(chats.open.is_empty() && !chats.unclear);

        home.write("sessions/8.json", r#"{"sessionId": 1}"#);
        assert!(home.chats().unclear);
    }
}
