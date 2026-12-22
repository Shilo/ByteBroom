//! Which folder names mean "a tool can make this again", and the file that proves it.

use std::ffi::OsStr;

/// Project files worth remembering while a folder is read.
const EXACT: [&str; 11] = [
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
];
/// Parts of a path in build output that lead to what no tool can make again, and whether that is
/// everything there. In the others, test builds lie beside the finished releases.
const OWN: [(&str, bool); 7] = [
    ("/outputs/mapping/", true),
    ("/outputs/apk/", false),
    ("/outputs/bundle/", false),
    ("/outputs/flutter-apk/", false),
    // Flutter for Windows, and Tauri or Flutter for Linux.
    ("/runner/release/", true),
    ("/release/bundle/", true),
    // Where a Flutter app keeps its database while somebody develops it.
    ("/sqflite_common_ffi/databases/", true),
];
const DOTNET: [&str; 3] = [".csproj", ".fsproj", ".vbproj"];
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

/// Whether a folder can be made again, judged by the project files beside it and inside it.
///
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
        Some(".gradle") => next_to(&[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ]),
        _ => false,
    }
}

/// Whether a path in packages can lead to files that no tool can make again.
pub fn may_hold_own(package: &OsStr, folder: &str) -> bool {
    let folder = format!("/{}/", folder.to_ascii_lowercase());
    is_build_output(package) && OWN.iter().any(|(part, _)| folder.contains(part))
}

/// Whether a file in packages is one that no tool can make again. A tool can build again, but not
/// the same: nobody can read crash reports of a published app without the mapping of that build.
pub fn is_own(package: &OsStr, file: &str) -> bool {
    let file = format!("/{}", file.to_ascii_lowercase());
    let matches =
        |(part, whole): &(&str, bool)| file.contains(part) && (*whole || file.contains("release"));
    is_build_output(package) && OWN.iter().any(matches)
}

fn is_build_output(package: &OsStr) -> bool {
    ["build", "target", ".dart_tool"]
        .iter()
        .any(|name| package.eq_ignore_ascii_case(name))
}

/// Whether a file or folder directly in a package folder is one that somebody added to a Python
/// environment.
pub fn is_added(package: &OsStr, name: &OsStr) -> bool {
    let is_environment = [".venv", "venv"]
        .iter()
        .any(|venv| package.eq_ignore_ascii_case(venv));
    is_environment && !VENV.iter().any(|known| name.eq_ignore_ascii_case(known))
}

/// Files that prove what the rest of a folder is: that Git ignores it, and that a tool made it.
/// While anything else is left they have to stay, or the next scan would not find it. The one
/// with the higher number goes last.
pub fn is_proof(file: &OsStr) -> u8 {
    if file.eq_ignore_ascii_case(".gitignore") {
        2
    } else {
        u8::from(file.eq_ignore_ascii_case(VENV_PROOF))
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
            let (folder, _) = file.rsplit_once('/').unwrap();
            // The files are only looked at in folders that pass the first check.
            may_hold_own(package, folder) && is_own(package, file)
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
        assert!(own("target", "release/bundle/nsis/setup.exe"));
        assert!(own(
            "target",
            "aarch64-pc-windows-msvc/release/bundle/a.msi"
        ));
        let database = "sqflite_common_ffi/databases/app.db";
        assert!(own(".dart_tool", database));

        for file in [
            "outputs/apk/debug/app.apk",
            "app/outputs/flutter-apk/app-debug.apk",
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
    fn a_python_environment_also_needs_the_file_python_wrote() {
        assert!(check(".venv", "pyproject.toml", "pyvenv.cfg"));
        assert!(!check(".venv", "pyproject.toml", ""));
        assert!(!check(".venv", "", "pyvenv.cfg"));
    }
}
