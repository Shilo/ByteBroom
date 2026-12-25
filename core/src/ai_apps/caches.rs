//! What tools downloaded and keep, to spare the next download. Only folders in which a tool finds
//! that something is missing and gets it again by itself. Beside them the same tools keep
//! passwords, settings, and programs that run right now, so nothing else in there is listed.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Found, Known, Places, for_each, name, real, whole};
use crate::clean::set_aside::first_name;
use crate::model::{App, Item, Keep, Kind};

const NPM: &str = "npm";
const GRADLE: &str = "Gradle";
const NUGET: &str = "NuGet";
/// Nothing is ever deleted there, only hidden. A package from any other place can be gone.
const NUGET_ORG: &str = "https://api.nuget.org/v3/index.json";

pub fn caches(places: &Places, known: &Known) -> Found {
    let home = real(&places.home);
    let mut found = Found::default();
    let mut all = Vec::new();
    for (place, tool) in shelves(&home) {
        all.extend(found.folders(&place).into_iter().map(|own| (own, tool)));
    }
    // One folder for each package, and in it one for each version.
    for package in found.folders(&nuget(&home)) {
        all.extend(found.folders(&package).into_iter().map(|own| (own, NUGET)));
    }
    for part in for_each(&all, |(folder, tool)| {
        let mut found = Found::default();
        let item = cache(&mut found, known, &home, folder, tool);
        found.items.extend(item);
        found
    }) {
        found.add(part);
    }
    found
}

/// Judges one of them again, right before it goes. Does not find links from other folders.
pub fn cache_again(places: &Places, folder: &Path) -> Option<Item> {
    let home = real(&places.home);
    let shelf = folder.parent()?;
    let tool = if shelf.parent()? == nuget(&home) {
        NUGET
    } else {
        shelves(&home).into_iter().find(|(own, _)| own == shelf)?.1
    };
    let mut found = Found::default();
    // Not if a link took its place.
    let is_there = found.folders(shelf).iter().any(|own| own == folder);
    let known = Known::around(folder);
    is_there.then(|| cache(&mut found, &known, &home, folder, tool))?
}

/// Where these tools keep a folder for each version.
fn shelves(home: &Path) -> [(PathBuf, &'static str); 3] {
    let gradle = home.join(".gradle");
    [
        (home.join("AppData").join("Local").join("npm-cache"), NPM),
        (gradle.join("caches"), GRADLE),
        (gradle.join("wrapper").join("dists"), GRADLE),
    ]
}

fn nuget(home: &Path) -> PathBuf {
    home.join(".nuget").join("packages")
}

fn is_cache(folder: &Path, tool: &str) -> bool {
    let name = name(folder);
    let first = first_name(&name);
    // A cleanup that stopped half way left the rest of a cache, which had all of this before.
    let is_rest = first != name;
    let has = |inside: &str| is_rest || folder.join(inside).symlink_metadata().is_ok();
    match tool {
        NPM => first == "_cacache" && has("content-v2") && has("index-v5"),
        GRADLE => match first.strip_prefix("gradle-") {
            Some(program) => {
                let version = ["-bin", "-all"]
                    .iter()
                    .find_map(|end| program.strip_suffix(end));
                version.is_some_and(is_version)
            }
            None => is_version(first) && has("fileHashes"),
        },
        _ => is_rest || is_from_nuget_org(folder) && !is_program(folder),
    }
}

/// "8.14" and "9.0-rc-1", as Gradle calls them. Not "8.14-old", which somebody put aside, and not
/// "8.14-acme" from a company.
fn is_version(name: &str) -> bool {
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let (numbers, early) = match name.split_once('-') {
        Some((numbers, early)) => (numbers, Some(early)),
        None => (name, None),
    };
    let is_early = |early: &str| {
        let number = ["rc-", "milestone-"]
            .iter()
            .find_map(|start| early.strip_prefix(start));
        number.is_some_and(is_number)
    };
    numbers.contains('.') && numbers.split('.').all(is_number) && early.is_none_or(is_early)
}

/// NuGet writes down where each package came from. One from a folder on this PC or from a company
/// can be the only copy.
fn is_from_nuget_org(folder: &Path) -> bool {
    #[derive(serde::Deserialize)]
    struct Origin {
        source: String,
    }
    let origin = folder.join(".nupkg.metadata");
    // A link could lead to another computer.
    let is_file = origin.symlink_metadata().is_ok_and(|own| own.is_file());
    let Some(origin) = is_file.then(|| fs::read(origin).ok()).flatten() else {
        return false;
    };
    serde_json::from_slice::<Origin>(&origin).is_ok_and(|origin| origin.source == NUGET_ORG)
}

/// A program that a project uses, such as a formatter. A build does not get it again: somebody has
/// to run `dotnet tool restore` first.
fn is_program(package: &Path) -> bool {
    let folders = |folder: &Path| Found::default().folders(folder);
    let frameworks = folders(&package.join("tools"));
    let mut systems = frameworks.iter().flat_map(|framework| folders(framework));
    systems.any(|system| {
        system
            .join("DotnetToolSettings.xml")
            .symlink_metadata()
            .is_ok()
    })
}

/// npm clones packages from Git into its cache, and leaves the clone if it is stopped. Nobody works
/// in one of those.
fn without_clones(known: &Known, cache: &Path) -> Known {
    let clones = cache.join("tmp");
    let is_clone = |checkout: &PathBuf| {
        let inside = checkout.strip_prefix(&clones).ok();
        let first = inside.and_then(|inside| inside.iter().next());
        first.is_some_and(|first| first.to_string_lossy().starts_with("git-clone"))
    };
    let mut known = known.clone();
    known.checkouts.retain(|checkout| !is_clone(checkout));
    known
}

/// `None` when it is no cache, or holds no files.
fn cache(found: &mut Found, known: &Known, home: &Path, folder: &Path, tool: &str) -> Option<Item> {
    if !is_cache(folder, tool) {
        return None;
    }
    let without_clones = (tool == NPM).then(|| without_clones(known, folder));
    let known = without_clones.as_ref().unwrap_or(known);
    let item = whole(found, known, home, Kind::Caches, App::Claude, folder)?;
    let is_linked = known.linked.contains(folder);
    let own = name(folder);
    Some(Item {
        name: match tool {
            NUGET => format!("{} {own}", name(folder.parent()?)),
            _ => own,
        },
        project: tool.into(),
        app: None,
        keep: item.keep.or(is_linked.then_some(Keep::Linked)),
        ..item
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Home, set_age};
    use super::*;
    use crate::recycle::tests::junction;
    use std::time::Duration;

    const NPM_CACHE: &str = "AppData/Local/npm-cache";

    fn origin(home: &Home, package: &str, source: &str) {
        let path = home.file(&format!(".nuget/packages/{package}/.nupkg.metadata"), 0);
        let origin = format!(r#"{{ "version": 2, "contentHash": "a==", "source": "{source}" }}"#);
        fs::write(&path, origin).unwrap();
        set_age(&path, Duration::from_secs(3600));
    }

    fn found(home: &Home) -> Vec<(String, String, u64)> {
        let found = caches(&home.places, &Known::default());
        assert_eq!(found.unreadable, Vec::<PathBuf>::new());
        let rows = found.items.into_iter().map(|item| {
            assert_eq!(
                (item.kind, item.keep, item.new_files),
                (Kind::Caches, None, 0)
            );
            let again = cache_again(&home.places, Path::new(&item.path)).unwrap();
            assert_eq!(again.bytes, item.bytes);
            (item.project, item.name, item.bytes)
        });
        let mut rows: Vec<_> = rows.collect();
        rows.sort();
        rows
    }

    #[test]
    fn lists_only_what_the_tool_gets_again_by_itself() {
        let home = Home::new();
        home.file(&format!("{NPM_CACHE}/_cacache/content-v2/a"), 10);
        home.file(&format!("{NPM_CACHE}/_cacache/index-v5/a"), 1);
        home.file(".gradle/caches/8.14/fileHashes/a", 20);
        home.file(".gradle/caches/9.0-rc-1/fileHashes/a", 30);
        home.file(".gradle/wrapper/dists/gradle-8.14-all/hash/a", 40);
        home.file(".nuget/packages/some.package/1.2.3/lib/a.dll", 50);
        origin(&home, "some.package/1.2.3", NUGET_ORG);
        // Programs that run now, settings that can hold passwords, files from a server that can be
        // gone, and what somebody put aside.
        for other in [
            &format!("{NPM_CACHE}/_npx/hash/node_modules/a"),
            &format!("{NPM_CACHE}/_logs/a"),
            ".gradle/gradle.properties",
            ".gradle/init.d/a.gradle",
            ".gradle/caches/modules-2/files-2.1/a.jar",
            ".gradle/caches/8.14.broken-2026-12-16/fileHashes/a",
            ".gradle/caches/7.0/no-cache-of-gradle",
            ".gradle/caches/8.14-old/fileHashes/a",
            ".gradle/caches/8.14-rc-own/fileHashes/a",
            ".gradle/wrapper/dists/own-build/a",
            ".gradle/wrapper/dists/gradle-8.14-all - Copy/a",
            ".gradle/wrapper/dists/gradle-8.14-all.broken-2026-12-16/a",
            // From a company, whose server can be gone.
            ".gradle/wrapper/dists/gradle-8.14-acme-bin/a",
            ".nuget/NuGet.Config",
            ".nuget/packages/unknown.origin/1.0.0/a.dll",
        ] {
            home.file(other, 1000);
        }
        home.file(".nuget/packages/own.package/1.0.0/a.dll", 1000);
        origin(&home, "own.package/1.0.0", r"C:\\own-packages");
        // Only `dotnet tool restore` gets it again, and until then the project cannot use it.
        let settings = "tools/net8.0/any/DotnetToolSettings.xml";
        home.file(&format!(".nuget/packages/formatter/1.0.0/{settings}"), 1000);
        origin(&home, "formatter/1.0.0", NUGET_ORG);

        let size = |package: &str| {
            let path = home.places.home.join(".nuget/packages").join(package);
            crate::walk::measure(&path, &Default::default()).bytes
        };
        let row = |tool: &str, name: &str, bytes| (tool.to_string(), name.to_string(), bytes);
        assert_eq!(
            found(&home),
            [
                row("Gradle", "8.14", 20),
                row("Gradle", "9.0-rc-1", 30),
                row("Gradle", "gradle-8.14-all", 40),
                row("NuGet", "some.package 1.2.3", size("some.package/1.2.3")),
                row("npm", "_cacache", 11),
            ]
        );
    }

    #[test]
    fn finds_the_rest_that_a_stopped_cleanup_left() {
        let home = Home::new();
        home.file(&format!("{NPM_CACHE}/_cacache (ByteBroom)/tmp/a"), 1);
        home.file(".gradle/caches/8.14 (ByteBroom)/a", 2);
        home.file(".nuget/packages/a/1.0.0 (ByteBroom 2)/a", 3);
        let sizes: Vec<_> = found(&home).into_iter().map(|(.., bytes)| bytes).collect();
        assert_eq!(sizes, [2, 3, 1]);
    }

    #[test]
    fn keeps_what_a_tool_used_minutes_ago_and_follows_no_link() {
        let home = Home::new();
        home.file(".gradle/caches/8.14/fileHashes/a", 1);
        let busy = home.file(".gradle/caches/8.14/fileHashes/lock", 1);
        set_age(&busy, Duration::from_secs(60));
        let own = home.file("own/caches/9.1/fileHashes/a", 1);
        let caches_folder = home.places.home.join(".gradle").join("caches");
        // `mklink` wants backslashes.
        let own: PathBuf = own.ancestors().nth(2).unwrap().components().collect();
        junction(&caches_folder.join("9.1"), &own);

        let items = caches(&home.places, &Known::default()).items;

        let rows: Vec<_> = items.iter().map(|item| (&*item.name, item.keep)).collect();
        assert_eq!(rows, [("8.14", Some(Keep::Busy))]);
        assert!(cache_again(&home.places, &caches_folder.join("9.1")).is_none());
        assert!(cache_again(&home.places, &own).is_none());
    }
}
