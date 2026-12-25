//! Which folder names mean "a tool can make this again", and the file that proves it.

use std::ffi::{OsStr, OsString};
use std::path::Path;

/// Project files worth remembering while a folder is read.
const EXACT: [&str; 12] = [
    "package.json",
    "Cargo.toml",
    "pom.xml",
    "pyproject.toml",
    "requirements.txt",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pubspec.yaml",
    VENV_PROOF,
    UNITY_PROOF,
];
/// Parts of a path in build output that lead to what no tool can make again.
const OWN: [&str; 4] = [
    "/outputs/mapping/",
    // Flutter for Windows, and Tauri or Flutter for Linux.
    "/runner/release/",
    "/release/bundle/",
    // Where a Flutter app keeps its database while somebody develops it.
    "/sqflite_common_ffi/databases/",
];
/// Finished apps, wherever a tool puts them.
const INSTALLERS: [&str; 10] = [
    ".msi",
    ".msix",
    ".appx",
    ".apk",
    ".aab",
    ".ipa",
    ".dmg",
    ".deb",
    ".rpm",
    ".appimage",
];
const DOTNET: [&str; 3] = [".csproj", ".fsproj", ".vbproj"];
/// Every Unity project has both. A program for the Mac can have a `Library` too.
const UNITY_FOLDERS: [&str; 2] = ["Assets", "ProjectSettings"];
/// Where Unity notes what it made from the files in `Assets`.
const UNITY_PROOF: &str = "ArtifactDB";
/// Python writes this into every virtual environment it makes.
const VENV_PROOF: &str = "pyvenv.cfg";
/// What Python, pip, uv, Poetry, and virtualenv put directly into an environment.
const VENV: [&str; 13] = [
    VENV_PROOF,
    "include",
    "lib",
    "lib64",
    "scripts",
    "bin",
    "share",
    "etc",
    "man",
    ".gitignore",
    "cachedir.tag",
    ".lock",
    "pip-selfcheck.json",
];

pub fn is_project_file(name: &OsStr) -> bool {
    EXACT.iter().any(|file| name.eq_ignore_ascii_case(file))
        || DOTNET.iter().any(|end| ends_with(name, end))
}

/// What stands for a Unity project in the list of project files, because folders prove it.
pub fn unity_project(folders: &[OsString]) -> Option<&'static str> {
    let has = |name: &&str| folders.iter().any(|own| own.eq_ignore_ascii_case(name));
    UNITY_FOLDERS.iter().all(has).then_some(UNITY_FOLDERS[1])
}

/// Whether a folder can be made again, judged by the project files beside it and inside it.
///
/// Godot's `.godot` is missing on purpose: it keeps the passwords for exports there.
/// `dist` is missing on purpose: people keep finished releases there. So is `bin`: a .NET program
/// keeps its data beside itself when it only gives a file name.
pub fn can_be_made_again(folder: &OsStr, beside: &[String], inside: &[String]) -> bool {
    let next_to = |files: &[&str]| files.iter().any(|file| has(beside, file));
    match folder.to_ascii_lowercase().to_str() {
        Some("node_modules" | ".next" | ".nuxt" | ".svelte-kit" | ".turbo") => {
            next_to(&["package.json"])
        }
        Some("target") => next_to(&["Cargo.toml", "pom.xml"]),
        Some(".venv" | "venv") => {
            next_to(&["pyproject.toml", "requirements.txt"]) && has(inside, VENV_PROOF)
        }
        Some("obj") => beside
            .iter()
            .any(|file| DOTNET.iter().any(|end| ends_with(OsStr::new(file), end))),
        Some("build") => next_to(&["build.gradle", "build.gradle.kts", "pubspec.yaml"]),
        Some(".dart_tool") => next_to(&["pubspec.yaml"]),
        Some("library") => next_to(&[UNITY_FOLDERS[1]]) && has(inside, UNITY_PROOF),
        Some(".gradle") => next_to(&[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ]),
        _ => false,
    }
}

/// Whether a folder is a part of a finished program, which stops working without it. Nobody can
/// install only this part again: it came with the program.
pub fn is_part_of_program(folder: &Path) -> bool {
    let above = folder.parent().into_iter().flat_map(Path::components);
    let above: Vec<_> = above.map(|part| part.as_os_str()).collect();
    let is = |part: &OsStr, name: &str| part.eq_ignore_ascii_case(name);
    // An installed package, such as npm in the folder of Node.js.
    above.iter().any(|part| is(part, "node_modules"))
        // Where every Electron app has its own files.
        || above
            .windows(2)
            .any(|parts| is(parts[0], "resources") && is(parts[1], "app"))
}

/// Whether a folder like this can hold files that no tool can make again.
pub fn may_hold_own(package: &OsStr) -> bool {
    is_environment(package)
        // Unity builds for Android in its `Library`.
        || ["build", "target", ".dart_tool", "library"]
            .iter()
            .any(|name| package.eq_ignore_ascii_case(name))
}

/// Whether a file in such a folder is one that no tool can make again. A tool can build again, but
/// not the same: nobody can read crash reports of a published app without the mapping of that
/// build. In a Python environment it is a file that somebody added.
pub fn is_own(package: &OsStr, file: &str) -> bool {
    let file = file.to_ascii_lowercase();
    if is_environment(package) {
        let first = file.split('/').next().unwrap_or_default();
        return !VENV.contains(&first);
    }
    let file = format!("/{file}");
    let is_installer = INSTALLERS.iter().any(|end| file.ends_with(end));
    OWN.iter().any(|part| file.contains(part)) || is_installer && !is_debug(&file)
}

/// Whether a build tool made this for tests: "debug/app.msi", "freeDebug/app.aab", or
/// "app-debug.apk". A product can have "debug" in its name too.
fn is_debug(file: &str) -> bool {
    file.contains("debug/") || file.ends_with("-debug.apk")
}

fn is_environment(package: &OsStr) -> bool {
    [".venv", "venv"]
        .iter()
        .any(|name| package.eq_ignore_ascii_case(name))
}

/// Files that prove what the rest of a folder is: that Git ignores it, and that a tool made it.
/// While anything else is left they have to stay, or the next scan would not find it. The one
/// with the higher number goes last.
pub fn is_proof(file: &OsStr) -> u8 {
    if file.eq_ignore_ascii_case(".gitignore") {
        2
    } else {
        let proves = |name: &&str| file.eq_ignore_ascii_case(name);
        u8::from([VENV_PROOF, UNITY_PROOF].iter().any(proves))
    }
}

fn has(files: &[String], name: &str) -> bool {
    files.iter().any(|file| file.eq_ignore_ascii_case(name))
}

fn ends_with(name: &OsStr, end: &str) -> bool {
    name.to_ascii_lowercase()
        .to_str()
        .is_some_and(|name| name.ends_with(end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(folder: &str, beside: &str, inside: &str) -> bool {
        can_be_made_again(OsStr::new(folder), &[beside.into()], &[inside.into()])
    }

    #[test]
    fn needs_the_matching_project_file() {
        assert!(check("node_modules", "package.json", ""));
        assert!(check("target", "Cargo.toml", ""));
        assert!(check("obj", "App.csproj", ""));
        assert!(check("build", "build.gradle.kts", ""));
        assert!(check("build", "pubspec.yaml", ""));
        assert!(check(".dart_tool", "pubspec.yaml", ""));
        assert!(!check(".dart_tool", "package.json", ""));
        assert!(!check("node_modules", "Cargo.toml", ""));
        assert!(!check("target", "package.json", ""));
        assert!(!check("bin", "App.csproj", ""));
        assert!(!check("dist", "package.json", ""));
    }

    #[test]
    fn knows_what_no_tool_can_make_again() {
        let own = |package: &str, file: &str| {
            let package = OsStr::new(package);
            may_hold_own(package) && is_own(package, file)
        };
        for file in [
            "outputs/mapping/release/mapping.txt",
            "outputs/apk/release/app.apk",
            "outputs/apk/free/release/app.apk",
            "outputs/bundle/freeRelease/app.aab",
            "app/outputs/flutter-apk/app-release.apk",
            "app/outputs/bundle/release/app-release.aab",
            "app/outputs/mapping/release/mapping.txt",
            "windows/x64/runner/Release/app.exe",
            "linux/x64/release/bundle/app",
        ] {
            assert!(own("build", file), "{file}");
        }
        let of_unity = "Bee/Android/Prj/IL2CPP/Gradle/launcher/build/outputs/mapping/release/a.txt";
        assert!(own("Library", of_unity));
        assert!(!own("Library", "PackageCache/com.unity.a/a.dll"));
        assert!(own("target", "release/bundle/nsis/setup.exe"));
        assert!(own("target", "wix/app-1.0.0.msi"));
        assert!(own("target", "release/DebuggerPro.msi"));
        assert!(own("target", "release/my-debugger.msi"));
        assert!(own("target", "release/node-debug-tools-1.0.msi"));
        assert!(own("build", "outputs/apk/production/app-signed.apk"));
        assert!(own(
            "target",
            "aarch64-pc-windows-msvc/release/bundle/a.msi"
        ));
        let database = "sqflite_common_ffi/databases/app.db";
        assert!(own(".dart_tool", database));

        for file in [
            "outputs/apk/debug/app.apk",
            "app/outputs/flutter-apk/app-debug.apk",
            "outputs/apk/androidTest/free/debug/app-free-debug-androidTest.apk",
            "outputs/bundle/freeDebug/app-free.aab",
            "outputs/logs/release.txt",
            "windows/x64/runner/Debug/app.exe",
        ] {
            assert!(!own("build", file), "{file}");
        }
        for file in ["release/app.exe", "debug/bundle/setup.exe"] {
            assert!(!own("target", file), "{file}");
        }
        assert!(!own("node_modules", "outputs/mapping/a"));
    }

    #[test]
    fn a_unity_library_needs_the_project_around_it_and_what_unity_wrote() {
        let folders = |names: &[&str]| names.iter().map(OsString::from).collect::<Vec<_>>();
        let project = unity_project(&folders(&["Library", "assets", "ProjectSettings"])).unwrap();
        assert!(check("Library", project, "ArtifactDB"));
        assert!(!check("Library", project, ""));
        assert!(!check("Library", "package.json", "ArtifactDB"));
        assert!(!check("UserSettings", project, "ArtifactDB"));
        assert_eq!(unity_project(&folders(&["Library", "Assets"])), None);
        assert!(!check(".godot", "project.godot", ""));
    }

    #[test]
    fn a_python_environment_also_needs_the_file_python_wrote() {
        assert!(check(".venv", "pyproject.toml", "pyvenv.cfg"));
        assert!(!check(".venv", "pyproject.toml", ""));
        assert!(!check(".venv", "", "pyvenv.cfg"));
    }
}
