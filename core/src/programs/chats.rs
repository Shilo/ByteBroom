//! Which Claude chats are in use. Reads only what Claude Code writes about its open chats, and
//! when a chat last wrote something. Never what is in a chat.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::world::World;
use crate::ai_apps::claude;
use crate::walk;

/// An open chat goes on after a night, so its server gets more time than that of a chat whose
/// program has ended.
const OPEN_IS_QUIET: Duration = Duration::from_secs(8 * 60 * 60);
const ENDED_IS_QUIET: Duration = Duration::from_secs(60 * 60);

pub struct Chats {
    projects: PathBuf,
    pub open: Vec<Open>,
    /// Claude Code runs, but what it wrote about a chat cannot be read. Then nobody knows which
    /// chats are open.
    pub unclear: bool,
}

/// A chat that a running Claude Code has open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Open {
    pub session: String,
    /// The folder it works in.
    pub folder: PathBuf,
    /// A quiet chat waits for a person.
    pub quiet: bool,
    /// Milliseconds since 1970.
    pub since: u64,
}

/// What a chat did last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Last {
    pub open: bool,
    /// Milliseconds since 1970.
    pub used: u64,
    pub in_use: bool,
}

impl Chats {
    pub fn read(home: &Path, world: &World) -> Chats {
        let folder = home.join(".claude");
        let mut chats = Chats {
            projects: claude::projects_root(home),
            open: Vec::new(),
            unclear: false,
        };
        // Without the folder there are no open chats, or an old Claude Code. That one does not
        // mark its programs either.
        let files = fs::read_dir(folder.join("sessions")).into_iter().flatten();
        for file in files.flatten() {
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
            match read.and_then(|text| open(&serde_json::from_slice(&text).ok()?)) {
                // Another program has the number now.
                Some((created, _)) if created.abs_diff(owner.created) > 10_000 => {}
                Some((_, chat)) => chats.open.push(chat),
                None => chats.unclear |= owner.name == "claude.exe",
            }
        }
        chats
    }

    /// `None` if the chat wrote nothing that can be found, so nobody can say when it was used.
    /// `may_go_on` is for a chat that is open for another reason than its own file.
    pub fn last(&self, session: &str, may_go_on: bool, now: SystemTime) -> Option<Last> {
        let mut used = self.written(session)?;
        let mut works = false;
        let mut open = may_go_on;
        for chat in self.open.iter().filter(|chat| chat.session == session) {
            open = true;
            works |= !chat.quiet;
            used = used.max(chat.since);
        }
        let limit = if open { OPEN_IS_QUIET } else { ENDED_IS_QUIET };
        let now = u64::try_from(now.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()?;
        let in_use = works || u128::from(now.saturating_sub(used)) < limit.as_millis();
        Some(Last { open, used, in_use })
    }

    /// When the chat or one of its helpers last wrote something.
    fn written(&self, session: &str) -> Option<u64> {
        let folder = self.folder_of(session)?;
        let transcript = folder.join(format!("{session}.jsonl"));
        let own = walk::changed(&fs::metadata(transcript).ok()?);
        let helpers = folder.join(session);
        let helpers = helpers
            .is_dir()
            .then(|| walk::measure(&helpers, &HashSet::new()).newest);
        own.max(helpers.flatten())
    }

    /// The folder the chat was started in, from its first lines.
    pub fn worked_in(&self, session: &str) -> Option<PathBuf> {
        claude::working_folder(&self.folder_of(session)?, &[session.to_owned()])
    }

    fn folder_of(&self, session: &str) -> Option<PathBuf> {
        // It comes from a program, so it could be any text, also a path.
        if !claude::is_session(session) {
            return None;
        }
        let folders = fs::read_dir(&self.projects).ok()?.flatten();
        let mut folders = folders.map(|folder| folder.path());
        folders.find(|folder| folder.join(format!("{session}.jsonl")).is_file())
    }
}

/// When its Claude Code was started, in the units of `Running::created`, and the chat.
fn open(file: &Value) -> Option<(u64, Open)> {
    let created = file["procStart"].as_str()?.parse().ok()?;
    let chat = Open {
        session: file["sessionId"].as_str()?.to_owned(),
        folder: file["cwd"].as_str()?.into(),
        quiet: file["status"].as_str()? == "idle",
        since: file["statusUpdatedAt"].as_u64()?,
    };
    Some((created, chat))
}

#[cfg(test)]
mod tests {
    use super::super::world::Running;
    use super::*;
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

        fn session(&self, id: u32, created: u64, status: &str, age: Duration) {
            let since = (SystemTime::now() - age)
                .duration_since(UNIX_EPOCH)
                .unwrap();
            let text = json!({
                "sessionId": CHAT,
                "procStart": created.to_string(),
                "cwd": r"C:\app",
                "status": status,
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

        /// Whether the chat is open, and whether it is in use.
        fn last(&self) -> Option<(bool, bool)> {
            let last = self.chats().last(CHAT, false, SystemTime::now())?;
            Some((last.open, last.in_use))
        }
    }

    #[test]
    fn a_chat_that_ended_is_quiet_after_an_hour() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 2);
        assert_eq!(home.last(), Some((false, false)));
        home.transcript(&format!("{CHAT}.jsonl"), HOUR / 2);
        assert_eq!(home.last(), Some((false, true)));
    }

    #[test]
    fn an_open_chat_gets_a_night() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 9);
        home.session(8, 134_424_170_082_803_790, "idle", HOUR * 9);
        assert_eq!(home.last(), Some((true, false)));
        home.session(8, 134_424_170_082_803_790, "idle", HOUR * 7);
        assert_eq!(home.last(), Some((true, true)));
        // Anything but "idle" means that it does something or asks something.
        home.session(8, 134_424_170_082_803_790, "waiting", HOUR * 9);
        assert_eq!(home.last(), Some((true, true)));
    }

    #[test]
    fn a_chat_can_be_open_without_its_own_file() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 2);
        let last = home.chats().last(CHAT, true, SystemTime::now()).unwrap();
        assert!(last.open && last.in_use);
    }

    #[test]
    fn helpers_keep_their_chat_in_use() {
        let home = Home::new();
        home.transcript(&format!("{CHAT}.jsonl"), HOUR * 9);
        home.transcript(&format!("{CHAT}/subagents/agent-1.jsonl"), HOUR / 2);
        assert_eq!(home.last(), Some((false, true)));
    }

    #[test]
    fn a_chat_without_a_transcript_is_unknown() {
        let home = Home::new();
        assert_eq!(home.last(), None);
        home.session(8, 134_424_170_082_803_796, "idle", HOUR * 9);
        assert_eq!(home.last(), None);
        home.write("secret.jsonl", "{}");
        let chats = home.chats();
        assert_eq!(chats.last(r"..\secret", false, SystemTime::now()), None);
    }

    #[test]
    fn ignores_what_ended_programs_left_and_notices_what_it_cannot_read() {
        let home = Home::new();
        // The number belongs to another program now, or to none.
        home.session(8, 134_424_170_000_000_000, "busy", HOUR);
        home.session(9, 134_424_170_082_803_796, "busy", HOUR);
        home.write("sessions/9.json", "{");
        home.write("sessions/8.key", "secret");
        let chats = home.chats();
        assert!(chats.open.is_empty() && !chats.unclear);

        home.write("sessions/8.json", r#"{"sessionId": 1}"#);
        assert!(home.chats().unclear);
    }
}
