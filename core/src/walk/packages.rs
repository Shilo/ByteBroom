//! Which folder names mean "a tool can make this again", and the file that proves it.

use std::ffi::OsStr;

/// Project files worth remembering while a folder is read.
const EXACT: [&str; 10] = [
    "package.json",
    "Cargo.toml",
    "pom.xml",
    "pyproject.toml",
    "requirements.txt",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    VENV_PROOF,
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
        Some("build") => next_to(&["build.gradle", "build.gradle.kts"]),
        Some(".gradle") => next_to(&[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ]),
        _ => false,
    }
}

/// Whether a folder of build output holds finished releases. A tool can build again, but not the
/// same: nobody can read crash reports of a published app without the mapping of that very build.
/// `inside` is the path below the build output.
pub fn is_release(build_output: &OsStr, inside: &str) -> bool {
    let inside = inside.to_ascii_lowercase();
    let parts: Vec<_> = inside.split('/').collect();
    match (build_output.to_ascii_lowercase().to_str(), &parts[..]) {
        (Some("build"), ["outputs", "mapping", ..]) => true,
        // Apps with several flavors have `apk/free/release` and `bundle/freeRelease`.
        (Some("build"), ["outputs", "apk" | "bundle", flavor @ ..]) => {
            flavor.iter().any(|part| part.ends_with("release"))
        }
        // The other form is for another system, such as `aarch64-pc-windows-msvc`.
        (Some("target"), ["release", "bundle", ..] | [_, "release", "bundle", ..]) => true,
        _ => false,
    }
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
        assert!(!check("node_modules", "Cargo.toml", ""));
        assert!(!check("target", "package.json", ""));
        assert!(!check("bin", "App.csproj", ""));
        assert!(!check("dist", "package.json", ""));
    }

    #[test]
    fn knows_finished_releases() {
        let check = |folder: &str, inside| is_release(OsStr::new(folder), inside);
        for inside in [
            "outputs/mapping",
            "outputs/mapping/release",
            "outputs/apk/release",
            "outputs/apk/free/release",
            "outputs/bundle/freeRelease",
        ] {
            assert!(check("build", inside), "{inside}");
        }
        assert!(check("target", "release/bundle/nsis"));
        assert!(check("target", "aarch64-pc-windows-msvc/release/bundle"));
        for inside in [
            "outputs",
            "outputs/apk",
            "outputs/apk/debug",
            "release/bundle",
        ] {
            assert!(!check("build", inside), "{inside}");
        }
        for inside in [
            "release",
            "debug/bundle",
            "release/build",
            "outputs/mapping",
        ] {
            assert!(!check("target", inside), "{inside}");
        }
    }

    #[test]
    fn a_python_environment_also_needs_the_file_python_wrote() {
        assert!(check(".venv", "pyproject.toml", "pyvenv.cfg"));
        assert!(!check(".venv", "pyproject.toml", ""));
        assert!(!check(".venv", "", "pyvenv.cfg"));
    }
}
