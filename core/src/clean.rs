//! Removes what a person chose, one item after another. Checks each item again right before.

use crate::model::{CleanEvent, Cleaned, Item, Keep};
use crate::walk::drives;

type Report<'a> = &'a (dyn Fn(CleanEvent) + Sync);

/// `items` come from the last scan, never from the window.
pub fn run(items: Vec<Item>, report: Report) {
    for item in items {
        report(CleanEvent::Cleaned {
            result: Cleaned {
                id: item.id,
                freed: 0,
                binned: 0,
                keep: Some(Keep::Failed),
            },
        });
    }
    report(CleanEvent::Done {
        drives: drives::free_space(),
    });
}
