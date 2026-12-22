//! Finds what may be a password or a key, so that it is never sent anywhere. It rather leaves out
//! a harmless file: the AI then only knows its name.

use std::sync::LazyLock;

use regex::Regex;

const NAMES: [&str; 20] = [
    "secret",
    "credential",
    "password",
    "passwd",
    "passwort",
    "kennwort",
    "contraseñ",
    "senha",
    "token",
    "cookie",
    "keystore",
    "wallet",
    "id_rsa",
    "id_ecdsa",
    "id_ed25519",
    "service-account",
    "storagestate",
    "storage-state",
    "recovery-code",
    "backup-code",
];
/// The second half is what a browser keeps about a person.
const FILES: [&str; 14] = [
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".pgpass",
    ".htpasswd",
    "auth.json",
    "login data",
    "web data",
    "local state",
    "preferences",
    "secure preferences",
    "bookmarks",
    "history",
];
const FOLDERS: [&str; 7] = [
    ".ssh", ".aws", ".azure", ".gnupg", ".kube", ".docker", ".auth",
];
const ENDS: [&str; 11] = [
    ".pem", ".key", ".pfx", ".p12", ".jks", ".kdbx", ".ppk", ".asc", ".gpg", ".ovpn", ".har",
];

struct Patterns {
    /// What a setting, a note, or a page calls a secret, in the languages of ByteBroom.
    word: Regex,
    /// Those that a person makes up, so it can be a plain word.
    made_up: Regex,
    /// Those that mean something else most of the time.
    vague: Regex,
    /// Between such a word and its value: the rest of the name, what closes it, and its type.
    sets: Regex,
    /// A single word on the next line, as in YAML and in notes.
    below: Regex,
    /// "--password x"
    option: Regex,
    /// Only says where the real one is, such as `$NAME` or `%NAME%`.
    elsewhere: Regex,
    /// Words that are no value.
    plain: Regex,
    /// Looks like "hunter22", but is a common word, a commit, or a name with a number.
    ordinary: Regex,
    /// Commands and addresses that hold one without a name for it.
    holds: Regex,
    /// What the keys of well-known services start with.
    key: Regex,
    long_hex: Regex,
}

static PATTERNS: LazyLock<Patterns> = LazyLock::new(|| {
    // In verbose mode, so spaces in a pattern only count with a backslash.
    let new = |pattern: &str| Regex::new(&format!("(?x){pattern}")).expect("a good pattern");
    Patterns {
        word: new(r"(?i)
            pass(?:word|wd|phrase|code|wort) | \bpass\b | _pass\b | pwd | \bpw\b
            | secret | credential | cookie | authorization | bearer | \blogin\b | \bpin\b
            | (?:api|access|private|encryption|signing|auth|account|master|session|shared)[\ _-]?key
            | connection[\ _-]?string | tokeni | tokens | token
            | (?:recovery|backup)\ codes? | (?:seed|recovery)\ phrase | mnemonic
            | kennwort | geheimnis | zugangsdaten | contraseña | \bclave\b | mot\ de\ passe | \bmdp\b
            | senha | \bsandi\b | parola | şifre
            | パスワード | 暗証番号 | 비밀번호 | 암호 | 密码 | 密碼 | 口令"),
        made_up: new(
            r"(?i)^(?: _?pass.* | pwd | pw | kennwort | contraseña | clave | mot.* | mdp
            | senha | sandi | parola | şifre | .*phrase | mnemonic | [^\x00-\x7f]+ )$",
        ),
        vague: new(r"(?i)^(?: login | pin | cookie )$"),
        sets: new(r#"^[\w-]* ["'`*_\])\ \t]*
            (?: : \s* &? (?:str|string|String|any|SecretString) \s* = | => | := | [:=：＝|>]+
            | (?:is|ist|es|est|é)\ | は | 是 | 为 )
            ["'`*_|>\ \t]*"#),
        below: new(r#"^[\w-]* ["'`*_\ \t]* [:：] ["'`*_|>\ \t-]* \r?\n
            [\ \t>*`"'-]* ([^\s:`"']{4,}) ["'`*]* [\ \t]* (?:\r?\n|$)"#),
        option: new(r#"^[\w-]*[\ \t]+["']?"#),
        elsewhere: new(
            r"(?i)^(?: \$\w+ | \$env:\w+ | \$[{(].* | %\w+% | \{\{.* | \{\w*\}
            | (?:process\.env|os\.environ|import\.meta|std::env|env::|secrets\.|vars\.).*
            | [*•.x_-]+ )$",
        ),
        plain: new(
            r"(?i)^(?: true | false | null | none | undefined | empty | missing
            | string | number | bool | boolean | text | hidden | object | bytes | option | type
            | required | optional | invalid | valid | wrong | correct | incorrect | expired | stored | saved
            | sent | hashed | encrypted | your | this | that | never | always | only | what | used | left
            | changed | checked | kept | read | from | with | then | when | here | there
            | input | function | async | await | self | return | const )$",
        ),
        ordinary: new(
            r"(?i)^(?: [a-z]+\d | \w*(?:sha|base|utf|int|float|win|arm|amd|ipv|oauth|bcrypt)\d+\w*
            | es20\d\d | \d+(?:px|rem|em|ms|kb|mb|gb|min|sec|days|hours) | [0-9a-f]{7,12} | [0-9a-f]{40} )$",
        ),
        holds: new(
            r#"(?im) PRIVATE\ KEY----- | \bbearer\ [\w.-]{16,} | \bsshpass\b | \bnet\ user\ \S+\ \S | -AsPlainText
            | \bcurl\b.*\s-u\s*['"]?[^\s:]*[a-z][^\s:]*:\S | \bmysql\w*\b.*\s-p\S
            | ^[\w.-]+:\d{4,5}:\S+:\S+:\S+$ | "auth"\s*:\s*" | :_auth\s*=
            | hooks\.slack\.com/services | discord(?:app)?\.com/api/webhooks | hooks\.zapier\.com/hooks
            | webhook\.office\.com | [?&]sig= | otpauth:// | \b\d{8,10}:[\w-]{35}\b"#,
        ),
        key: new(r"(?:^|[^A-Za-z0-9])
            (?: sk- | sk_live_ | sk_test_ | rk_live_ | rk_test_ | gh[pousr]_ | github_pat_ | glpat-
            | gsk_ | xai- | xox[a-z]- | xapp- | AKIA | ASIA | AIza | ya29\. | GOCSPX- | SG\. | npm_ | hf_
            | eyJ | whsec_ | lin_api_ | pypi- | tskey- | shp[a-z]{2}_ | do[a-z]_v1_ | dckr_pat_ | sbp_
            | figd_ | ntn_ | AGE-SECRET-KEY- )
            ([\w.-]{12,})"),
        long_hex: new(r"\b(?: (?:SK|key-|dapi)[0-9a-f]{32} | [0-9a-f]{64,} | [0-9A-F]{64,} )\b"),
    }
});

/// `path` can have slashes in both directions.
pub fn in_name(path: &str) -> bool {
    let path = path.to_lowercase().replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or(&path);
    let is_example = [".example", ".sample", ".template"]
        .iter()
        .any(|end| name.ends_with(end));
    // Not the kind that opens something.
    let plain = name.replace("tokeniz", "").replace("design-token", "");
    path.split('/').any(|part| FOLDERS.contains(&part))
        || name.starts_with(".env") && !is_example
        || name.ends_with(".env")
        || FILES.contains(&name)
        || NAMES.iter().any(|part| plain.contains(part))
        || ENDS.iter().any(|end| name.ends_with(end))
}

/// In the text of a file.
pub fn in_text(text: &str) -> bool {
    // Nobody sees these, but they would hide a word.
    let is_unseen = |c| {
        matches!(
            c,
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'
        )
    };
    let text = text.replace(is_unseen, "");
    let mut words = PATTERNS.word.find_iter(&text);
    in_line(&text)
        || PATTERNS.holds.is_match(&text)
        || words.any(|word| has_mixed_near(&text, word))
}

/// In a name or a commit message. A number after the word "password" means nothing there.
pub fn in_line(text: &str) -> bool {
    let is_key = |found: regex::Captures| {
        // "npm_config_registry" is none.
        let rest = &found[1];
        rest.contains(|c: char| c.is_ascii_digit()) || !rest.contains(['_', '-', '.'])
    };
    let starts = text.match_indices("://").map(|(at, _)| &text[at + 3..]);
    let mut long = text.split(|c: char| !(c.is_ascii_alphanumeric() || "+/".contains(c)));
    starts.into_iter().any(has_login)
        || PATTERNS.key.captures_iter(text).any(is_key)
        || PATTERNS.long_hex.is_match(text)
        || long
            .any(|word| is_random(&word.replace(['+', '/'], "")) || word.split('/').any(is_random))
        || PATTERNS
            .word
            .find_iter(text)
            .any(|word| has_value(text, word))
}

/// "https://name:password@server"
fn has_login(address: &str) -> bool {
    let is_end = |c: char| c.is_whitespace() || "\"'`<>".contains(c);
    let address = address.split(is_end).next().unwrap_or_default();
    address.split_once(':').is_some_and(|(user, rest)| {
        // As in "http://localhost:5173/@vite".
        let after_port = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let is_port = after_port.is_empty() || after_port.starts_with('/');
        !user.contains(['/', '@', '?']) && !is_port && rest.contains('@')
    })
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

/// "tokens" are what an AI counts, and "tokenizer" is what does it.
fn is_counted(word: regex::Match) -> bool {
    ["tokens", "tokeni"].contains(&word.as_str().to_lowercase().as_str())
}

/// `db_password = "hunter22"`, also in JSON, YAML, code, commands, and notes.
fn has_value(text: &str, word: regex::Match) -> bool {
    if is_counted(word) {
        return false;
    }
    let rest = &text[word.end()..];
    let line = rest.lines().next().unwrap_or_default();
    let before = text[..word.start()].split(char::is_whitespace).next_back();
    let option = PATTERNS.option.find(line);
    let option = option.filter(|_| before.is_some_and(|before| before.starts_with('-')));
    let below = PATTERNS.below.captures(rest);
    let below = below.is_some_and(|found| is_value(word.as_str(), &found[1], "", false, true));
    below
        || option
            .or_else(|| PATTERNS.sets.find(line))
            .is_some_and(|start| {
                let is_quote = |c: char| "\"'`".contains(c);
                let is_quoted = start.as_str().ends_with(is_quote);
                // As in a file with settings. In code there is mostly a space.
                let is_close = !start
                    .as_str()
                    .trim_end_matches(is_quote)
                    .ends_with([' ', '\t']);
                let value = &line[start.end()..];
                let is_end = |c: char| {
                    is_quote(c) || !is_quoted && (c.is_whitespace() || ",;<|".contains(c))
                };
                let end = value.char_indices().skip(1).find(|(_, c)| is_end(*c));
                let end = end.map_or(value.len(), |(at, _)| at);
                is_value(
                    word.as_str(),
                    &value[..end],
                    &value[end..],
                    is_quoted,
                    is_close,
                )
            })
}

/// `after` is what follows on the same line.
fn is_value(word: &str, value: &str, after: &str, is_quoted: bool, is_close: bool) -> bool {
    let start = value.trim_end_matches(['.', ')', ']', '}', '*', '_', '?', '!']);
    // "<your password>"
    let is_blank = value.starts_with('<') && [value, after].iter().any(|part| part.contains('>'));
    if start.chars().count() < 4
        || is_blank
        || PATTERNS.elsewhere.is_match(value)
        || PATTERNS.plain.is_match(start)
    {
        return false;
    }
    let has_digit = start.contains(|c: char| c.is_ascii_digit());
    if has_digit {
        // A count, unless a person made it up.
        let is_number = start
            .chars()
            .all(|c| c.is_ascii_digit() || "._,".contains(c));
        return !(is_number && word.to_lowercase() == "token")
            && (is_quoted || !is_code(value, after));
    }
    // A sentence, or the name of something, as in `password: userPassword`.
    let is_text = is_quoted && start.contains(char::is_whitespace);
    let is_name = !is_close && start.to_lowercase().contains(&word.to_lowercase());
    let is_path = !is_quoted && !is_close && start.contains('.');
    // A machine makes long ones.
    let is_short = !is_quoted && !is_close && start.len() < 16 && !PATTERNS.made_up.is_match(word);
    let is_vague = PATTERNS.vague.is_match(word);
    !(is_text || is_name || is_path || is_short || is_vague)
        && (is_quoted || !is_code(value, after))
}

/// Such as `next()`, `sign(user, key)`, `[1, 2]`, or `&name`.
fn is_code(value: &str, after: &str) -> bool {
    let pairs = [('(', ')'), ('[', ']'), ('{', '}')];
    value.starts_with(['&', '(', '[', '{'])
        || pairs.iter().any(|(open, close)| {
            value.split_once(*open).is_some_and(|(_, inside)| {
                inside.is_empty() || inside.contains(*close) || after.contains(*close)
            })
        })
}

/// Something like "hunter22" close to the word, as in a table, a list, or a call.
fn has_mixed_near(text: &str, word: regex::Match) -> bool {
    let start = text.floor_char_boundary(word.start().saturating_sub(40));
    let end = text.ceil_char_boundary((word.end() + 80).min(text.len()));
    let mut parts = text[start..end].split(|c: char| !c.is_ascii_alphanumeric());
    !is_counted(word)
        && parts.any(|part| {
            part.len() >= 6
                && part.contains(|c: char| c.is_ascii_digit())
                && part.contains(|c: char| c.is_ascii_alphabetic())
                && !PATTERNS.ordinary.is_match(part)
        })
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
            "playwright/.auth/user.json",
            "checkout.har",
            "EBWebView/Default/Preferences",
        ] {
            assert!(in_name(name), "{name}");
        }
        for name in [
            "notes.md",
            ".env.example",
            "environment.ts",
            "keyboard.ts",
            "tokenizer.ts",
            "design-tokens.json",
        ] {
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
    fn finds_a_password_however_it_is_written() {
        for text in [
            // Notes, in the languages of ByteBroom.
            "**Password:** hunter22xy",
            "- **Password**: `hunter22xy`",
            "| Service | Password |\n|---|---|\n| shop | hunter22xy |",
            "The admin password is hunter22xy",
            "Password:\nhunter22xy",
            "Password:\ncorrecthorse",
            "Login: admin / hunter22xy",
            "Passwort: hunter22xy",
            "contraseña: hunter22xy",
            "mot de passe : hunter22xy",
            "senha: hunter22xy",
            "パスワード: hunter22xy",
            "비밀번호: hunter22xy",
            "password：hunter22xy",
            "Recovery codes:\n4f2a-91bc",
            "Seed phrase: legal winner thank year wave",
            // Settings.
            "DB_PASS=hunter22xy",
            "PASSWORD\t=\thunter22xy",
            "ENCRYPTION_KEY=hunter22xy",
            "password: |\n  hunter22xy",
            "<password>hunter22xy</password>",
            r#"<add key="Password" value="hunter22xy" />"#,
            "- name: DB_PASSWORD\n  value: hunter22xy",
            "machine example.com login me password hunter22xy",
            "db.example.com:5432:shop:me:hunter22xy",
            r#"{"auths":{"r.example.com":{"auth":"bWU6aHVudGVyMjI="}}}"#,
            // Code and commands.
            r#"os.environ["DB_PASSWORD"] = "correcthorse""#,
            r#"password: str = "correcthorse""#,
            "const pw = process.env.DB_PASSWORD || 'hunter22xy'",
            "await page.fill('#password', 'hunter22xy');",
            "mytool --user me --password correcthorse",
            "curl -u admin:correcthorse https://example.com",
            "mysql -uroot -pcorrecthorse shop",
            // Values that look like something else.
            "password: $unny-Day-1984",
            "PASSWORD=%4kf9-Lmq2",
            "PASSWORD=<4kf9-Lmq2",
            "PASSWORD=Tr(ub4dor-3",
            "PASSWORD=p&ssW0rd-91",
            "password: ab[cd98-xyz",
            "PASSWORD=zx9qw",
            r#"passphrase = "my dog Rex barks 1984""#,
            "pass\u{200b}word=hunter22xy",
            // Addresses.
            r#"{"site":"https://example.com","db":"postgres://me:hunter2@db/x"}"#,
            "postgres://me:ab/hunter2@example.com/x",
            "otpauth://totp/x?secret=JBSWY3DPEHPK3PXP",
        ] {
            assert!(in_text(&format!("first line\n{text}\nlast line")), "{text}");
        }
    }

    #[test]
    fn finds_the_keys_of_services() {
        // Put together here, so that no tool takes this file for a leak.
        let hex = "0a1b2c3d4e5f60718293a4b5c6d7e8f9";
        let mixed = "aB3dE5fG7hJ9kL2mN4pQ6rS8tUvW1xY0zA";
        for parts in [
            ["sk-proj-", mixed],
            ["GOCSPX-", mixed],
            ["shpat_", hex],
            ["dop_v1_", hex],
            ["dapi", hex],
            ["key-", hex],
            ["SK", hex],
            ["whsec_", mixed],
            [hex, hex],
            ["https://hooks.slack.com/", "services/T0/B0/x"],
            ["yAnz5TF+lXXJte14tji3zlM", "Nq+hd2rYUIgJBgB3fBmk="],
        ] {
            let key = parts.concat();
            assert!(in_line(&key) || in_text(&key), "{key}");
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
            "max_tokens=100000",
            "Total tokens: 152340",
            "token = response.data",
            "Open http://localhost:5173/@vite/client",
            "npm_config_registry",
            r#""login": "Anmelden""#,
            r#""password": "Password is required""#,
            "PASSWORD=${{ secrets.PASSWORD }}",
            "password: <your password>",
            "password=********",
        ] {
            assert!(!in_text(text), "{text}");
        }
        // Names of branches often end like this.
        assert!(!in_line("claude/password-reset-x7f9k2"));
    }
}
