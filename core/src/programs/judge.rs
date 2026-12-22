//! Decides which programs an AI app left running, and which of them a person may stop.
//!
//! Only two kinds count, because starting them again brings them back: hidden test browsers and
//! servers. Whatever else runs is somebody's work until proven otherwise, and that proof does
//! not exist. Nothing here asks Windows, so all of it is tested with invented programs.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::chats::{Chats, is_quiet};
use super::details::Details;
use super::shown::{Stays, What};
use super::world::{Running, World};
use crate::ai_apps::{self, Places};
use crate::model::App;
use crate::reach::stays_here;

/// An agent can use several test browsers in turn. Between two scripts nobody is connected.
/// Longer would hide a flood: once 60 of them came within 20 minutes and filled the memory.
const BROWSER_IS_NEW: Duration = Duration::from_secs(15 * 60);
/// What an idle server may do: a twentieth of one processor core, and write 1 KB each second or a
/// few lines at once.
const IDLE_CORE: u32 = 20;
const IDLE_WRITES: (u64, u64) = (1024, 4096);
/// Windows counts the time of a processor in such steps. One step alone says nothing.
const CLOCK_STEP: Duration = Duration::from_micros(15_625);

const BROWSERS: [&str; 3] = ["chrome-headless-shell.exe", "chrome.exe", "msedge.exe"];
const SERVERS: [&str; 2] = ["node.exe", "bun.exe"];
/// `npm` and Git Bash wait above the server that they started.
const SHELLS: [&str; 3] = ["cmd.exe", "bash.exe", "sh.exe"];
/// How the names of other programs begin that a chat starts by itself. One of them can still need
/// the chat's server.
const COMMANDS: [&str; 4] = ["node.", "bun.", "deno.", "python"];

const CLAUDE_PID: &str = "CLAUDE_PID";
const CLAUDE_CHAT: &str = "CLAUDE_CODE_SESSION_ID";
const T3_CHAT: &str = "T3CODE_THREAD_ID";
const CODEX_CHAT: &str = "CODEX_THREAD_ID";
const OPEN_CODE_CHAT: &str = "OPENCODE_SESSION_ID";
/// On what the process manager PM2 keeps running on purpose.
const PM2: &str = "PM2_HOME";
/// What is read of a program's environment, and nothing else.
pub const VARIABLES: [&str; 6] = [
    CLAUDE_PID,
    CLAUDE_CHAT,
    T3_CHAT,
    CODEX_CHAT,
    OPEN_CODE_CHAT,
    PM2,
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
    /// When its chat was last used, in milliseconds since 1970.
    pub used: Option<u64>,
    /// `None` means that a person may stop it.
    pub stays: Option<Stays>,
    chat: String,
}

impl Family {
    pub fn top(&self) -> &Running {
        &self.members[0]
    }

    fn has(&self, id: u32) -> bool {
        self.members.iter().any(|member| member.id == id)
    }
}

/// Everything the rules need to know.
pub struct Case<'a> {
    /// Earlier looks, and how long ago they were, to see who does something.
    pub earlier: &'a [(&'a World, Duration)],
    pub now: &'a World,
    pub chats: &'a Chats,
    pub places: &'a Places,
    pub time: SystemTime,
    pub read: &'a dyn Fn(&Running) -> Option<Details>,
}

pub fn families(case: &Case) -> Vec<Family> {
    let is_top =
        |one: &&Running| one.session == case.now.session && case.now.parent_of(one).is_none();
    let tops = || case.now.programs.iter().filter(is_top);
    let mut browsers: Vec<Family> = tops().filter_map(|top| browser(case, top)).collect();
    keep_last_browsers(case, &mut browsers);
    // After them: a server stays while somebody is connected, but a left browser is nobody.
    let mut servers: Vec<Family> = tops()
        .filter_map(|top| server(case, top, &browsers))
        .collect();
    keep_together(case, &mut servers, &browsers);
    browsers.extend(servers);
    browsers
}

fn browser(case: &Case, top: &Running) -> Option<Family> {
    if !BROWSERS.contains(&&*top.name) {
        return None;
    }
    let details = (case.read)(top)?;
    let members = members(case, top);
    // Edge starts some helpers with other names.
    let from_same_folder = |member: &Running| {
        let path = (case.read)(member).map(|details| details.path);
        path.is_some_and(|path| ai_apps::inside(&path, details.path.parent().unwrap_or(&path)))
    };
    let is_part = |member: &Running| {
        [&*top.name, "conhost.exe"].contains(&&*member.name) || from_same_folder(member)
    };
    if !members.iter().all(is_part) {
        return None;
    }
    let is_hidden = top.name == BROWSERS[0]
        || details.has_argument("--headless") && is_throwaway(case, &details);
    let ports = case.now.ports(top.id);
    // Without a port only the program that started it could use it, and that one is gone.
    if !is_hidden || ports.is_empty() || !details.is_ordinary() {
        return None;
    }
    let (app, chat) = details.app()?;
    let used = details.claude_chat().and_then(|chat| case.chats.used(chat));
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
        used,
        stays,
        chat: chat.to_owned(),
        members,
    })
}

fn server(case: &Case, top: &Running, browsers: &[Family]) -> Option<Family> {
    if ![&SERVERS[..], &SHELLS].concat().contains(&&*top.name) {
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
    let mut servers = Vec::new();
    for member in members.iter().filter(|one| one.name != "conhost.exe") {
        let details = (case.read)(member)?;
        let name = &*member.name;
        let allowed = if SHELLS.contains(&name) {
            // One that a person types in has no command. With more than one child it does
            // something else too.
            has_one_child(case, member, &members)
                && (name != "cmd.exe" || details.has_argument("/c"))
        } else if SERVERS.contains(&name) {
            // With a debugger, any script listens.
            !details.has_argument("--inspect") && !details.variables.contains_key(PM2)
        } else {
            name == "esbuild.exe"
        };
        if !allowed || !details.is_ordinary() {
            return None;
        }
        if SERVERS.contains(&name) && !case.now.ports(member.id).is_empty() {
            servers.push(details);
        }
    }
    let runs = servers.iter().find_map(Details::runs);
    // Git Bash does not hand on the marks to itself, so those above the server can have none.
    let details = servers.first()?;
    let session = details.claude_chat()?.to_owned();
    if !servers
        .iter()
        .all(|one| one.claude_chat() == Some(&session))
    {
        return None;
    }
    let used = case.chats.used(&session);
    let stays = if case.chats.unclear || used.is_none() || is_unlisted(case, top, details) {
        Some(Stays::Unchecked)
    } else if used.is_some_and(|used| !is_quiet(used, case.time)) {
        Some(Stays::ChatInUse)
    } else if is_connected(case, &members, browsers) || reaches_out(case, &members) {
        Some(Stays::Connected)
    } else if is_working(case, &members) {
        Some(Stays::Working)
    } else if is_used_by_another_chat(case, details) {
        Some(Stays::OtherChat)
    } else {
        has_window(case, &members).then_some(Stays::Window)
    };
    Some(Family {
        what: What::Server,
        app: details.app()?.0,
        runs,
        ports,
        folder: Some(details.folder.clone()),
        used,
        stays,
        chat: session,
        members,
    })
}

fn members(case: &Case, top: &Running) -> Vec<Running> {
    let below = case.now.below(top).into_iter();
    [top].into_iter().chain(below).cloned().collect()
}

fn has_one_child(case: &Case, shell: &Running, members: &[Running]) -> bool {
    let is_child = |member: &&Running| {
        let parent = case.now.parent_of(member);
        member.name != "conhost.exe" && parent.is_some_and(|parent| parent.is(shell))
    };
    members.iter().filter(is_child).count() == 1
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
    case.earlier.iter().any(|(before, ago)| {
        let (mut cpu, mut written) = (0, 0);
        for member in members {
            let earlier = before.programs.iter().find(|before| before.is(member));
            // One that is new since then did all of its work since then.
            let earlier = earlier.map_or((0, 0), |before| (before.cpu, before.written));
            cpu += member.cpu.saturating_sub(earlier.0);
            written += member.written.saturating_sub(earlier.1);
        }
        let idle = (*ago / IDLE_CORE).max(CLOCK_STEP * 2);
        let (each_second, at_once) = IDLE_WRITES;
        u128::from(cpu) * 100 > idle.as_nanos()
            || written > at_once.max(each_second * ago.as_secs())
    })
}

/// Claude Code lists all of its open chats. If the one that started the server runs and is not in
/// the list, then nobody knows what else is missing there.
fn is_unlisted(case: &Case, top: &Running, server: &Details) -> bool {
    let owner = |id: u32| server.variable(CLAUDE_PID) == Some(&id.to_string());
    let mut programs = case.now.programs.iter();
    programs.any(|program| owner(program.id) && program.created <= top.created)
        && !case.chats.open.iter().any(|chat| owner(chat.program))
}

/// The person can go on in a new chat in the same window. And a new chat in the same project
/// finds the server running and uses it.
fn is_used_by_another_chat(case: &Case, server: &Details) -> bool {
    let home = ai_apps::real(&case.places.home);
    let folder = ai_apps::real(&server.folder);
    let owner = server.variable(CLAUDE_PID);
    case.chats.open.iter().any(|chat| {
        let other = ai_apps::real(&chat.folder);
        // A chat in the home folder does not work on everything below it.
        let is_near = ai_apps::inside(&other, &folder)
            || ai_apps::inside(&folder, &other) && !ai_apps::inside(&home, &other);
        let is_owner = owner == Some(&chat.program.to_string());
        (is_owner || is_near) && case.chats.is_in_use(chat, case.time)
    })
}

/// An agent can come back to its test browser after a long pause, with a new script. Nothing shows
/// that, but it comes back to the last one that it started.
fn keep_last_browsers(case: &Case, browsers: &mut [Family]) {
    let mut last: BTreeMap<String, u64> = BTreeMap::new();
    for browser in browsers.iter() {
        let started = last.entry(browser.chat.clone()).or_default();
        *started = browser.top().created.max(*started);
    }
    for browser in browsers {
        if browser.stays.is_none() && last[&browser.chat] == browser.top().created {
            browser.stays = match browser.used {
                Some(used) if is_quiet(used, case.time) => None,
                Some(_) => Some(Stays::ChatInUse),
                None => Some(Stays::Unchecked),
            };
        }
    }
}

/// One chat, one answer: if one of its programs has to run on, the others may be needed by it.
fn keep_together(case: &Case, servers: &mut [Family], browsers: &[Family]) {
    let mut sessions: BTreeMap<String, bool> = BTreeMap::new();
    for server in servers.iter() {
        *sessions.entry(server.chat.clone()).or_default() |= server.stays.is_some();
    }
    let is_command =
        |program: &&Running| COMMANDS.iter().any(|name| program.name.starts_with(name));
    for program in case.now.programs.iter().filter(is_command) {
        let mut known = servers.iter().chain(browsers);
        if known.any(|family| family.has(program.id)) || sessions.values().all(|stays| *stays) {
            continue;
        }
        let details = (case.read)(program);
        let session = details.as_ref().and_then(Details::claude_chat);
        if let Some(stays) = session.and_then(|session| sessions.get_mut(session)) {
            *stays = true;
        }
    }
    for server in servers {
        if sessions[&server.chat] {
            server.stays = server.stays.or(Some(Stays::Together));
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

    /// The app that started it, and the chat in that app.
    fn app(&self) -> Option<(App, &str)> {
        let apps = [
            (T3_CHAT, App::T3),
            (CLAUDE_CHAT, App::Claude),
            (CODEX_CHAT, App::Codex),
            (OPEN_CODE_CHAT, App::OpenCode),
        ];
        let mut apps = apps.into_iter();
        apps.find_map(|(mark, app)| Some((app, self.variable(mark)?)))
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
