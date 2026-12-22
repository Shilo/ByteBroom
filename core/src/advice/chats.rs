//! Finds what somebody wrote with an AI app. It is private, so its text is never sent.

use std::sync::LazyLock;

use regex::Regex;

/// Folders of AI apps.
const FOLDERS: [&str; 9] = [
    ".claude",
    ".codex",
    ".cursor",
    ".gemini",
    ".opencode",
    ".specstory",
    ".t3",
    "chats",
    "transcripts",
];
const NAMES: [&str; 6] = [
    ".aider",
    "transcript",
    "conversation",
    "chat-history",
    "chat_history",
    "chat.history",
];

/// `is_scratch` is for folders in which Claude Code keeps files for a while.
pub fn in_name(path: &str, is_scratch: bool) -> bool {
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    // Answers of tools and of helpers, which are chats too.
    let own = |part| is_scratch && ["tasks", "tool-results"].contains(&part);
    name.ends_with(".jsonl")
        || NAMES.iter().any(|part| name.contains(part))
        || path
            .split('/')
            .any(|part| FOLDERS.contains(&part) || own(part))
}

/// Whether two sides talk in it, as in an exported chat.
pub fn in_text(text: &str) -> bool {
    static SIDES: LazyLock<[Regex; 3]> = LazyLock::new(|| {
        [
            r#""role"\s*:\s*"(?:user|assistant)""#,
            r"(?mi)^[#>*_\s]*(?:user|human|you|me|prompt)\b[*_\s]*(?:[:(]|$)",
            r"(?mi)^[#>*_\s]*(?:assistant|claude|codex|chatgpt|gemini|ai|response)\b[*_\s]*(?:[:(]|$)",
        ]
        .map(|pattern| Regex::new(pattern).expect("a good pattern"))
    });
    let [json, person, ai] = &*SIDES;
    // The marks with which Claude Code starts itself and each answer.
    text.contains(['\u{23fa}', '\u{2590}'])
        || json.is_match(text)
        || person.is_match(text) && ai.is_match(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_chats_by_their_name() {
        for name in [
            "a/session.jsonl",
            ".aider.chat.history.md",
            ".specstory/history/2026-12-01.md",
            ".claude/exports/plan.md",
            "Transcript.md",
        ] {
            assert!(in_name(name, false), "{name}");
        }
        assert!(in_name("1a/tool-results/x.txt", true));
        for name in ["notes.md", "src/chat.ts", "tasks/today.md"] {
            assert!(!in_name(name, false), "{name}");
        }
    }

    #[test]
    fn knows_chats_by_what_is_in_them() {
        for text in [
            "## User\nhello\n\n## Assistant\nhi",
            "**Human:** hello\n**Claude:** hi",
            r#"[{"role": "user", "content": "hello"}]"#,
            "> hello\n\u{23fa} hi",
        ] {
            assert!(in_text(text), "{text}");
        }
        for text in [
            "# Plan\nAsk the user first.",
            "User: sam",
            "Claude found a bug.",
        ] {
            assert!(!in_text(text), "{text}");
        }
    }
}
