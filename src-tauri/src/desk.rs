//! Remembers what the last scan found, and lets only one scan or cleanup run at a time.

use std::collections::HashMap;
#[cfg(debug_assertions)]
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, SystemTime};

#[cfg(debug_assertions)]
use bytebroom_core::ai_apps::Places;
use bytebroom_core::model::{CleanEvent, Event, Item, Kind};
#[cfg(debug_assertions)]
use bytebroom_core::recycle::held::Bins;

/// The rest of the drive is looked at only while scanning. After this time, a cleanup asks again what
/// the scan said about links between projects.
const FRESH: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
pub struct Desk {
    /// Held while a scan or a cleanup runs.
    working: Mutex<()>,
    last: Mutex<Option<Scanned>>,
    cleaning: AtomicBool,
    stop: AtomicBool,
    closing: AtomicBool,
}

struct Scanned {
    items: HashMap<u32, Item>,
    ended: SystemTime,
}

impl Desk {
    pub fn scan(&self, report: &(dyn Fn(Event) + Sync)) -> Result<(), String> {
        let _working = self.working.try_lock().map_err(|_| "busy")?;
        *self.last.lock().unwrap() = None;
        let items = Mutex::new(HashMap::new());
        source::scan(&|event| {
            if let Event::Items { items: found } = &event {
                let found = found.iter().map(|item| (item.id, item.clone()));
                items.lock().unwrap().extend(found);
            }
            report(event);
        });
        *self.last.lock().unwrap() = Some(Scanned {
            items: items.into_inner().unwrap(),
            ended: SystemTime::now(),
        });
        Ok(())
    }

    pub fn clean(&self, ids: &[u32], report: &(dyn Fn(CleanEvent) + Sync)) -> Result<(), String> {
        let _working = self.working.try_lock().map_err(|_| "busy")?;
        let items = self.items(ids)?;
        let is_old = self
            .last
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(Scanned::is_old);
        self.stop.store(false, SeqCst);
        self.cleaning.store(true, SeqCst);
        let result = source::clean(items, is_old, &self.stop, &|event| {
            if let CleanEvent::Done {
                recycled: Some(recycled),
                ..
            } = &event
                && let Some(last) = self.last.lock().unwrap().as_mut()
            {
                last.replace_recycled(recycled);
            }
            report(event);
        });
        self.cleaning.store(false, SeqCst);
        result
    }

    /// Items of the last scan, by their numbers.
    pub fn items(&self, ids: &[u32]) -> Result<Vec<Item>, String> {
        let last = self.last.lock().unwrap();
        let items = last.as_ref().and_then(|last| last.pick(ids));
        items.ok_or("unknown item".into())
    }

    pub fn stop(&self) {
        self.stop.store(true, SeqCst);
    }

    /// Asks a running cleanup to stop, and says whether there is one to wait for.
    pub fn close_after_cleaning(&self) -> bool {
        self.closing.store(true, SeqCst);
        self.stop();
        self.cleaning.load(SeqCst)
    }

    pub fn wants_to_close(&self) -> bool {
        self.closing.load(SeqCst)
    }
}

impl Scanned {
    /// A cleanup puts things into the bin, and they can be deleted for good without a new scan.
    fn replace_recycled(&mut self, now: &[Item]) {
        self.items.retain(|_, item| item.kind != Kind::Recycled);
        let now = now.iter().map(|item| (item.id, item.clone()));
        self.items.extend(now);
    }

    /// Also when somebody set the clock back since.
    fn is_old(&self) -> bool {
        !self.ended.elapsed().is_ok_and(|age| age <= FRESH)
    }

    /// `None` when the scan never found one of these.
    fn pick(&self, ids: &[u32]) -> Option<Vec<Item>> {
        ids.iter().map(|id| self.items.get(id).cloned()).collect()
    }
}

/// The whole PC.
#[cfg(not(debug_assertions))]
mod source {
    use std::sync::atomic::AtomicBool;

    use bytebroom_core::model::{CleanEvent, Event, Item};

    pub fn scan(report: &(dyn Fn(Event) + Sync)) {
        bytebroom_core::scan::run(report);
    }

    pub fn clean(
        items: Vec<Item>,
        is_old: bool,
        stop: &AtomicBool,
        report: &(dyn Fn(CleanEvent) + Sync),
    ) -> Result<(), String> {
        bytebroom_core::clean::run(items, is_old, stop, report);
        Ok(())
    }
}

/// The folder that a development build works in, with the invented places of an AI user.
#[cfg(debug_assertions)]
pub fn only() -> Option<(PathBuf, Places)> {
    let folder = PathBuf::from(std::env::var_os("BYTEBROOM_ONLY")?);
    let places = Places {
        home: folder.join("home"),
        temp: folder.join("temp"),
        downloads: Some(folder.join("downloads")),
        // The real one, because cleaning uses it too.
        bins: Bins {
            only: Some(folder.clone()),
            ..Bins::of_this_user()
        },
        ..Places::default()
    };
    Some((folder, places))
}

/// While developing, only the folder in `BYTEBROOM_ONLY` is scanned and cleaned. Without it a
/// scan sees the whole PC and nothing can be cleaned, so a mistake cannot cost anybody's files.
#[cfg(debug_assertions)]
mod source {
    use std::sync::atomic::AtomicBool;

    use bytebroom_core::model::{CleanEvent, Event, Item};
    use bytebroom_core::recycle::RecycleBin;

    use super::only;

    pub fn scan(report: &(dyn Fn(Event) + Sync)) {
        match only() {
            Some((folder, places)) => bytebroom_core::scan::run_in(&[folder], &places, report),
            None => bytebroom_core::scan::run(report),
        }
    }

    pub fn clean(
        mut items: Vec<Item>,
        is_old: bool,
        stop: &AtomicBool,
        report: &(dyn Fn(CleanEvent) + Sync),
    ) -> Result<(), String> {
        let (folder, places) = only().ok_or("a development build cleans only BYTEBROOM_ONLY")?;
        if is_old {
            bytebroom_core::clean::look_again(&mut items, &[folder], stop, report);
        }
        bytebroom_core::clean::run_in(items, &places, &RecycleBin, stop, report);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u32) -> Item {
        Item {
            id,
            kind: Kind::Packages,
            name: String::new(),
            copy: None,
            project: String::new(),
            project_path: String::new(),
            path: String::new(),
            bytes: 0,
            count: 0,
            new_files: 0,
            extras: Vec::new(),
            last_changed: None,
            project_changed: None,
            newest: None,
            app: None,
            keep: None,
        }
    }

    fn scanned(ended: SystemTime) -> Scanned {
        Scanned {
            items: [(1, item(1)), (2, item(2))].into(),
            ended,
        }
    }

    #[test]
    fn gives_only_items_of_the_last_scan() {
        let last = scanned(SystemTime::now());
        assert_eq!(last.pick(&[2]).unwrap(), [item(2)]);
        assert!(last.pick(&[1, 3]).is_none());
    }

    #[test]
    fn a_list_gets_old_and_can_still_be_used() {
        let now = SystemTime::now();
        assert!(!scanned(now).is_old());
        let long_ago = scanned(now - FRESH - Duration::from_secs(1));
        assert!(long_ago.is_old());
        assert_eq!(long_ago.pick(&[1]).unwrap(), [item(1)]);
        // The clock was set back.
        assert!(scanned(now + Duration::from_secs(60)).is_old());
    }

    #[test]
    fn knows_what_is_in_the_bin_after_a_cleanup() {
        let recycled = |id| Item {
            kind: Kind::Recycled,
            ..item(id)
        };
        let mut last = scanned(SystemTime::now());
        last.replace_recycled(&[recycled(3), recycled(4)]);
        last.replace_recycled(&[recycled(5)]);
        assert_eq!(last.pick(&[1, 5]).unwrap(), [item(1), recycled(5)]);
        assert!(last.pick(&[3]).is_none());
    }

    #[test]
    fn cleans_nothing_before_a_scan_or_during_other_work() {
        let desk = Desk::default();
        assert_eq!(desk.clean(&[1], &|_| {}), Err("unknown item".into()));
        let _working = desk.working.lock().unwrap();
        assert_eq!(desk.clean(&[1], &|_| {}), Err("busy".into()));
        assert_eq!(desk.scan(&|_| {}), Err("busy".into()));
    }

    #[test]
    fn waits_with_closing_only_for_a_cleanup() {
        let desk = Desk::default();
        assert!(!desk.close_after_cleaning());
        desk.cleaning.store(true, SeqCst);
        assert!(desk.close_after_cleaning());
        assert!(desk.stop.load(SeqCst) && desk.wants_to_close());
    }
}
