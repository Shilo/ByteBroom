//! Remembers the last look at the programs that AI apps left running.

use std::sync::Mutex;

use bytebroom_core::programs::Look;
use bytebroom_core::programs::shown::{Shown, Stopped};

#[derive(Default)]
pub struct Programs {
    /// Held during a look and while programs are stopped, so only one of them happens at a time.
    last: Mutex<Option<Look>>,
}

impl Programs {
    pub fn look(&self) -> Result<Shown, String> {
        let mut last = self.last.lock().unwrap();
        *last = None;
        let look = source::look()?;
        let shown = look.shown();
        *last = Some(look);
        Ok(shown)
    }

    /// `ids` are numbers of the last look. The window cannot name a program.
    pub fn stop(&self, ids: &[u32]) -> Result<Vec<Stopped>, String> {
        let last = self.last.lock().unwrap();
        source::stop(last.as_ref().ok_or("nothing was looked at")?, ids)
    }
}

const NO_ANSWER: &str = "Windows did not say what is running";

/// The whole PC.
#[cfg(not(debug_assertions))]
mod source {
    use bytebroom_core::ai_apps::Places;
    use bytebroom_core::programs::reach::Reach;
    use bytebroom_core::programs::shown::Stopped;
    use bytebroom_core::programs::{self, Look};

    pub fn look() -> Result<Look, String> {
        programs::look(&Places::of_this_user(), None).ok_or(super::NO_ANSWER.into())
    }

    pub fn stop(look: &Look, ids: &[u32]) -> Result<Vec<Stopped>, String> {
        Ok(look.stop(ids, &Places::of_this_user(), &Reach::WholePc))
    }
}

/// While developing, only what `core/examples/leftovers.rs` started for the folder in
/// `BYTEBROOM_ONLY` is shown and stopped. Without the folder a look sees the whole PC and nothing
/// can be stopped.
#[cfg(debug_assertions)]
mod source {
    use std::path::Path;

    use bytebroom_core::ai_apps::Places;
    use bytebroom_core::programs::reach::{OnlyJob, Reach};
    use bytebroom_core::programs::shown::Stopped;
    use bytebroom_core::programs::{self, Look};

    use crate::desk::only;

    pub fn look() -> Result<Look, String> {
        let look = match only() {
            Some((folder, places)) => programs::look(&places, Some(&reach(&folder)?)),
            None => programs::look(&Places::of_this_user(), None),
        };
        look.ok_or(super::NO_ANSWER.into())
    }

    pub fn stop(look: &Look, ids: &[u32]) -> Result<Vec<Stopped>, String> {
        let (folder, places) = only().ok_or("a development build stops only BYTEBROOM_ONLY")?;
        Ok(look.stop(ids, &places, &reach(&folder)?))
    }

    /// Opened again each time, because the programs run on as long as somebody holds it.
    fn reach(folder: &Path) -> Result<Reach, String> {
        let job = OnlyJob::open(folder);
        let job = job.map_err(|error| format!("the example \"leftovers\" does not run: {error}"));
        Ok(Reach::Only(job?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_nothing_before_a_look() {
        assert!(Programs::default().stop(&[0]).is_err());
    }
}
