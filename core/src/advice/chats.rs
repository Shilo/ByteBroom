//! Finds what somebody wrote with an AI app. It is private, so its text is never sent.

use std::sync::LazyLock;

use regex::Regex;

/// Folders of AI apps.
const FOLDERS: [&str; 16] = [
    ".claude",
    ".cline",
    ".codex",
    ".continue",
    ".copilot",
    ".cursor",
    ".gemini",
    ".kiro",
    ".opencode",
    ".playwright-mcp",
    ".roo",
    ".specstory",
    ".t3",
    ".windsurf",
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
    static SIDES: LazyLock<[Regex; 4]> = LazyLock::new(|| {
        let line =
            |names: &str| format!(r"(?mi)^[#>*_\s-]*(?:{names})\b(?:\ssaid)?[*_\s]*(?:[:：(]|$)");
        [
            r#"\b(?:role|sender|author)["']?\s*[:=]\s*["']?(?:user|human|assistant)\b"#.into(),
            // The marks of Claude Code for a question and an answer.
            r"(?ms)^\s*[>\u{276f}]\s.*^\s*\u{25cf}\s".into(),
            line(
                "user|human|you|me|prompt|benutzer|du|usuario|usuário|você|utilisateur|vous\
                |kullanıcı|pengguna|ユーザー|あなた|사용자|用户|你",
            ),
            line(
                "assistant|claude|codex|chatgpt|gemini|copilot|cursor|ai|response|assistent|asistente\
                |assistente|asistan|asisten|アシスタント|어시스턴트|助手",
            ),
        ]
        .map(|pattern: String| Regex::new(&pattern).expect("a good pattern"))
    });
    let [data, marks, person, ai] = &*SIDES;
    // The marks with which Claude Code starts itself and each answer.
    text.contains(['\u{23fa}', '\u{2590}'])
        || data.is_match(text)
        || marks.is_match(text)
        // The other side can have any name.
        || ai.find_iter(text).count() >= if person.is_match(text) { 1 } else { 2 }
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
            "> hello\n\n\u{25cf} hi",
            "You said:\nhello\nChatGPT said:\nhi",
            "- role: user\n  content: hello",
            "{'role': 'user', 'content': 'hello'}",
            r#"{"sender":"human","text":"hello"}"#,
            "**User**\n\nhello\n\n**Cursor**\n\nhi",
            "Benutzer: hallo\nAssistent: hallo",
            "Ada: hello\nClaude: hi\nAda: more\nClaude: sure",
        ] {
            assert!(in_text(text), "{text}");
        }
        for text in [
            "# Plan\nAsk the user first.",
            "User: sam",
            "Claude found a bug.",
            "\u{25cf} Suite failed to run",
        ] {
            assert!(!in_text(text), "{text}");
        }
    }
}
