//! Where Claude Code keeps chats: `~/.claude/projects/<working folder>/<session>.jsonl`.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use super::Found;

/// The working folder is in the first lines. Reading stops there.
const FIRST_BYTES: u64 = 256 * 1024;
const FIRST_LINES: usize = 30;

pub fn projects_root(home: &Path) -> PathBuf {
    home.join(".claude").join("projects")
}

/// The sessions with a transcript directly in this project folder.
pub fn sessions(found: &mut Found, project: &Path) -> Vec<String> {
    found
        .list(project)
        .iter()
        // A link could lead to any file on the PC.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_suffix(".jsonl")?;
            is_session(id).then(|| id.to_string())
        })
        .collect()
}

/// A UUID. Other `.jsonl` files belong to helper agents, not to a conversation.
pub fn is_session(name: &str) -> bool {
    name.len() == 36
        && name.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// The folder these chats worked in. The project folder's own name is not enough,
/// because Claude Code writes every special character as `-`.
pub fn working_folder(project: &Path, sessions: &[String]) -> Option<PathBuf> {
    let encoded = project.file_name()?.to_str()?;
    let file = File::open(project.join(format!("{}.jsonl", sessions.first()?))).ok()?;
    BufReader::new(file.take(FIRST_BYTES))
        .split(b'\n')
        .take(FIRST_LINES)
        .map_while(Result::ok)
        .filter_map(|line| cwd(&line))
        // A chat can move to another folder, and tools have a `cwd` too.
        .find(|cwd| encode(cwd).eq_ignore_ascii_case(encoded))
        .map(PathBuf::from)
}

/// Chat text cannot be mistaken for the field, because quotes inside text are escaped.
fn cwd(line: &[u8]) -> Option<String> {
    let line = String::from_utf8_lossy(line);
    let (_, value) = line.split_once(r#""cwd":""#)?;
    let (value, _) = value.split_once('"')?;
    Some(value.replace(r"\\", r"\"))
}

fn encode(path: &str) -> String {
    path.encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(byte) if byte.is_ascii_alphanumeric() => char::from(byte),
            _ => '-',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0a1b2c3d-0000-4000-8000-000000000001";

    #[test]
    fn reads_the_working_folder_and_ignores_others() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("C--my-code-app");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join(format!("{ID}.jsonl")),
            concat!(
                r#"{"text":"\"cwd\":\"C:\\nowhere\""}"#,
                "\n",
                r#"{"cwd":"C:\\elsewhere"}"#,
                "\n",
                r#"{"cwd":"C:\\my_code\\app"}"#
            ),
        )
        .unwrap();
        let folder = working_folder(&project, &[ID.to_string()]);
        assert_eq!(folder, Some(PathBuf::from(r"C:\my_code\app")));
    }

    #[test]
    fn a_folder_or_link_named_like_a_session_is_not_one() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join(format!("{ID}.jsonl"))).unwrap();
        // Needs developer mode or admin rights, so the folder above is the check that always runs.
        #[cfg(windows)]
        {
            let elsewhere = root.path().join("elsewhere");
            std::fs::write(&elsewhere, "x").unwrap();
            let link = root.path().join(format!("{}2.jsonl", &ID[..35]));
            let _ = std::os::windows::fs::symlink_file(elsewhere, link);
        }
        let root = super::super::real(root.path());
        assert!(sessions(&mut Found::default(), &root).is_empty());
    }

    #[test]
    fn knows_a_session_from_other_files() {
        assert!(is_session(ID));
        assert!(!is_session("agent-a160c6609ae5448e6"));
        assert!(!is_session("0a1b2c3d-0000-4000-8000-00000000000z"));
    }
}
