//! Finds what may be a password or a key, so that it is never sent anywhere. It rather leaves out
//! a harmless file: the AI then only knows its name.

const NAMES: [&str; 12] = [
    "secret",
    "credential",
    "password",
    "passwd",
    "token",
    "cookie",
    "keystore",
    "wallet",
    "id_rsa",
    "id_ecdsa",
    "id_ed25519",
    "service-account",
];
const FILES: [&str; 7] = [
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    "auth.json",
    "login data",
    ".htpasswd",
];
const FOLDERS: [&str; 5] = [".ssh", ".aws", ".azure", ".gnupg", ".kube"];
const ENDS: [&str; 10] = [
    ".pem", ".key", ".pfx", ".p12", ".jks", ".kdbx", ".ppk", ".asc", ".gpg", ".ovpn",
];
/// What the keys of well-known services start with.
const KEYS: [&str; 19] = [
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "ASIA",
    "AIza",
    "ya29.",
    "npm_",
    "hf_",
    "eyJ",
];
/// Words in the name of a setting that holds one.
const SETTINGS: [&str; 15] = [
    "password",
    "passwd",
    "passphrase",
    "pwd",
    "secret",
    "token",
    "api_key",
    "api-key",
    "apikey",
    "access_key",
    "accesskey",
    "private_key",
    "connectionstring",
    "connection_string",
    "credential",
];

/// `path` can have slashes in both directions.
pub fn in_name(path: &str) -> bool {
    let path = path.to_lowercase().replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or(&path);
    let is_example = [".example", ".sample", ".template"]
        .iter()
        .any(|end| name.ends_with(end));
    path.split('/').any(|part| FOLDERS.contains(&part))
        || name.starts_with(".env") && !is_example
        || name.ends_with(".env")
        || FILES.contains(&name)
        || NAMES.iter().any(|part| name.contains(part))
        || ENDS.iter().any(|end| name.ends_with(end))
}

pub fn in_text(text: &str) -> bool {
    text.contains("PRIVATE KEY-----")
        || text.split_whitespace().any(has_login)
        || words(text).any(is_key)
        || text.lines().any(|line| is_setting(&line.to_lowercase()))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c)))
}

/// "https://name:password@server"
fn has_login(word: &str) -> bool {
    word.split_once("://").is_some_and(|(_, rest)| {
        let server = rest.split('/').next().unwrap_or(rest);
        server
            .rsplit_once('@')
            .is_some_and(|(login, _)| login.contains(':'))
    })
}

fn is_key(word: &str) -> bool {
    let is_known = KEYS.iter().any(|start| {
        word.strip_prefix(start)
            .is_some_and(|rest| rest.len() >= 12)
    });
    is_known || word.split(['.', '-', '_']).any(is_random)
}

/// Long, with all sorts of characters in no order. Names in code change them only between words.
fn is_random(word: &str) -> bool {
    let sort = |c: u8| (c.is_ascii_digit(), c.is_ascii_uppercase());
    let word = word.as_bytes();
    let changes = word
        .windows(2)
        .filter(|pair| sort(pair[0]) != sort(pair[1]));
    word.len() >= 24
        && word.iter().any(u8::is_ascii_digit)
        && word.iter().any(u8::is_ascii_uppercase)
        && word.iter().any(u8::is_ascii_lowercase)
        && changes.count() * 5 >= word.len() * 2
}

/// `line` is in lower case. "db_password = hunter22", also in JSON, YAML, and code.
fn is_setting(line: &str) -> bool {
    let after = |word: &str| -> Vec<&str> {
        let ends = line.match_indices(word).map(|(at, _)| at + word.len());
        ends.map(|end| &line[end..]).collect()
    };
    let bearer = after("bearer ").into_iter().any(|rest| {
        let key = rest.split_whitespace().next().unwrap_or_default();
        key.len() >= 16
    });
    bearer
        || SETTINGS
            .iter()
            .flat_map(|word| after(word))
            .any(has_real_value)
}

/// `rest` follows the name of a setting.
fn has_real_value(rest: &str) -> bool {
    let is_quote = |c: char| "\"'`".contains(c);
    let rest = rest.trim_start_matches(|c: char| c.is_alphanumeric() || "_-".contains(c));
    let rest = rest.trim_start_matches(|c: char| is_quote(c) || c == ' ');
    let Some(value) = rest.strip_prefix([':', '=']) else {
        return false;
    };
    // As in a file with settings. In code there is mostly a space.
    let is_close = !value.starts_with(' ');
    let value = value.trim_start_matches([':', '=', '>', ' ', '\t']);
    let is_quoted = value.starts_with(is_quote);
    let value = value.trim_start_matches(is_quote);
    let value = value
        .split(|c: char| is_quote(c) || c.is_whitespace() || ",;".contains(c))
        .next()
        .unwrap_or_default()
        .trim_end_matches('.');
    // `$NAME` and `%NAME%` only say where the real one is.
    if value.len() < 6 || value.starts_with(['$', '%', '<']) {
        return false;
    }
    // Without quotes it can also be code, such as `token = next()` or `password: string`.
    let is_part = value.contains('.') && !value.contains(|c: char| c.is_ascii_digit());
    let is_code = value.contains(['(', '[', '{', '<', '&'])
        || is_part && !is_close
        || ["string", "number", "boolean", "option", "undefined"].contains(&value);
    is_quoted || !is_code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_files_that_hold_secrets_by_their_name() {
        for name in [
            ".env",
            "apps/web/.env.production",
            "prod.env",
            r"keys\server.PEM",
            "id_rsa",
            "Client_Secret.json",
            "home/.aws/config",
            ".npmrc",
            "auth.json",
            "cookies.sqlite",
        ] {
            assert!(in_name(name), "{name}");
        }
        for name in ["notes.md", ".env.example", "environment.ts", "keyboard.ts"] {
            assert!(!in_name(name), "{name}");
        }
    }

    #[test]
    fn finds_secrets_in_text() {
        // Put together here, so that no tool takes this file for a leak.
        let random = ["aB3dE5fG7h", "J9kL2mN4pQ", "6rS8tU"].concat();
        let known = ["gh", "p_", "abcdefghijklmnop"].concat();
        for text in [
            "-----BEGIN RSA PRIVATE KEY-----",
            "PASSWORD=correcthorse",
            "PASSWORD=correct.horse",
            "Sign in with password: hunter22.",
            "db_password: hunter22",
            r#"{ "apiKey": "abcdef123456" }"#,
            r#"const clientSecret = "abcdef";"#,
            "Authorization: Bearer abcdefghijklmnop",
            "postgres://me:hunter2@localhost/db",
            "Server=x;Pwd=hunter22;",
            &random,
            &format!("use {known} here"),
        ] {
            assert!(in_text(&format!("first line\n{text}\nlast line")), "{text}");
        }
    }

    #[test]
    fn ordinary_text_and_code_is_no_secret() {
        for text in [
            "Remember to change the password page.",
            "const token = await getToken();",
            "password: string,",
            "password = process.env.DB_PASSWORD",
            "DB_PASSWORD=$PASSWORD",
            "token: Option<String>",
            "commit 2462134aa0f1c2d3e4f5061728394a5b6c7d8e9f",
            "JobObjectExtendedLimitInformationClass2",
            "https://example.com/a@b:c",
            "C:/Users/sam/Documents/Project42/ReadMe.md",
        ] {
            assert!(!in_text(text), "{text}");
        }
    }
}
