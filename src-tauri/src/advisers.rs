//! Lets one AI at a time look at what a person chose.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use bytebroom_core::advice::{self, Adviser, Review};
use bytebroom_core::model::Item;

#[derive(Default)]
pub struct Advisers {
    /// Stops the last question. Each question has its own, so a new one cannot wake an old one.
    stop: Mutex<Arc<AtomicBool>>,
}

impl Advisers {
    /// `stop` comes from `begin`.
    pub fn ask(
        stop: &AtomicBool,
        adviser: Adviser,
        items: &[Item],
        full: bool,
        language: &str,
        folder: &Path,
    ) -> Result<Review, String> {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        advice::ask(adviser, items, full, language, folder, stop)
    }

    pub fn stop(&self) {
        self.stop.lock().unwrap().store(true, SeqCst);
    }

    /// Before the work starts, so that a stop right after it is not missed.
    pub fn begin(&self) -> Arc<AtomicBool> {
        let mut last = self.stop.lock().unwrap();
        last.store(true, SeqCst);
        *last = Arc::default();
        last.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_question_stops_the_one_before() {
        let advisers = Advisers::default();
        let first = advisers.begin();
        let second = advisers.begin();
        assert!(first.load(SeqCst) && !second.load(SeqCst));
        advisers.stop();
        assert!(second.load(SeqCst));
    }
}
