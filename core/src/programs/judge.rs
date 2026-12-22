//! Decides which programs an AI app left running, and which of them a person may stop.
//!
//! Only two kinds count, because starting them again brings them back: hidden test browsers and
//! web servers. Whatever else runs is somebody's work until proven otherwise, and that proof does
//! not exist. Nothing here asks Windows, so all of it is tested with invented programs.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::chats::{Chats, Last};
use super::details::Details;
use super::shown::{Stays, What};
use super::world::{Running, World};
use crate::ai_apps::{self, Places};
use crate::model::App;
use crate::reach::stays_here;

/// A test that is still being set up can have a browser without a client for a while.
const BROWSER_IS_NEW: Duration = Duration::from_secs(15 * 60);
/// What an idle server may do between two looks: a twentieth of one processor core, and next to
/// no writing.
const IDLE_CORE: u32 = 20;
const IDLE_WRITES: u64 = 4096;
/// Windows counts the time of a processor in such steps. One step alone says nothing.
const CLOCK_STEP: Duration = Duration::from_micros(15_625);

const BROWSERS: [&str; 3] = ["chrome-headless-shell.exe", "chrome.exe", "msedge.exe"];
const SERVERS: [&str; 2] = ["node.exe", "bun.exe"];
/// Other programs that a chat starts by itself. One of them can still need the chat's server.
const COMMANDS: [&str; 9] = [
    "node.exe",
    "bun.exe",
    "deno.exe",
    "python.exe",
    "bash.exe",
    "sh.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
];

const CLAUDE_PID: &str = "CLAUDE_PID";
const CLAUDE_CHAT: &str = "CLAUDE_CODE_SESSION_ID";
/// The chat can move to another program and go on there.
const CLAUDE_JOB: &str = "CLAUDE_JOB_DIR";
const T3_CHAT: &str = "T3CODE_THREAD_ID";
const CODEX_CHAT: &str = "CODEX_THREAD_ID";
const OPEN_CODE_CHAT: &str = "OPENCODE_SESSION_ID";
/// Helpers that one chat starts and that others then use too.
const SHARED: [&str; 2] = ["PM2_HOME", "AGENT_BROWSER_DAEMON"];
/// What is read of a program's environment, and nothing else.
pub const VARIABLES: [&str; 8] = [
    CLAUDE_PID,
    CLAUDE_CHAT,
    CLAUDE_JOB,
    T3_CHAT,
    CODEX_CHAT,
    OPEN_CODE_CHAT,
    SHARED[0],
    SHARED[1],
];

/// A program and everything below it.
pub struct Family {
    /// The first one is the top.
    pub members: Vec<Running>,
    pub what: What,
    pub app: App,
    /// What the server runs, such as `vite` or `server.js`.
    pub runs: Option<String>,
    pub ports: Vec<u16>,
    /// The folder it works for.
    pub folder: Option<PathBuf>,
    pub last: Option<Last>,
    /// `None` means that a person may stop it.
    pub stays: Option<Stays>,
    session: Option<String>,
}

impl Family {
    pub fn top(&self) -> &Running {
        &self.members[0]
    }

    fn has(&self, id: u32) -> bool {
        self.members.iter().any(|member| member.id == id)
    }
}

/// Everything the rules need to know. `before` is an earlier look, to see who does something.
pub struct Case<'a> {
    pub before: &'a World,
    pub now: &'a World,
    pub between: Duration,
    pub chats: &'a Chats,
    pub places: &'a Places,
    pub time: SystemTime,
    pub read: &'a dyn Fn(&Running) -> Option<Details>,
}

pub fn families(case: &Case) -> Vec<Family> {
    let mut families: Vec<Family> = Vec::new();
    // Browsers first: a server stays while somebody is connected, but a left browser is nobody.
    for judge in [browser, server] {
        for top in &case.now.programs {
            if top.session == case.now.session && case.now.parent_of(top).is_none() {
                let family = judge(case, top, &families);
                families.extend(family);
            }
        }
    }
    keep_together(case, &mut families);
    families
}

fn browser(case: &Case, top: &Running, _: &[Family]) -> Option<Family> {
    if !BROWSERS.contains(&&*top.name) {
        return None;
    }
    let members = members(case, top);
    let same = |member: &Running| [&*top.name, "conhost.exe"].contains(&&*member.name);
    if !members.iter().all(same) {
        return None;
    }
    let details = (case.read)(top)?;
    let is_hidden = top.name == BROWSERS[0]
        || details.has_argument("--headless") && is_throwaway(case, &details);
    let ports = case.now.ports(top.id);
    // Without a port only the program that started it could use it, and that one is gone.
    if !is_hidden || ports.is_empty() || !details.is_ordinary() {
        return None;
    }
    let app = details.app()?;
    let last = details.last(case);
    let stays = if is_connected(case, &members, &[]) {
        Some(Stays::Connected)
    } else if age(top, case.time)? < BROWSER_IS_NEW {
        Some(Stays::New)
    } else {
        has_window(case, &members).then_some(Stays::Window)
    };
    Some(Family {
        what: What::Browser,
        app,
        runs: None,
        ports,
        folder: details.chat_folder(case),
        last,
        stays,
        session: None,
        members,
    })
}

fn server(case: &Case, top: &Running, browsers: &[Family]) -> Option<Family> {
    let is_top = SERVERS.contains(&&*top.name) || top.name == "cmd.exe";
    if !is_top {
        return None;
    }
    let members = members(case, top);
    let ports: Vec<u16> = members
        .iter()
        .flat_map(|member| case.now.ports(member.id))
        .collect();
    if ports.is_empty() {
        return None;
    }
    let details = (case.read)(top)?;
    let session = details.claude_chat()?.to_owned();
    let mut runs = None;
    for member in &members {
        let allowed = match &*member.name {
            "conhost.exe" | "esbuild.exe" => continue,
            // One that a person types in has no command.
            "cmd.exe" => (case.read)(member)?.has_argument("/c"),
            name if SERVERS.contains(&name) => {
                let details = (case.read)(member)?;
                if !case.now.ports(member.id).is_empty() {
                    runs = runs.or(details.runs());
                }
                // With a debugger, any script listens.
                !details.has_argument("--inspect")
                    && !SHARED
                        .iter()
                        .any(|name| details.variables.contains_key(name))
                    && details.is_ordinary()
            }
            _ => false,
        };
        if !allowed {
            return None;
        }
    }
    let last = details.last(case);
    let stays = if case.chats.unclear || last.is_none() {
        Some(Stays::Unchecked)
    } else if last.is_some_and(|last| last.in_use) {
        Some(Stays::ChatInUse)
    } else if is_connected(case, &members, browsers) || reaches_out(case, &members) {
        Some(Stays::Connected)
    } else if is_working(case, &members) {
        Some(Stays::Working)
    } else if is_used_by_another_chat(case, &session, &details.folder) {
        Some(Stays::OtherChat)
    } else {
        has_window(case, &members).then_some(Stays::Window)
    };
    Some(Family {
        what: What::Server,
        app: details.app()?,
        runs,
        ports,
        folder: Some(details.folder),
        last,
        stays,
        session: Some(session),
        members,
    })
}

fn members(case: &Case, top: &Running) -> Vec<Running> {
    let below = case.now.below(top).into_iter();
    [top].into_iter().chain(below).cloned().collect()
}

fn age(program: &Running, time: SystemTime) -> Option<Duration> {
    let started = UNIX_EPOCH + Duration::from_millis(started(program)?);
    // One that starts in the future does so because the clock was wrong. It counts as new.
    Some(time.duration_since(started).unwrap_or_default())
}

/// Milliseconds since 1970.
pub fn started(program: &Running) -> Option<u64> {
    /// Windows counts from 1601.
    const TO_1970: u64 = 11_644_473_600_000;
    (program.created / 10_000).checked_sub(TO_1970)
}

fn has_window(case: &Case, members: &[Running]) -> bool {
    members.iter().any(|member| case.now.has_window(member.id))
}

/// Whether anybody outside of the family is or just was connected to it.
fn is_connected(case: &Case, members: &[Running], browsers: &[Family]) -> bool {
    let is_nobody = |id: &u32| {
        members.iter().any(|member| member.id == *id)
            || browsers
                .iter()
                .any(|browser| browser.stays.is_none() && browser.has(*id))
    };
    members.iter().any(|member| {
        let clients = case.now.clients(member.id);
        clients.others || !clients.programs.iter().all(is_nobody) || case.now.had_clients(member.id)
    })
}

/// A tunnel or a bot has no clients on this PC, but a connection to another computer.
fn reaches_out(case: &Case, members: &[Running]) -> bool {
    let is_far = |remote: SocketAddr| !remote.ip().is_loopback();
    case.now.connections.iter().any(|end| {
        members.iter().any(|member| member.id == end.id) && end.remote.is_some_and(is_far)
    })
}

fn is_working(case: &Case, members: &[Running]) -> bool {
    let (mut cpu, mut written) = (0, 0);
    for member in members {
        let earlier = case.before.programs.iter().find(|before| before.is(member));
        // One that is new since then did all of its work since then.
        let earlier = earlier.map_or((0, 0), |before| (before.cpu, before.written));
        cpu += member.cpu.saturating_sub(earlier.0);
        written += member.written.saturating_sub(earlier.1);
    }
    let idle = (case.between / IDLE_CORE).max(CLOCK_STEP * 2);
    u128::from(cpu) * 100 > idle.as_nanos() || written > IDLE_WRITES
}

/// A new chat in the same project finds the server running and uses it.
fn is_used_by_another_chat(case: &Case, session: &str, folder: &Path) -> bool {
    let home = ai_apps::real(&case.places.home);
    let folder = ai_apps::real(folder);
    case.chats.open.iter().any(|chat| {
        let other = ai_apps::real(&chat.folder);
        // A chat in the home folder does not work on everything below it.
        let is_near = ai_apps::inside(&other, &folder)
            || ai_apps::inside(&folder, &other) && !ai_apps::inside(&home, &other);
        let last = || case.chats.last(&chat.session, true, case.time);
        chat.session != session && is_near && last().is_none_or(|last| last.in_use)
    })
}

/// One chat, one answer: if one of its programs has to run on, the others may be needed by it.
fn keep_together(case: &Case, families: &mut [Family]) {
    let mut sessions: BTreeMap<String, bool> = BTreeMap::new();
    for family in families.iter() {
        if let Some(session) = &family.session {
            *sessions.entry(session.clone()).or_default() |= family.stays.is_some();
        }
    }
    let is_command = |program: &&Running| COMMANDS.contains(&&*program.name);
    for program in case.now.programs.iter().filter(is_command) {
        let is_known = families.iter().any(|family| family.has(program.id));
        if is_known || sessions.values().all(|stays| *stays) {
            continue;
        }
        let details = (case.read)(program);
        let session = details.as_ref().and_then(Details::claude_chat);
        if let Some(stays) = session.and_then(|session| sessions.get_mut(session)) {
            *stays = true;
        }
    }
    for family in families {
        let session = family.session.as_ref();
        if session.is_some_and(|session| sessions[session]) {
            family.stays = family.stays.or(Some(Stays::Together));
        }
    }
}

impl Details {
    fn is_ordinary(&self) -> bool {
        self.same_user && !self.elevated
    }

    /// Also finds `--name=value`.
    fn has_argument(&self, name: &str) -> bool {
        let is_it = |argument: &String| {
            let start = argument.get(..name.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(name))
        };
        self.arguments.iter().skip(1).any(is_it)
    }

    fn variable(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(String::as_str)
    }

    /// Both marks are only on what a chat started. One alone is also on helpers of the app.
    fn claude_chat(&self) -> Option<&str> {
        self.variable(CLAUDE_PID)?;
        self.variable(CLAUDE_CHAT)
    }

    fn app(&self) -> Option<App> {
        let apps = [
            (T3_CHAT, App::T3),
            (CLAUDE_CHAT, App::Claude),
            (CODEX_CHAT, App::Codex),
            (OPEN_CODE_CHAT, App::OpenCode),
        ];
        let mut apps = apps.into_iter();
        apps.find_map(|(mark, app)| self.variable(mark).map(|_| app))
    }

    fn last(&self, case: &Case) -> Option<Last> {
        let session = self.claude_chat()?;
        let owner = self.variable(CLAUDE_PID)?.parse().ok();
        let is_owner =
            |program: &Running| Some(program.id) == owner && program.name.starts_with("claude");
        let runs = case.now.programs.iter().any(is_owner);
        let may_go_on = runs || self.variable(CLAUDE_JOB).is_some();
        case.chats.last(session, may_go_on, case.time)
    }

    /// Browsers do not stay in the folder they were started in.
    fn chat_folder(&self, case: &Case) -> Option<PathBuf> {
        let session = self.variable(CLAUDE_CHAT)?;
        let open = case.chats.open.iter().find(|chat| chat.session == session);
        open.map(|chat| chat.folder.clone())
            .or_else(|| case.chats.worked_in(session))
    }

    /// The package or the file that Node.js runs. Never another argument: those can be secret.
    fn runs(&self) -> Option<String> {
        let mut arguments = self.arguments.iter().skip(1);
        let script = Path::new(arguments.find(|argument| !argument.starts_with('-'))?);
        let mut parts = Vec::new();
        for part in script.components() {
            // The start files of npm go up from their own folder first.
            if part == Component::ParentDir {
                parts.pop();
            } else {
                parts.push(part.as_os_str().to_string_lossy());
            }
        }
        let packages = parts.iter().rposition(|part| part == "node_modules");
        match packages.map(|place| &parts[place + 1..]) {
            Some([scope, name, ..]) if scope.starts_with('@') => Some(format!("{scope}/{name}")),
            Some([name, _, ..]) => Some(name.to_string()),
            _ => {
                let file = self.folder.join(script);
                let is_file = stays_here(&file) && file.is_file();
                is_file.then(|| parts.last().map(ToString::to_string))?
            }
        }
    }
}

/// Whether the browser keeps its data in a folder below TEMP, so that nothing of a person is in it.
fn is_throwaway(case: &Case, details: &Details) -> bool {
    const FOLDER: &str = "--user-data-dir=";
    let mut arguments = details.arguments.iter();
    let folder = arguments.find_map(|argument| argument.strip_prefix(FOLDER));
    let temp = ai_apps::real(&case.places.temp);
    folder.is_some_and(|folder| {
        let folder = ai_apps::real(Path::new(folder.trim_matches('"')));
        folder != temp && ai_apps::inside(&folder, &temp)
    })
}

#[cfg(test)]
mod tests;
