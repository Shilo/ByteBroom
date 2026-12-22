//! Copies of a project that an AI app made to work in.

use std::path::{Path, PathBuf};

use super::{CODEX, Found, Known, Places, below, inside, item, name, real, same, text};
use crate::git::checkout::main_of_linked;
use crate::model::{App, Item, Keep, Kind};
use crate::walk::{self, Size};

/// Codex leaves this empty file behind when it removes a copy.
const CODEX_MARKER: &str = ".codex-worktree-name";
const EXTRAS: usize = 3;

/// The app that made the copy at this path, judged by where it is.
pub fn maker(places: &Places, copy: &Path) -> Option<App> {
    let home = real(&places.home);
    // First, because Claude Code also makes copies inside the copies of other apps.
    if claude_repository(copy).is_some() {
        Some(App::Claude)
    } else if is_below(copy, &t3_root(&home)) {
        Some(App::T3)
    } else if is_below(copy, &codex_root(&home)) {
        Some(App::Codex)
    } else {
        None
    }
}

/// Folders where an app keeps its copies, but with no `.git`, so nothing proves their work is saved.
pub fn forgotten(places: &Places, known: &Known) -> Found {
    let home = real(&places.home);
    let mut found = Found::default();

    let root = t3_root(&home);
    for folder in found.folders(&root) {
        // The other copies in this folder still know where their project is.
        let project = known
            .checkouts
            .iter()
            .filter(|checkout| is_below(checkout, &folder))
            .find_map(|checkout| main_of_linked(checkout))
            .unwrap_or_else(|| folder.clone());
        for copy in found.folders(&folder) {
            if let Some(size) = without_git(&mut found, known, &root, &copy) {
                let item = Item {
                    project: name(&project),
                    project_path: text(&project),
                    ..forgotten_item(&mut found, App::T3, &copy, &size)
                };
                found.items.push(item);
            }
        }
    }

    let root = codex_root(&home);
    for copy in found.folders(&root) {
        if let Some(size) = without_git(&mut found, known, &root, &copy) {
            // Codex uses `<id>/<project>`, so a single folder inside is the project.
            let (project, project_path) = match found.folders(&copy).as_slice() {
                [project] => (name(project), text(project)),
                _ => (CODEX.into(), text(&root)),
            };
            let item = Item {
                project,
                project_path,
                ..forgotten_item(&mut found, App::Codex, &copy, &size)
            };
            found.items.push(item);
        }
    }
    found
}

/// The size of a folder that holds files but belongs to no checkout.
fn without_git(found: &mut Found, known: &Known, root: &Path, copy: &Path) -> Option<Size> {
    // A `.git` above the app's own folder, such as one in the home folder, says nothing about it.
    let in_checkout = known
        .checkouts
        .iter()
        .any(|c| inside(copy, c) && is_below(c, root));
    if in_checkout || known.has_checkout_in(copy) || known.counts(copy) {
        return None;
    }
    let mut size = walk::measure(copy, &known.counted);
    found.unreadable.append(&mut size.unreadable);
    if copy.join(CODEX_MARKER).is_file() {
        size.files = size.files.saturating_sub(1);
    }
    (size.files > 0).then_some(size)
}

fn forgotten_item(found: &mut Found, app: App, copy: &Path, size: &Size) -> Item {
    let mut extras: Vec<String> = found
        .list(copy)
        .iter()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != CODEX_MARKER)
        .collect();
    extras.sort();
    extras.truncate(EXTRAS);
    Item {
        extras,
        keep: Some(Keep::Unknown),
        ..item(Kind::Copies, app, copy, size)
    }
}

/// The project a working folder belongs to: its heading, and a path that tells it apart.
pub(super) fn project_of(home: &Path, folder: &Path) -> (String, PathBuf) {
    if let Some(repository) = claude_repository(folder) {
        return project_of(home, &repository);
    }
    let t3 = t3_root(home);
    if let Some(project) = below(folder, &t3).and_then(|rest| part(&rest, 0)) {
        return (project.clone(), t3.join(project));
    }
    let codex = codex_root(home);
    if let Some(rest) = below(folder, &codex)
        && let Some(id) = part(&rest, 0)
    {
        let project = part(&rest, 1).unwrap_or_else(|| id.clone());
        return (project, codex.join(id));
    }
    // A `.git` in the home folder, or above it, does not make everything inside one project.
    let repository = folder
        .ancestors()
        .take_while(|a| is_local(a) && !inside(home, a))
        .find(|a| a.join(".git").exists())
        .unwrap_or(folder);
    (name(repository), repository.to_path_buf())
}

/// A copy's path does not say where its project is. When exactly one real project has that name,
/// the copy goes under it, so that the window shows one heading and not two.
pub(super) fn join_headings(home: &Path, items: &mut [Item]) {
    let roots = [t3_root(home), codex_root(home)];
    let in_app = |path: &str| roots.iter().any(|root| is_below(Path::new(path), root));
    let mut projects: Vec<(String, String)> = items
        .iter()
        .filter(|item| !in_app(&item.project_path))
        .map(|item| (item.project.clone(), item.project_path.clone()))
        .collect();
    projects.sort();
    projects.dedup_by(|a, b| same(a.1.as_ref(), b.1.as_ref()));
    for item in items {
        if in_app(&item.project_path) {
            let mut named = projects
                .iter()
                .filter(|(name, _)| same(name.as_ref(), item.project.as_ref()));
            if let (Some((name, path)), None) = (named.next(), named.next()) {
                item.project.clone_from(name);
                item.project_path.clone_from(path);
            }
        }
    }
}

/// Asking a network drive that is gone can take a long time.
fn is_local(path: &Path) -> bool {
    path.is_absolute() && !path.to_string_lossy().starts_with(r"\\")
}

fn part(path: &Path, index: usize) -> Option<String> {
    let part = path.components().nth(index)?;
    Some(part.as_os_str().to_string_lossy().into_owned())
}

/// The repository around a `.claude/worktrees/<name>` folder.
fn claude_repository(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|copy| {
        let worktrees = copy.parent()?;
        let claude = worktrees.parent()?;
        let matches = same(worktrees.file_name()?, "worktrees".as_ref())
            && same(claude.file_name()?, ".claude".as_ref());
        matches.then(|| claude.parent().map(Path::to_path_buf))?
    })
}

fn is_below(path: &Path, folder: &Path) -> bool {
    below(path, folder).is_some_and(|rest| rest != Path::new(""))
}

fn t3_root(home: &Path) -> PathBuf {
    home.join(".t3").join("worktrees")
}

fn codex_root(home: &Path) -> PathBuf {
    home.join(".codex").join("worktrees")
}

#[cfg(test)]
mod tests {
    use super::super::testing::Home;
    use super::*;
    use std::collections::HashSet;
    use std::fs;

    #[test]
    fn knows_the_maker_from_the_location() {
        let home = Home::new();
        let maker = |path: &str| maker(&home.places, &home.places.home.join(path));
        assert_eq!(maker(".t3/worktrees/app/one"), Some(App::T3));
        assert_eq!(maker(".codex/worktrees/12ab/app"), Some(App::Codex));
        assert_eq!(maker("code/app/.claude/worktrees/one"), Some(App::Claude));
        assert_eq!(
            maker(".t3/worktrees/app/one/.claude/worktrees/two"),
            Some(App::Claude)
        );
        assert_eq!(maker("code/app"), None);
        assert_eq!(maker(".t3/worktrees-old/app"), None);
        assert_eq!(maker(".t3/worktrees"), None);
        if cfg!(windows) {
            assert_eq!(maker(".T3/Worktrees/app/one"), Some(App::T3));
        }
    }

    #[test]
    fn finds_folders_without_git() {
        let home = Home::new();
        home.file(".t3/worktrees/app/lost/src/main.rs", 10);
        home.file(".t3/worktrees/app/lost/notes.md", 5);
        home.file(".codex/worktrees/12ab/site/index.html", 7);
        home.file(".codex/worktrees/12ab/.codex-worktree-name", 0);
        home.file(".codex/worktrees/named/a.txt", 3);

        let found = forgotten(&home.places, &Known::default());

        let rows: Vec<_> = found
            .items
            .iter()
            .map(|i| (i.project.as_str(), i.name.as_str(), i.bytes, i.count))
            .collect();
        assert_eq!(
            rows,
            [
                ("app", "lost", 15, 2),
                ("site", "12ab", 7, 1),
                ("Codex", "named", 3, 1)
            ]
        );
        assert_eq!(found.items[0].extras, ["notes.md", "src"]);
        assert_eq!(found.items[1].extras, ["site"]);
        assert!(
            found
                .items
                .iter()
                .all(|i| i.keep == Some(Keep::Unknown) && i.kind == Kind::Copies)
        );
    }

    #[test]
    fn leaves_out_empty_folders() {
        let home = Home::new();
        let root = &home.places.home;
        fs::create_dir_all(root.join(".t3/worktrees/app/empty")).unwrap();
        fs::create_dir_all(root.join(".t3/worktrees/app/nested/a/b")).unwrap();
        home.file(".codex/worktrees/12ab/.codex-worktree-name", 0);
        assert!(forgotten(&home.places, &Known::default()).items.is_empty());
    }

    #[test]
    fn leaves_out_checkouts_and_folders_around_them() {
        let home = Home::new();
        home.file(".t3/worktrees/app/copy/a", 1);
        home.file(".t3/worktrees/app/deep/inner/a", 1);
        home.file(".t3/worktrees/whole/src/a", 1);
        home.file(".codex/worktrees/12ab/app/a", 1);
        home.file(".t3/worktrees/app/lost/a", 1);
        let root = &home.places.home;
        let known = Known {
            checkouts: vec![
                root.join(".t3/worktrees/app/copy"),
                root.join(".t3/worktrees/app/deep/inner"),
                root.join(".t3/worktrees/whole"),
                root.join(".codex/worktrees/12ab/app"),
                // A home folder kept in Git does not hide what is lost inside it.
                root.clone(),
            ],
            ..Known::default()
        };
        let found = forgotten(&home.places, &known);
        assert_eq!(found.items.len(), 1);
        assert_eq!(found.items[0].name, "lost");
    }

    #[test]
    fn a_lost_copy_joins_the_project_of_the_copies_beside_it() {
        let home = Home::new();
        let main = home.places.home.join("code").join("App");
        fs::create_dir_all(&main).unwrap();
        let copy = home.file(".t3/worktrees/app/copy/.git", 0);
        let pointer = main.join(".git").join("worktrees").join("copy");
        fs::write(&copy, format!("gitdir: {}", text(&pointer))).unwrap();
        home.file(".t3/worktrees/app/lost/a", 1);
        let known = Known {
            checkouts: vec![copy.parent().unwrap().to_path_buf()],
            ..Known::default()
        };
        let found = forgotten(&home.places, &known);
        assert_eq!(found.items[0].project, "App");
        assert_eq!(found.items[0].project_path, text(&main));
    }

    #[test]
    fn does_not_count_twice() {
        let home = Home::new();
        home.file(".t3/worktrees/app/lost/a", 1);
        home.file(".t3/worktrees/app/lost/packages/b", 100);
        home.file(".t3/worktrees/app/taken/a", 1);
        let app = home.places.home.join(".t3").join("worktrees").join("app");
        let known = Known {
            counted: HashSet::from([app.join("lost").join("packages"), app.join("taken")]),
            ..Known::default()
        };
        let found = forgotten(&home.places, &known);
        assert_eq!(found.items.len(), 1);
        assert_eq!(found.items[0].bytes, 1);
    }

    #[test]
    fn names_the_project_of_a_working_folder() {
        let home = Home::new();
        let root = &home.places.home;
        fs::create_dir_all(root.join("code/app/.git")).unwrap();
        let project = |path: &str| project_of(root, &root.join(path));
        let app = ("app".to_string(), root.join("code/app"));
        assert_eq!(project("code/app"), app);
        assert_eq!(project("code/app/src/deep"), app);
        assert_eq!(project("code/app/.claude/worktrees/one"), app);
        assert_eq!(project("code/plain").0, "plain");
        assert_eq!(project(".t3/worktrees/app/one").0, "app");
        assert_eq!(project(".codex/worktrees/12ab/app").0, "app");
    }
}
