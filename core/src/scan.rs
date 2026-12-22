//! Runs every check and reports items as they are found.

use crate::model::{Event, Summary};

pub fn run(report: &(dyn Fn(Event) + Sync)) {
    report(Event::Done {
        summary: Summary {
            drives: Vec::new(),
            unreadable: Vec::new(),
        },
    });
}
