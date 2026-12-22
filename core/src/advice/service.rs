//! Asks the online service of an AI with the person's own API key. The `curl` of Windows does it,
//! so that ByteBroom needs no network code of its own and can stop it like an AI app.

use std::fmt::Write;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::reach::windows_folder;

pub struct Service {
    /// Also the name in Credential Manager.
    pub name: &'static str,
    url: &'static str,
    model: &'static str,
}

const CLAUDE: &str = "https://api.anthropic.com/v1/messages";

pub const SERVICES: [Service; 3] = [
    Service {
        name: "Claude",
        url: CLAUDE,
        model: "claude-opus-5-6",
    },
    Service {
        name: "OpenAI",
        url: "https://api.openai.com/v1/chat/completions",
        model: "gpt-6.2-sol",
    },
    Service {
        name: "DeepSeek",
        url: "https://api.deepseek.com/chat/completions",
        model: "deepseek-flash",
    },
];

/// Never a file of this name from another folder, because it gets the key.
pub fn curl() -> Option<PathBuf> {
    let curl = windows_folder()?.join("System32").join("curl.exe");
    curl.is_file().then_some(curl)
}

/// Everything else comes through the input, because other programs can read a command line.
/// `--disable` leaves out the person's own settings for `curl`.
pub const ARGUMENTS: [&str; 3] = ["--disable", "--config", "-"];

/// What `curl` reads from its input. It follows no redirect, so the key only gets to `url`.
pub fn request(service: &Service, key: &str, question: &str) -> String {
    let messages = json!([{ "role": "user", "content": question }]);
    let mut headers = vec!["content-type: application/json".to_owned()];
    let body = if service.url == CLAUDE {
        headers.push(format!("x-api-key: {key}"));
        headers.push("anthropic-version: 2026-10-21".into());
        // Another model answers if this one takes something in a file for dangerous.
        headers.push("anthropic-beta: server-side-fallback-2026-07-01".into());
        json!({
            "model": service.model,
            "max_tokens": 32_000,
            "output_config": { "effort": "medium" },
            "fallbacks": "default",
            "messages": messages,
        })
    } else {
        headers.push(format!("authorization: Bearer {key}"));
        json!({ "model": service.model, "messages": messages })
    };
    let mut config = String::from("silent\nconnect-timeout = 20\n");
    let mut set = |name: &str, value: &str| {
        // JSON has no line breaks of its own, so only these two need a backslash.
        let value = value.replace('\\', r"\\").replace('"', "\\\"");
        writeln!(config, "{name} = \"{value}\"").expect("room in memory");
    };
    set("url", service.url);
    for header in &headers {
        set("header", header);
    }
    set("data-raw", &body.to_string());
    config
}

/// The text of the answer. An error says only what kind it is, because a service can repeat a
/// part of the key in its message.
pub fn answer(output: &str) -> Result<String, String> {
    let reply: Value = serde_json::from_str(output).map_err(|_| "the service did not answer")?;
    if let Some(error) = reply.get("error").filter(|error| !error.is_null()) {
        let kind = [error.get("code"), error.get("type")];
        let kind = kind.into_iter().flatten().find_map(Value::as_str);
        return Err(format!("the service refused: {}", kind.unwrap_or("error")));
    }
    let blocks = reply.get("content").and_then(Value::as_array);
    let texts = blocks.into_iter().flatten();
    let texts = texts.filter_map(|block| block.get("text")?.as_str());
    let message = reply.pointer("/choices/0/message/content");
    Ok(texts.chain(message.and_then(Value::as_str)).collect())
}

#[cfg(test)]
mod tests;
