//! What the work on a branch was about, in the words of its commits.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Answer, Repo};

/// Enough to see what somebody worked on.
const COMMITS: &str = "--max-count=15";
const FILES: usize = 30;
/// Characters of one commit message.
const MESSAGE: usize = 300;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    /// `None` when the main branch is not clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_is_in_main_branch: Option<bool>,
    /// The newest first. Only those that are not in the main branch yet, if there are any.
    pub commits: Vec<String>,
    /// What these commits changed.
    pub changed_files: Vec<String>,
}

impl Repo<'_> {
    /// About the branch or commit that is checked out.
    pub fn story(&self) -> Answer<Story> {
        let main = self.main_holders()?;
        let mut range = vec!["HEAD"];
        if !main.is_empty() {
            range.push("--not");
            range.extend(main.iter().map(String::as_str));
        }
        let commits = self.messages(COMMITS, &range)?;
        if commits.is_empty() {
            return Ok(Story {
                work_is_in_main_branch: Some(true),
                commits: self.messages("--max-count=1", &["HEAD"])?,
                changed_files: Vec::new(),
            });
        }
        let files = [COMMITS, "--format=", "--name-only", "--no-renames"];
        let files: BTreeSet<_> = self.log(&files, &range)?.into_iter().collect();
        Ok(Story {
            work_is_in_main_branch: (!main.is_empty()).then_some(false),
            commits,
            changed_files: files.into_iter().take(FILES).collect(),
        })
    }

    /// What the last commit of a branch says.
    pub fn last_commit(&self, branch: &str) -> Answer<Option<String>> {
        // With its full name. A repository from somebody else can have a branch that is called
        // like an option of Git, and one of those overwrites a file.
        let branch = format!("refs/heads/{branch}");
        let messages = self.messages("--max-count=1", &[&branch])?;
        Ok(messages.into_iter().next())
    }

    fn messages(&self, most: &str, range: &[&str]) -> Answer<Vec<String>> {
        let messages = self.log(&[most, "--format=%s"], range)?;
        let short = |message: String| message.chars().take(MESSAGE).collect();
        Ok(messages.into_iter().map(short).collect())
    }

    fn log(&self, options: &[&str], range: &[&str]) -> Answer<Vec<String>> {
        let fixed = [
            "log",
            // Checking a signature would start another program.
            "--no-show-signature",
            // A setting can choose another one.
            "--encoding=UTF-8",
            // Otherwise Git writes "\303\244" for a letter that is not English.
            "-z",
        ];
        let text = self.ask(&[&fixed, options, range, &["--"]].concat())?;
        let parts = text.split(['\0', '\n']).filter(|part| !part.is_empty());
        Ok(parts.map(str::to_owned).collect())
    }
}
