//! What the work on a branch was about, in the words of its commits.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Answer, Repo};

/// Enough to see what somebody worked on.
const COMMITS: &str = "--max-count=15";
const FILES: usize = 30;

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
        let commits = self.log(&[&[COMMITS, "--format=%s"], &range[..]].concat())?;
        if commits.is_empty() {
            return Ok(Story {
                work_is_in_main_branch: Some(true),
                commits: self.last_commit("HEAD")?.into_iter().collect(),
                changed_files: Vec::new(),
            });
        }
        let files = [COMMITS, "--format=", "--name-only", "--no-renames"];
        let files = self.log(&[&files, &range[..]].concat())?;
        let files: BTreeSet<_> = files.into_iter().collect();
        Ok(Story {
            work_is_in_main_branch: (!main.is_empty()).then_some(false),
            commits,
            changed_files: files.into_iter().take(FILES).collect(),
        })
    }

    /// What the last commit of a branch says.
    pub fn last_commit(&self, branch: &str) -> Answer<Option<String>> {
        let lines = self.log(&["--max-count=1", "--format=%s", branch])?;
        Ok(lines.into_iter().next())
    }

    fn log(&self, args: &[&str]) -> Answer<Vec<String>> {
        // Checking a signature would start another program.
        let text = self.ask(&[&["log", "--no-show-signature"], args, &["--"]].concat())?;
        let lines = text.lines().filter(|line| !line.is_empty());
        Ok(lines.map(str::to_owned).collect())
    }
}
