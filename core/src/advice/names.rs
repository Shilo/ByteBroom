//! Takes out of names and texts what an AI does not need to know: who the person is.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::Path;

use regex::{Captures, Regex};

use super::secrets;

pub struct Names {
    person: String,
    /// "C:\Users\sam", also as Claude Code writes it in the name of a folder: "C--Users-sam".
    home: Option<Regex>,
}

impl Names {
    pub fn find() -> Names {
        let home = std::env::var_os("USERPROFILE").unwrap_or_default();
        let person = Path::new(&home).file_name().unwrap_or(OsStr::new(""));
        Names::of(&person.to_string_lossy())
    }

    pub fn of(person: &str) -> Names {
        let letter = |c: char| match c {
            c if c.is_ascii_alphanumeric() => c.to_string(),
            // Claude Code writes a dash for every other one.
            c if c.is_ascii() => format!("(?:{}|-)", regex::escape(&c.to_string())),
            c => format!("(?:{c}|-)"),
        };
        let name: String = person.chars().map(letter).collect();
        let home = format!(r"(?i)((?:users|home)(?:[\\/]+|-)){name}($|[^\p{{L}}\p{{N}}])");
        Names {
            person: person.into(),
            home: (!person.is_empty()).then(|| Regex::new(&home).expect("a good pattern")),
        }
    }

    /// Of an item, a file, or a commit. The name of the home folder is the name of the person.
    pub fn name(&self, name: &str) -> String {
        if secrets::in_line(name) {
            "(left out)".into()
        } else if name.to_lowercase() == self.person.to_lowercase() {
            "home folder".into()
        } else {
            self.text(name).into_owned()
        }
    }

    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        match &self.home {
            Some(home) => home.replace_all(text, |found: &Captures| {
                format!("{}me{}", &found[1], &found[2])
            }),
            None => text.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_learns_the_name_of_the_person() {
        let names = Names::of("Ada.Byron");
        for (name, sent) in [
            ("ada.byron", "home folder"),
            ("C--Users-ada-byron-code-boat", "C--Users-me-code-boat"),
            ("ada.byron-boat", "ada.byron-boat"),
        ] {
            assert_eq!(names.name(name), sent);
        }
        for (text, sent) in [
            (r"see C:\Users\Ada.Byron\code", r"see C:\Users\me\code"),
            (r#""C:\\Users\\ada.byron""#, r#""C:\\Users\\me""#),
            (
                "/c/Users/ada.byron/x and /c/Users/ada.byron",
                "/c/Users/me/x and /c/Users/me",
            ),
            (r"C:\Users\ada.byronic", r"C:\Users\ada.byronic"),
        ] {
            assert_eq!(names.text(text), sent);
        }
        assert_eq!(Names::of("").name("boat"), "boat");
    }

    #[test]
    fn a_key_in_a_name_is_left_out() {
        let key = ["gh", "p_", "aB3dE5fG7hJ9kL2mN4pQ6rS8tU"].concat();
        assert_eq!(Names::of("ada").name(&format!("fix/{key}")), "(left out)");
    }
}
