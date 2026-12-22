//! Counts the programs that AI apps left running on this PC, and says why the others stay. Only
//! looks, and prints no names of projects.
//!
//! `cargo run --example programs`

use std::collections::BTreeMap;

use bytebroom_core::ai_apps::Places;
use bytebroom_core::programs;

fn main() {
    let look = programs::look(&Places::of_this_user(), None).expect("Windows does not answer");
    let shown = look.shown();
    let mut counts: BTreeMap<String, (u32, u64)> = BTreeMap::new();
    for row in &shown.rows {
        let verdict = row
            .stays
            .map_or("may stop".into(), |stays| format!("{stays:?}"));
        let count = counts
            .entry(format!("{:?}: {verdict}", row.what))
            .or_default();
        *count = (count.0 + row.count, count.1 + row.memory);
    }
    for (what, (count, memory)) in counts {
        println!("{what}: {count}, {} MB", memory >> 20);
    }
    for app in shown.apps {
        println!("{:?}: {} MB, {:?}", app.app, app.memory >> 20, app.most);
    }
}
