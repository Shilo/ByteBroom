//! The only commands that change a repository. They run in its shared folder, never in a checkout,
//! and never with force.

use std::path::Path;

use super::{Answer, Repo, Setting};

impl Repo<'_> {
    /// Forgets one copy whose folder is already gone. Git refuses if the copy is locked.
    pub fn forget_copy(&self, copy: &Path) -> Answer<()> {
        self.change(&["worktree", "remove", "--", &copy.to_string_lossy()])
    }

    /// Git refuses if the branch is used, or has commits that would be lost.
    pub fn delete_branch(&self, name: &str) -> Answer<()> {
        self.change(&["branch", "-d", "--", name])
    }

    /// The commit that is checked out. For one copy, open Git's own folder for that copy: it
    /// still answers while the copy has another name.
    pub fn commit(&self) -> Answer<String> {
        self.ask(&["--git-dir=.", "rev-parse", "--verify", "HEAD"])
    }

    fn change(&self, args: &[&str]) -> Answer<()> {
        let args = [&["--git-dir=."], args].concat();
        self.ask_with(&self.hooks_off()?, &args).map(drop)
    }

    /// Hooks can also be settings, and `core.hooksPath` does not switch those off.
    fn hooks_off(&self) -> Answer<Vec<Setting>> {
        let hooks = self.configured(r"^hook\..*\.")?;
        Ok(hooks
            .into_iter()
            .map(|hook| (format!("{hook}.enabled"), "false"))
            .collect())
    }
}
