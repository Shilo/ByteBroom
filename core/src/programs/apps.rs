//! How much memory each open AI app holds, together with everything it started. That is most of
//! what a person sees in Task Manager, and only the app itself can end it safely.

use std::collections::BTreeMap;

use super::shown::OpenApp;
use super::world::{Running, World};
use crate::model::App;

/// Enough to recognize the cause.
const MOST: usize = 2;

/// The memory and the number of all programs with the same name.
type Names<'a> = BTreeMap<&'a str, (u64, u32)>;

pub fn apps(world: &World) -> Vec<OpenApp> {
    let mut apps: BTreeMap<&str, (App, Names)> = BTreeMap::new();
    for program in world.programs.iter().filter(|p| p.session == world.session) {
        let Some((name, app)) = owner(world, program) else {
            continue;
        };
        let names = &mut apps.entry(name).or_insert_with(|| (app, Names::new())).1;
        let (memory, count) = names.entry(&program.name).or_default();
        *memory += program.memory;
        *count += 1;
    }
    let mut apps: Vec<_> = apps
        .into_values()
        .map(|(app, names)| sum(app, names))
        .collect();
    apps.sort_by_key(|app| std::cmp::Reverse(app.memory));
    apps
}

fn sum(app: App, names: Names) -> OpenApp {
    let memory = names.values().map(|(memory, _)| memory).sum();
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by_key(|(_, (memory, _))| std::cmp::Reverse(*memory));
    let names = names.into_iter().take(MOST);
    let most = names
        .map(|(name, (_, count))| (name.to_owned(), count))
        .collect();
    OpenApp { app, memory, most }
}

/// The outermost AI app that this program belongs to.
fn owner(world: &World, program: &Running) -> Option<(&'static str, App)> {
    let mut owner = None;
    let mut next = Some(program);
    // Programs that started in the same moment could name each other as parents.
    for _ in 0..64 {
        let Some(program) = next else { break };
        let app = app(&program.name);
        // An app can open the browser of the person, or an editor. Those are not its own.
        if app.is_none() && world.has_window(program.id) {
            break;
        }
        owner = app.or(owner);
        next = world.parent_of(program);
    }
    owner
}

fn app(name: &str) -> Option<(&'static str, App)> {
    match name {
        "claude.exe" => Some(("Claude", App::Claude)),
        // The desktop app of Codex is a part of ChatGPT.
        "codex.exe" | "chatgpt.exe" => Some(("Codex", App::Codex)),
        "opencode.exe" => Some(("OpenCode", App::OpenCode)),
        name if name.starts_with("t3 code") => Some(("T3 Code", App::T3)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(id: u32, parent: u32, name: &str, memory: u64) -> Running {
        Running {
            id,
            parent,
            created: u64::from(id),
            name: name.into(),
            memory,
            ..Running::default()
        }
    }

    #[test]
    fn counts_everything_below_the_outermost_app() {
        let mut world = World {
            programs: vec![
                program(1, 0, "explorer.exe", 1000),
                program(2, 1, "t3 code (nightly).exe", 10),
                program(3, 2, "claude.exe", 20),
                program(4, 3, "node.exe", 5),
                program(5, 3, "node.exe", 6),
                program(6, 5, "conhost.exe", 1),
                program(7, 1, "claude.exe", 7),
                program(8, 1, "node.exe", 500),
            ],
            ..World::default()
        };
        let most = |names: &[(&str, u32)]| -> Vec<(String, u32)> {
            names
                .iter()
                .map(|(name, count)| ((*name).to_owned(), *count))
                .collect()
        };
        let t3 = OpenApp {
            app: App::T3,
            memory: 42,
            most: most(&[("claude.exe", 1), ("node.exe", 2)]),
        };
        let claude = OpenApp {
            app: App::Claude,
            memory: 7,
            most: most(&[("claude.exe", 1)]),
        };
        assert_eq!(apps(&world), [t3, claude]);

        // A browser that the app opened for a person, with what belongs to that browser.
        world.programs.push(program(9, 2, "chrome.exe", 900));
        world.programs.push(program(10, 9, "chrome.exe", 900));
        world.windows.insert(9);
        assert_eq!(apps(&world)[0].memory, 42);
    }
}
