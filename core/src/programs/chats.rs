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

/// People go on with a chat after a night, also if its Claude Code has ended meanwhile.
const QUIET: Duration = Duration::from_secs(8 * 60 * 60);

pub struct Chats {
    projects: PathBuf,
    pub open: Vec<Open>,
    /// Claude Code runs, but what it wrote about a chat cannot be read. Then nobody knows which
    /// chats are open.
    pub unclear: bool,
}

/// A chat that a running Claude Code has open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// The number of its Claude Code. It stays the same when a person goes on in a new chat.
    pub program: u32,
    pub session: String,
    /// The folder it works in.
    pub folder: PathBuf,
    /// When it last began or ended some work, in milliseconds since 1970.
    pub since: u64,
}

pub fn is_quiet(used: u64, now: SystemTime) -> bool {
    let used = UNIX_EPOCH + Duration::from_millis(used);
    // A date in the future says that a clock was wrong, and nothing about the chat.
    now.duration_since(used).is_ok_and(|time| time >= QUIET)
}

impl Chats {
    pub fn read(home: &Path, world: &World) -> Chats {
        let folder = home.join(".claude");
        let mut chats = Chats {
            projects: claude::projects_root(home),
            open: Vec::new(),
            unclear: false,
        };
        // Every Claude Code that marks its programs has this folder.
        let Ok(files) = fs::read_dir(folder.join("sessions")) else {
            chats.unclear = true;
            return chats;
        };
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
            match read.and_then(|text| open(id, &serde_json::from_slice(&text).ok()?)) {
                // Another program has the number now.
                Some((created, _)) if created.abs_diff(owner.created) > 10_000 => {}
                Some((_, chat)) => chats.open.push(chat),
                None => chats.unclear |= owner.name == "claude.exe",
            }
        }
        chats
    }

    /// When the chat was last used, in milliseconds since 1970. `None` if it wrote nothing that can
    /// be found, so nobody can say.
    pub fn used(&self, session: &str) -> Option<u64> {
        let written = self.written(session)?;
        let open = self.open.iter().filter(|chat| chat.session == session);
        Some(open.map(|chat| chat.since).fold(written, u64::max))
    }

    /// An open chat that was used not long ago. A new one has written nothing yet.
    pub fn is_in_use(&self, chat: &Open, now: SystemTime) -> bool {
        !is_quiet(self.used(&chat.session).unwrap_or(chat.since), now)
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
fn open(program: u32, file: &Value) -> Option<(u64, Open)> {
    let created = file["procStart"].as_str()?.parse().ok()?;
    let chat = Open {
        program,
        session: file["sessionId"].as_str()?.to_owned(),
        folder: file["cwd"].as_str()?.into(),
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

        fn session(&self, id: u32, created: u64, age: Duration) {
            let since = (SystemTime::now() - age)
                .duration_since(UNIX_EPOCH)
                .unwrap();
            let text = json!({
                "sessionId": CHAT,
                "procStart": created.to_string(),
                "cwd": r"C:\app",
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
    fn a_new_chat_is_in_use_before_it_wrote_anything() {
        let home = Home::new();
        home.session(8, 134_424_170_082_803_796, HOUR);
        let chats = home.chats();
        assert!(chats.is_in_use(&chats.open[0], SystemTime::now()));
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
    fn a_chat_without_a_transcript_is_unknown() {
        let home = Home::new();
        assert_eq!(home.is_quiet(), None);
        home.session(8, 134_424_170_082_803_796, HOUR * 9);
        assert_eq!(home.is_quiet(), None);
        home.write("secret.jsonl", "{}");
        assert_eq!(home.chats().used(r"..\secret"), None);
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
