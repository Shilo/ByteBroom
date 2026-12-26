//! Decides which programs an AI app left running, and which of them a person may stop.
//!
//! Only two kinds count, because starting them again brings them back: test browsers and servers.
//! Whatever else runs is somebody's work until proven otherwise, and that proof does not exist.
//! Nothing here asks Windows, so all of it is tested with invented programs.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::chats::{Chats, Open, is_quiet};
use super::details::Details;
use super::shown::{Stays, What};
use super::world::{Running, World};
use crate::ai_apps::{self, Places};
use crate::model::App;
use crate::reach::stays_here;
use crate::walk::packages;

/// An agent can use several test browsers in turn. Between two scripts nobody is connected.
/// Longer would hide a flood: once 60 of them came within 20 minutes and filled the memory.
const BROWSER_IS_NEW: Duration = Duration::from_secs(15 * 60);
const A_MOMENT: Duration = Duration::from_secs(60);
/// What an idle server may do: a twentieth of one processor core, and write 1 KB each second or a
/// few lines at once.
const IDLE_CORE: u32 = 20;
const IDLE_WRITES: (u64, u64) = (1024, 4096);
/// Windows counts the time of a processor in such steps. One step alone says nothing.
const CLOCK_STEP: Duration = Duration::from_micros(15_625);

/// The first two are the hidden browser of test tools, with its new and its old name.
const BROWSERS: [&str; 4] = [
    "chrome-headless-shell.exe",
    "headless_shell.exe",
    "chrome.exe",
    "msedge.exe",
];
const SERVERS: [&str; 2] = ["node.exe", "bun.exe"];
/// `npm`, Git Bash, and PowerShell wait above the server that they started.
const SHELLS: [&str; 5] = [
    "cmd.exe",
    "bash.exe",
    "sh.exe",
    "pwsh.exe",
    "powershell.exe",
];
/// How the names of other programs begin that a chat starts by itself. One of them can still need
/// the chat's server. The last two hand on its address to other people.
const COMMANDS: [&str; 6] = ["node.", "bun.", "deno.", "python", "cloudflared.", "ngrok."];

const CLAUDE_PID: &str = "CLAUDE_PID";
const CLAUDE_CHAT: &str = "CLAUDE_CODE_SESSION_ID";
const T3_CHAT: &str = "T3CODE_THREAD_ID";
const CODEX_CHAT: &str = "CODEX_THREAD_ID";
const OPEN_CODE_CHAT: &str = "OPENCODE_SESSION_ID";
const CHATS: [&str; 4] = [CLAUDE_CHAT, T3_CHAT, CODEX_CHAT, OPEN_CODE_CHAT];
/// On what the process manager PM2 keeps running on purpose.
const PM2: &str = "PM2_HOME";
/// Arguments for Node.js that are not in the command line.
const NODE_OPTIONS: &str = "NODE_OPTIONS";
/// Helpers of a chat can work side by side, each with a test browser of its own.
const LAST_BROWSERS: usize = 5;
/// What is read of a program's environment, and nothing else.
pub const VARIABLES: [&str; 7] = [
    CLAUDE_PID,
    CLAUDE_CHAT,
    T3_CHAT,
    CODEX_CHAT,
    OPEN_CODE_CHAT,
    PM2,
    NODE_OPTIONS,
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
    /// It has a window, so a person has to check that nobody uses it.
    pub look_first: bool,
    /// `None` means that a person may stop it.
    pub stays: Option<Stays>,
    chat: String,
}

impl Family {
    pub fn top(&self) -> &Running {
        &self.members[0]
    }

    /// The first one that is no shell.
    pub fn main(&self) -> &Running {
        let waits = |one: &Running| one.name == "conhost.exe" || SHELLS.contains(&&*one.name);
        let main = self.members.iter().find(|one| !waits(one));
        main.unwrap_or(self.top())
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
    let family = members(case, top);
    let browser = below_shells(case, &family)?;
    if !BROWSERS.contains(&&*browser.name) {
        return None;
    }
    let details = (case.read)(browser)?;
    // Edge starts some helpers with other names.
    let from_same_folder = |member: &Running| {
        let path = (case.read)(member).map(|details| details.path);
        path.is_some_and(|path| ai_apps::inside(&path, details.path.parent().unwrap_or(&path)))
    };
    let is_part = |member: &Running| {
        [&*browser.name, "conhost.exe"].contains(&&*member.name) || from_same_folder(member)
    };
    if !members(case, browser).iter().all(is_part) {
        return None;
    }
    // Its helpers have a type, and one of them can outlive it.
    let is_test = is_throwaway(case, &details) && !details.has_argument("--type");
    let is_hidden = details.has_argument("--headless");
    let ports = case.now.ports(browser.id);
    // Without a port only the program that started it could use a hidden one, and that one is gone.
    if !is_test || is_hidden && ports.is_empty() || !details.is_ordinary() {
        return None;
    }
    let (app, chat) = details.app()?;
    let used = last_used(case, top, &details);
    let is_seen = family.iter().any(|one| case.now.has_window(one.id));
    let stays = if is_connected(case, &family, &[]) {
        Some(Stays::Connected)
    } else if age(browser, case.time)? < BROWSER_IS_NEW {
        Some(Stays::New)
    } else if below_terminal(case, &family) || is_hidden && is_seen {
        Some(Stays::Window)
    } else if is_hidden {
        None
    } else {
        // The agent can have opened it for a person, and nobody is connected to it then.
        needs_quiet_chat(case, used)
    };
    Some(Family {
        what: What::Browser,
        app,
        runs: None,
        ports,
        folder: details.chat_folder(case),
        used,
        look_first: is_seen && !is_hidden,
        stays,
        chat: chat.to_owned(),
        members: family,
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
    let (mut servers, mut others) = (Vec::new(), Vec::new());
    for member in members.iter().filter(|one| one.name != "conhost.exe") {
        let details = (case.read)(member)?;
        let name = &*member.name;
        let allowed = if SHELLS.contains(&name) {
            only_child(case, member, &members).is_some() && details.is_command(name)
        } else if SERVERS.contains(&name) {
            // With a debugger, any script listens.
            let options = details.variable(NODE_OPTIONS).unwrap_or_default();
            !details.has_argument("--inspect")
                && !options.contains("--inspect")
                && !details.variables.contains_key(PM2)
        } else {
            name == "esbuild.exe"
        };
        // Claude Code from npm is `node.exe` too.
        let is_chat = case.chats.open.iter().any(|chat| chat.program == member.id);
        if !allowed || is_chat || !details.is_ordinary() {
            return None;
        }
        if SERVERS.contains(&name) && !case.now.ports(member.id).is_empty() {
            servers.push(details);
        } else {
            others.push(details);
        }
    }
    let runs = servers.iter().find_map(Details::runs);
    // Git Bash does not hand on the marks to itself, so those above the server can have none.
    let details = servers.first()?;
    let session = details.claude_chat()?.to_owned();
    // A server can run chats itself, such as a web page for agents.
    let is_own = |one: &Details| {
        let mut marks = CHATS.iter().filter(|mark| one.variable(mark).is_some());
        marks.all(|mark| one.variable(mark) == details.variable(mark))
    };
    if !servers.iter().chain(&others).all(is_own)
        || !servers.iter().all(|one| one.claude_chat().is_some())
    {
        return None;
    }
    let used = last_used(case, top, details);
    let stays = if used.is_none() {
        Some(Stays::Unchecked)
    } else if used.is_some_and(|used| !is_quiet(used, case.time)) {
        Some(Stays::ChatInUse)
    } else if is_connected(case, &members, browsers) || reaches_out(case, &members) {
        Some(Stays::Connected)
    } else if is_working(case, &members) {
        Some(Stays::Working)
    } else {
        let window = || has_window(case, &members).then_some(Stays::Window);
        needed_by_another_chat(case, details).or_else(window)
    };
    Some(Family {
        what: What::Server,
        app: details.app()?.0,
        runs,
        ports,
        folder: Some(details.folder.clone()),
        used,
        look_first: false,
        stays,
        chat: session,
        members,
    })
}

fn members(case: &Case, top: &Running) -> Vec<Running> {
    let below = case.now.below(top).into_iter();
    [top].into_iter().chain(below).cloned().collect()
}

/// The first program of a family that is no shell, if all that the shells above it do is wait.
fn below_shells<'a>(case: &Case, members: &'a [Running]) -> Option<&'a Running> {
    let mut first = &members[0];
    while SHELLS.contains(&&*first.name) {
        let details = (case.read)(first)?;
        if !details.is_ordinary() || !details.is_command(&first.name) {
            return None;
        }
        first = only_child(case, first, members)?;
    }
    Some(first)
}

/// What a shell waits for. With more than one child it does something else too.
fn only_child<'a>(case: &Case, shell: &Running, members: &'a [Running]) -> Option<&'a Running> {
    let mut children = members.iter().filter(|member| {
        let parent = case.now.parent_of(member);
        member.name != "conhost.exe" && parent.is_some_and(|parent| parent.is(shell))
    });
    let child = children.next()?;
    children.next().is_none().then_some(child)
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

/// When its Claude chat was last used. `/branch` goes on in the same Claude Code with a new chat.
/// `None` if nobody can say.
fn last_used(case: &Case, top: &Running, details: &Details) -> Option<u64> {
    if case.chats.unclear || is_unlisted(case, top, details) {
        return None;
    }
    // A Codex that a Claude chat started hands on the marks of both, and the Claude chat can be
    // quiet while that one works.
    let other_apps = [CODEX_CHAT, OPEN_CODE_CHAT];
    if other_apps
        .iter()
        .any(|mark| details.variable(mark).is_some())
    {
        return None;
    }
    let used = case.chats.used(details.claude_chat()?)?;
    let mut same_claude = case
        .chats
        .open
        .iter()
        .filter(|chat| details.is_from(chat.program));
    same_claude.try_fold(used, |used, chat| {
        Some(used.max(case.chats.used_now(chat)?))
    })
}

/// Why something stays that a person could still use for the chat, if it has to.
fn needs_quiet_chat(case: &Case, used: Option<u64>) -> Option<Stays> {
    match used {
        Some(used) if is_quiet(used, case.time) => None,
        Some(_) => Some(Stays::ChatInUse),
        None => Some(Stays::Unchecked),
    }
}

fn has_window(case: &Case, members: &[Running]) -> bool {
    below_terminal(case, members) || members.iter().any(|one| case.now.has_window(one.id))
}

/// The window of a terminal keeps the number of the program that opened it, also after that one
/// has ended.
fn below_terminal(case: &Case, members: &[Running]) -> bool {
    case.now.has_window(members[0].parent)
}

/// Whether anybody outside of the family is or just was connected to it.
fn is_connected(case: &Case, members: &[Running], browsers: &[Family]) -> bool {
    let is_left = |browser: &Family| {
        let is_quiet = browser.used.is_some_and(|used| is_quiet(used, case.time));
        browser.stays.is_none() && is_quiet && !browser.look_first
    };
    let is_nobody = |id: &u32| {
        members.iter().any(|member| member.id == *id)
            || browsers
                .iter()
                .any(|browser| browser.has(*id) && is_left(browser))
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

/// Claude Code lists all of its open chats. If the one that started this program runs and is not
/// in the list, then nobody knows what else is missing there.
fn is_unlisted(case: &Case, top: &Running, details: &Details) -> bool {
    let mut programs = case.now.programs.iter();
    programs.any(|program| details.is_from(program.id) && program.created <= top.created)
        && !case
            .chats
            .open
            .iter()
            .any(|chat| details.is_from(chat.program))
}

/// A new chat in the same project finds the server running and uses it.
fn needed_by_another_chat(case: &Case, server: &Details) -> Option<Stays> {
    let home = ai_apps::real(&case.places.home);
    let folder = ai_apps::real(&server.folder);
    let is_near = |chat: &&Open| {
        let other = ai_apps::real(&chat.folder);
        // A chat in the home folder does not work on everything below it.
        ai_apps::inside(&other, &folder)
            || ai_apps::inside(&folder, &other) && !ai_apps::inside(&home, &other)
    };
    let mut near = case.chats.open.iter().filter(is_near);
    near.find_map(|chat| match case.chats.used_now(chat) {
        Some(used) => (!is_quiet(used, case.time)).then_some(Stays::OtherChat),
        None => Some(Stays::Unchecked),
    })
}

/// An agent can come back to its test browser after a long pause, with a new script. Nothing shows
/// that, but it comes back to one of the last that its chat started.
fn keep_last_browsers(case: &Case, browsers: &mut [Family]) {
    browsers.sort_by_key(|browser| Reverse(browser.main().created));
    let mut newer: BTreeMap<String, usize> = BTreeMap::new();
    for browser in browsers {
        let newer = newer.entry(browser.chat.clone()).or_default();
        *newer += 1;
        if browser.stays.is_none() && *newer <= LAST_BROWSERS {
            browser.stays = needs_quiet_chat(case, browser.used);
        }
    }
}

/// One chat, one answer: if one of its programs has to run on, the others may be needed by it.
fn keep_together(case: &Case, servers: &mut [Family], browsers: &[Family]) {
    let mut sessions: BTreeMap<String, bool> = BTreeMap::new();
    for server in servers.iter() {
        *sessions.entry(server.chat.clone()).or_default() |= server.stays.is_some();
    }
    let mut is_unknown = false;
    let is_command =
        |program: &&Running| COMMANDS.iter().any(|name| program.name.starts_with(name));
    for program in case.now.programs.iter().filter(is_command) {
        let mut known = servers.iter().chain(browsers);
        if known.any(|family| family.has(program.id)) || sessions.values().all(|stays| *stays) {
            continue;
        }
        let Some(details) = (case.read)(program) else {
            // It can belong to any chat of this person. One that has just started cannot be read
            // for a moment, and a short one has ended meanwhile.
            let is_new = age(program, case.time).is_none_or(|age| age < A_MOMENT);
            is_unknown |= program.session == case.now.session && !is_new;
            continue;
        };
        let session = details.claude_chat();
        if let Some(stays) = session.and_then(|session| sessions.get_mut(session)) {
            *stays = true;
        }
    }
    for server in servers {
        let reason = if sessions[&server.chat] {
            Some(Stays::Together)
        } else {
            is_unknown.then_some(Stays::Unchecked)
        };
        server.stays = server.stays.or(reason);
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

    /// Whether this shell runs a command. A person types in the others.
    fn is_command(&self, name: &str) -> bool {
        let arguments = self.arguments.get(1..).unwrap_or_default();
        let has = |names: &[&str]| {
            let is_one = |one: &String| names.iter().any(|name| one.eq_ignore_ascii_case(name));
            arguments.iter().any(is_one)
        };
        match name {
            "cmd.exe" => has(&["/c"]),
            "pwsh.exe" | "powershell.exe" => {
                has(&["-command", "-c", "-encodedcommand", "-file"]) && !has(&["-noexit"])
            }
            _ => {
                // Such as `-c` and `-lc`.
                let is_short = |one: &str, letter| {
                    one.starts_with('-') && !one.starts_with("--") && one.contains(letter)
                };
                let run = arguments.iter().position(|one| is_short(one, 'c'));
                let is_script = arguments.first().is_some_and(|one| !one.starts_with('-'));
                let options = &arguments[..run.map_or(arguments.len(), |place| place + 1)];
                let is_typed = options.iter().any(|one| is_short(one, 'i'));
                (run.is_some() || is_script) && !is_typed && !has(&["--rcfile", "--init-file"])
            }
        }
    }

    /// Whether the Claude Code with this number started it.
    fn is_from(&self, claude: u32) -> bool {
        self.variable(CLAUDE_PID) == Some(&claude.to_string())
    }

    fn variable(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(String::as_str)
    }

    /// Both marks are only on commands and hooks of a chat. One alone is also on helpers of the app.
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
        // It can also be the text of a program, with a password in it.
        let file = self.folder.join(script);
        if !stays_here(&file) || !file.is_file() {
            return None;
        }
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
            _ => parts.last().map(ToString::to_string),
        }
    }
}

/// Whether the browser keeps its data below TEMP or below a build folder, so that nothing of a
/// person is in it.
fn is_throwaway(case: &Case, details: &Details) -> bool {
    const FOLDER: &str = "--user-data-dir=";
    // The browser takes the last one too.
    let mut arguments = details.arguments.iter().rev();
    let folder = arguments.find_map(|argument| argument.strip_prefix(FOLDER));
    let temp = ai_apps::real(&case.places.temp);
    folder.is_some_and(|folder| {
        let folder = ai_apps::real(Path::new(folder.trim_matches('"')));
        folder != temp && ai_apps::inside(&folder, &temp) || is_in_build_folder(&folder)
    })
}

fn is_in_build_folder(folder: &Path) -> bool {
    let is_build_folder = |around: &Path| {
        let (Some(name), Some(project)) = (around.file_name(), around.parent()) else {
            return false;
        };
        let beside = || {
            let files = project.read_dir().into_iter().flatten().flatten();
            let names = files.map(|file| file.file_name().to_string_lossy().into_owned());
            names.collect::<Vec<_>>()
        };
        packages::can_be_made_again(name, &beside(), &[]) && !packages::is_part_of_program(around)
    };
    stays_here(folder) && folder.ancestors().skip(1).any(is_build_folder)
}

#[cfg(test)]
mod tests;
