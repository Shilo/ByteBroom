//! Runs every check and reports items as they are found.

mod judge;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, SystemTime};

use crate::ai_apps::{self, Found, Places};
use crate::git::Git;
use crate::model::{Event, Item, Summary};
use crate::recycle::held;
use crate::walk::drives;
use crate::walk::tree::Tree;
use judge::Judge;

/// How many checkouts are judged at once. Each one keeps one Git busy.
const JUDGES: usize = 10;

type Report<'a> = &'a (dyn Fn(Event) + Sync);

pub fn run(report: Report) {
    run_in(&drives::fixed(), &Places::of_this_user(), report);
}

/// Scans only these folders, plus the AI app folders in `places`.
pub fn run_in(roots: &[PathBuf], places: &Places, report: Report) {
    scan(roots, places, SystemTime::now(), report);
}

fn scan(roots: &[PathBuf], places: &Places, now: SystemTime, report: Report) {
    // Compared with paths that Git and links give, so all have to be in the same form.
    let real = |path: &PathBuf| drives::real_path(path).unwrap_or_else(|| path.clone());
    let roots: Vec<_> = roots.iter().map(real).collect();
    let places = &Places {
        home: real(&places.home),
        temp: real(&places.temp),
        ..places.clone()
    };
    let unreadable = Mutex::new(BTreeSet::new());
    let skipped = |folders: Vec<PathBuf>| {
        let names = folders
            .iter()
            .map(|path| path.to_string_lossy().into_owned());
        unreadable.lock().unwrap().extend(names);
    };
    let add = |found: Found| {
        skipped(found.unreadable);
        report_items(report, found.items);
    };

    std::thread::scope(|scope| {
        scope.spawn(|| add(ai_apps::chats(places)));
        scope.spawn(|| add(held::found(&places.bins)));

        let tree = walk(&roots, report);
        for folder in &tree.folders {
            skipped(folder.unreadable().to_vec());
        }
        let git = Git::find();
        let judge = Judge::new(&tree, &git, places, now);
        let (next, done) = (AtomicUsize::new(0), AtomicU32::new(0));
        let total = judge.order.len() as u32;
        std::thread::scope(|scope| {
            for _ in 0..JUDGES {
                scope.spawn(|| {
                    while let Some(checkout) = judge.order.get(next.fetch_add(1, Relaxed)) {
                        add(judge.checkout(*checkout));
                        let done = done.fetch_add(1, Relaxed) + 1;
                        report(Event::Checking { done, total });
                    }
                });
            }
        });
        add(judge.outer_copies());

        let known = judge.known();
        scope.spawn({
            let known = known.clone();
            move || add(ai_apps::forgotten(places, &known))
        });
        scope.spawn({
            let known = known.clone();
            move || add(ai_apps::downloads(places, &known))
        });
        scope.spawn(move || add(ai_apps::temp(places, &known)));
    });

    report(Event::Done {
        summary: Summary {
            drives: drives::free_space(),
            unreadable: unreadable.into_inner().unwrap().into_iter().collect(),
        },
    });
}

/// Judges one checkout again, right before something in it is cleaned: its packages, and the
/// checkout itself if it is a copy. Links from other folders take a whole scan to find, so for
/// those the last scan has to do.
pub fn again(checkout: &Path, git: &Git, places: &Places) -> Vec<Item> {
    let tree = Tree::walk(&[checkout.to_path_buf()], &AtomicUsize::new(0));
    let judge = Judge::new(&tree, git, places, SystemTime::now());
    let mut items = judge.checkout(0).items;
    items.extend(judge.outer_copies().items);
    items
}

fn report_items(report: Report, items: Vec<Item>) {
    if !items.is_empty() {
        report(Event::Items {
            items: numbered(items),
        });
    }
}

pub(crate) fn numbered(mut items: Vec<Item>) -> Vec<Item> {
    // Goes on in the next scan, so a number from an old list never means another item.
    static NEXT: AtomicU32 = AtomicU32::new(0);
    for item in &mut items {
        item.id = NEXT.fetch_add(1, Relaxed);
    }
    items
}

/// Reads all folders and says a few times a second how many it has seen.
fn walk(roots: &[PathBuf], report: Report) -> Tree {
    let seen = AtomicUsize::new(0);
    let progress = || {
        report(Event::Progress {
            folders: seen.load(Relaxed) as u64,
        });
    };
    let (done, walking) = mpsc::channel::<()>();
    let tree = std::thread::scope(|scope| {
        scope.spawn(|| {
            let walking = walking;
            while walking.recv_timeout(Duration::from_millis(250)) == Err(RecvTimeoutError::Timeout)
            {
                progress();
            }
        });
        let tree = Tree::walk(roots, &seen);
        drop(done);
        tree
    });
    progress();
    tree
}
