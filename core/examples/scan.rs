//! Prints what a scan finds as JSON. Reads only.
//!
//! `cargo run --release --example scan -- [--items] [folders...]`
//! Without folders it scans all fixed drives. `--items` prints every item and where the space went, with
//! folder names.
//! With folders, the AI apps' own folders are not looked at.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

use bytebroom_core::ai_apps::Places;
use bytebroom_core::model::Event;
use bytebroom_core::recycle::held::Bins;
use bytebroom_core::scan;
use bytebroom_core::walk::drives;
use serde_json::{Value, json};

#[derive(Default)]
struct Totals {
    /// Bytes and items for each kind, and in it for "cleanable" and each reason to stay.
    kinds: BTreeMap<String, BTreeMap<String, (u64, u64)>>,
    /// Seconds until something happened.
    seconds: BTreeMap<String, f64>,
    folders: u64,
    items: Vec<Value>,
    space: Value,
    summary: Value,
}

fn main() {
    let (flags, folders): (Vec<_>, Vec<_>) =
        std::env::args().skip(1).partition(|arg| arg == "--items");
    let start = Instant::now();
    let totals = Mutex::new(Totals::default());
    let report = |event| add(&mut totals.lock().unwrap(), event, start);

    if folders.is_empty() {
        scan::run(&report);
    } else {
        let folders: Vec<_> = folders.into_iter().map(Into::into).collect();
        let nowhere = std::env::temp_dir().join("bytebroom-no-such-folder");
        let places = Places {
            home: nowhere.clone(),
            temp: nowhere,
            downloads: None,
            bins: Bins::default(),
            ..Places::default()
        };
        scan::run_in(&folders, &places, &report);
    }

    let totals = totals.into_inner().unwrap();
    let mut result = json!({
        "kinds": totals.kinds.iter().map(|(kind, groups)| {
            let groups = groups.iter().map(|(name, (bytes, items))| {
                (name.clone(), json!({ "bytes": bytes, "items": items }))
            });
            (kind.clone(), groups.collect())
        }).collect::<serde_json::Map<String, Value>>(),
        "seconds": totals.seconds,
        "folders": totals.folders,
        "drives": drives::free_space(),
        "unreadableFolders": totals.summary["unreadable"].as_array().map(Vec::len),
    });
    if !flags.is_empty() {
        result["items"] = totals.items.into();
        result["space"] = totals.space;
        result["unreadable"] = totals.summary["unreadable"].clone();
    }
    println!("{result:#}");
}

fn add(totals: &mut Totals, event: Event, start: Instant) {
    let now = (start.elapsed().as_secs_f64() * 100.0).round() / 100.0;
    match event {
        Event::Progress { folders } => {
            totals.folders = folders;
            totals.seconds.insert("foldersRead".into(), now);
        }
        Event::Checking { total, .. } => {
            totals.seconds.insert(format!("checked {total}"), now);
        }
        Event::Space { space } => totals.space = json!(space),
        Event::Items { items } => {
            for item in items {
                let bytes = item.bytes;
                let item = json!(item);
                let kind = item["kind"].as_str().unwrap_or_default().to_owned();
                let group = item["keep"].as_str().unwrap_or("cleanable").to_owned();
                totals.seconds.entry(format!("first {kind}")).or_insert(now);
                totals.seconds.insert(format!("last {kind}"), now);
                let sum = totals
                    .kinds
                    .entry(kind)
                    .or_default()
                    .entry(group)
                    .or_default();
                sum.0 += bytes;
                sum.1 += 1;
                totals.items.push(item);
            }
        }
        Event::Done { summary } => {
            totals.summary = json!(summary);
            totals.seconds.insert("done".into(), now);
        }
    }
}
