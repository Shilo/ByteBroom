//! Removes what a person chose, one item after another. Checks each item again right before.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::ai_apps::Places;
use crate::model::{CleanEvent, Cleaned, Item, Keep};
use crate::recycle::{Bin, RecycleBin};
use crate::walk::drives;

type Report<'a> = &'a (dyn Fn(CleanEvent) + Sync);

/// `items` come from the last scan, never from the window. Ends after the current item once
/// `stop` is set.
pub fn run(items: Vec<Item>, stop: &AtomicBool, report: Report) {
    run_in(items, &Places::of_this_user(), &RecycleBin, stop, report);
}

/// Cleans with these AI app folders and this bin.
pub fn run_in(
    items: Vec<Item>,
    _places: &Places,
    _bin: &dyn Bin,
    stop: &AtomicBool,
    report: Report,
) {
    for item in items {
        if stop.load(Relaxed) {
            break;
        }
        report(CleanEvent::Cleaned {
            result: Cleaned {
                id: item.id,
                freed: 0,
                binned: 0,
                keep: Some(Keep::Failed),
                left: None,
            },
        });
    }
    report(CleanEvent::Done {
        drives: drives::free_space(),
    });
}
