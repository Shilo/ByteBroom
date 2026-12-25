//! Removes what a person chose, one item after another. Checks each item again right before.
//!
//! A cleanup can be stopped at any moment, also by a power cut. So every step leaves the disk in
//! a state that the next scan understands.

mod delete;
pub(crate) mod set_aside;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::ai_apps::{self, Places};
use crate::git::branches::Branch;
use crate::git::checkout::Place;
use crate::git::{Failed, Git};
use crate::model::{CleanEvent, Cleaned, Item, Keep, Kind};
use crate::recycle::{self, Bin, NotMoved, RecycleBin, held};
use crate::scan;
use crate::walk::{drives, measure, own_files};
use delete::delete;
use set_aside::{SetAside, check_nothing_runs, check_unused, is_missing, long};

type Report<'a> = &'a (dyn Fn(CleanEvent) + Sync);

/// `items` come from the last scan, never from the window. Ends after the current item once
/// `stop` is set. `is_old`: the scan was a while ago, so its answer about links is asked again.
pub fn run(mut items: Vec<Item>, is_old: bool, stop: &AtomicBool, report: Report) {
    if is_old {
        look_again(&mut items, &drives::fixed(), stop, report);
    }
    run_in(items, &Places::of_this_user(), &RecycleBin, stop, report);
}

pub fn look_again(items: &mut [Item], roots: &[PathBuf], stop: &AtomicBool, report: Report) {
    scan::keep_linked(items, roots, stop, &|folders| {
        report(CleanEvent::Looking { folders });
    });
    report(CleanEvent::Looked);
}

/// Cleans with these AI app folders and this bin.
pub fn run_in(items: Vec<Item>, places: &Places, bin: &dyn Bin, stop: &AtomicBool, report: Report) {
    let before = drives::free_space();
    let mut cleaner = Cleaner::new(places, bin);
    let items = in_order(items);
    let empties_bin = items.iter().any(|item| item.kind == Kind::Recycled);
    for item in items {
        if stop.load(Relaxed) {
            break;
        }
        let result = cleaner.clean(&item);
        report(CleanEvent::Cleaned { result });
    }
    if empties_bin {
        recycle::refresh_icon();
    }
    let now = held::found(&places.bins);
    let is_read = |bin| !now.unreadable.contains(bin);
    report(CleanEvent::Done {
        before,
        drives: drives::free_space(),
        recycled: (places.bins.folders.iter().all(is_read)).then(|| scan::numbered(now.items)),
    });
}

/// The bin first, because that makes room in it for what comes later. Then packages, because they
/// free the most and the copies around them get smaller. Items of one project come one after
/// another, so that it is judged only once.
fn in_order(mut items: Vec<Item>) -> Vec<Item> {
    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.id));
    let kind = |item: &Item| match item.kind {
        Kind::Recycled => 0,
        Kind::Packages => 1,
        Kind::Caches => 2,
        Kind::Temp => 3,
        Kind::Copies => 4,
        Kind::Downloads => 5,
        Kind::Branches => 6,
        Kind::Chats => 7,
    };
    items.sort_by(|a, b| (kind(a), &a.path).cmp(&(kind(b), &b.path)));
    items
}

struct Cleaner<'a> {
    git: Git,
    places: &'a Places,
    bin: &'a dyn Bin,
    /// The checkout of the last packages, judged again when its first ones came up. Doing that for
    /// every folder would take longer than deleting them.
    checkout: Option<(PathBuf, Vec<Item>)>,
    /// Packages that had to stay. The copy around them stays for the same reason.
    stayed: Vec<(PathBuf, Keep)>,
    /// The project of the last branch, with its repository and its finished branches.
    branches: Option<(PathBuf, PathBuf, Vec<Branch>)>,
}

#[derive(Default)]
struct Gone {
    freed: u64,
    binned: u64,
}

/// Something had to stay. Other parts of the item can be gone.
struct Stays {
    keep: Keep,
    gone: Gone,
    left: Option<PathBuf>,
}

impl From<Keep> for Stays {
    fn from(keep: Keep) -> Stays {
        Stays {
            keep,
            gone: Gone::default(),
            left: None,
        }
    }
}

impl From<Failed> for Stays {
    fn from(_: Failed) -> Stays {
        Keep::Unchecked.into()
    }
}

impl From<std::io::Error> for Stays {
    fn from(error: std::io::Error) -> Stays {
        const SHARING_VIOLATION: i32 = 32;
        let in_use = error.kind() == ErrorKind::PermissionDenied
            || error.raw_os_error() == Some(SHARING_VIOLATION);
        if in_use { Keep::InUse } else { Keep::Failed }.into()
    }
}

impl From<NotMoved> for Stays {
    fn from(reason: NotMoved) -> Stays {
        match reason {
            NotMoved::Full => Keep::BinFull,
            NotMoved::TooBig => Keep::TooBig,
            NotMoved::InUse => Keep::InUse,
            NotMoved::NoBin => Keep::NoBin,
            NotMoved::Failed => Keep::Failed,
        }
        .into()
    }
}

type Outcome = Result<Gone, Stays>;

impl<'a> Cleaner<'a> {
    fn new(places: &'a Places, bin: &'a dyn Bin) -> Cleaner<'a> {
        Cleaner {
            git: Git::find(),
            places,
            bin,
            checkout: None,
            stayed: Vec::new(),
            branches: None,
        }
    }

    fn clean(&mut self, item: &Item) -> Cleaned {
        let outcome = match (item.keep, item.kind) {
            (Some(keep), _) => Err(keep.into()),
            (None, Kind::Packages) => self.packages(item),
            (None, Kind::Caches) => self.cache(item),
            (None, Kind::Temp) => self.temp(item),
            (None, Kind::Copies) => self.copy(item),
            (None, Kind::Branches) => self.branch(item),
            (None, Kind::Downloads) => self.download(item),
            (None, Kind::Recycled) => self.recycled(item),
            (None, Kind::Chats) => Err(Keep::OnlyInApp.into()),
        };
        let (gone, keep, left) = match outcome {
            Ok(gone) => (gone, None, None),
            Err(stays) => (stays.gone, Some(stays.keep), stays.left),
        };
        if let (Kind::Packages, Some(keep)) = (item.kind, keep) {
            self.stayed.push((PathBuf::from(&item.path), keep));
        }
        Cleaned {
            id: item.id,
            freed: gone.freed,
            binned: gone.binned,
            keep,
            left: left.map(|folder| folder.to_string_lossy().into_owned()),
        }
    }

    /// Deletes in place: Git ignores these only under their own name, and the next scan has to
    /// find the rest if this stops half way.
    fn packages(&mut self, item: &Item) -> Outcome {
        let folder = Path::new(&item.path);
        // The name is the path below the checkout.
        let depth = item.name.split('/').count();
        let checkout = folder.ancestors().nth(depth).ok_or(Keep::Unchecked)?;
        check_in_place(checkout)?;
        if is_missing(folder) {
            return Ok(Gone::default());
        }
        check_in_place(folder)?;
        // The quick question to Git below only knows that "A" and "a" are the same, not "É" and "é".
        let is_judged = |(last, _): &(PathBuf, _)| last == checkout && item.name.is_ascii();
        if !self.checkout.as_ref().is_some_and(is_judged) {
            let items = scan::again(checkout, &self.git, self.places);
            self.checkout = Some((checkout.to_path_buf(), items));
        }
        let mut now = self.checkout.iter().flat_map(|(_, items)| items);
        let now = now.find(|now| now.kind == Kind::Packages && now.path == item.path);
        check_same(item, now)?;
        // Somebody worked there since, and the person chose them because nobody did. Older is fine:
        // the newest file can have been in packages that went first.
        if now.is_some_and(|now| now.project_changed > item.project_changed) {
            return Err(Keep::Changed.into());
        }
        check_unused(folder)?;
        // Deleting the other packages of this checkout can have taken minutes.
        check_holds(folder, item)?;
        if own_files(folder).as_ref() != Some(&item.extras) {
            return Err(Keep::Changed.into());
        }
        let project = self.git.open(checkout.to_path_buf());
        if !project.ignores(&item.name)? {
            return Err(Keep::Changed.into());
        }
        delete_for_good(folder)
    }

    /// Gets another name before it is deleted, so that a tool never finds a half of it. It can have
    /// changed since the scan, because tools use it all day, and the person chose all of it.
    fn cache(&self, item: &Item) -> Outcome {
        let folder = Path::new(&item.path);
        check_in_place(folder)?;
        let now = ai_apps::cache_again(self.places, folder).ok_or(Keep::Changed)?;
        if let Some(keep) = now.keep {
            return Err(keep.into());
        }
        let aside = SetAside::new(folder)?;
        delete_for_good(&aside.folder).map_err(|stays| Stays {
            left: Some(aside.folder),
            ..stays
        })
    }

    fn temp(&self, item: &Item) -> Outcome {
        let folder = Path::new(&item.path);
        check_in_place(folder)?;
        check_same(item, ai_apps::temp_again(self.places, folder).as_ref())?;
        let aside = SetAside::new(folder)?;
        let moved = check_holds(&aside.folder, item)
            .and_then(|()| Ok(self.bin.check_room(&aside.folder, item.bytes)?))
            .and_then(|()| self.move_to_bin(&aside.folder, item));
        let gone = moved.map_err(|stays| put_back(aside, stays))?;

        if ai_apps::needs_folder(self.places, folder)
            && let Err(error) = fs::create_dir(folder)
            && error.kind() != ErrorKind::AlreadyExists
        {
            return Err(Stays {
                gone,
                ..Keep::Failed.into()
            });
        }
        Ok(gone)
    }

    /// The whole folder goes to the bin and Git only forgets it. If Git deleted it, files that
    /// Git does not have would be lost.
    fn copy(&self, item: &Item) -> Outcome {
        let folder = Path::new(&item.path);
        let mut stayed = self.stayed.iter();
        if let Some((_, keep)) = stayed.find(|(packages, _)| packages.starts_with(folder)) {
            return Err((*keep).into());
        }
        check_in_place(folder)?;
        let place = self.git.open(folder.to_path_buf()).place()?;
        // Read before the check, so that a commit made during it is noticed.
        let commit = self.commit(&place)?;
        let items = scan::again(folder, &self.git, self.places);
        check_same(item, items.iter().find(|now| now.kind == Kind::Copies))?;
        // Packages are items of their own and went first. Nobody chose the ones that are here now.
        let packages = items.iter().filter(|now| now.kind == Kind::Packages);
        if let Some(keep) = packages.map(|now| now.keep.unwrap_or(Keep::Changed)).next() {
            return Err(keep.into());
        }

        let aside = SetAside::new(folder)?;
        let moved = self
            .check_history(&place, &commit)
            .and_then(|()| check_holds(&aside.folder, item))
            .and_then(|()| Ok(self.bin.check_room(&aside.folder, item.bytes)?))
            .and_then(|()| self.move_to_bin(&aside.folder, item));
        let gone = moved.map_err(|stays| put_back(aside, stays))?;

        // Git would look at a new folder in the old place, and could delete that one.
        let repo = self.git.open(place.shared);
        if is_missing(folder) && repo.forget_copy(folder).is_ok() {
            Ok(gone)
        } else {
            Err(Stays {
                gone,
                ..Keep::Refused.into()
            })
        }
    }

    /// Git itself checks each branch once more while it deletes it.
    fn branch(&mut self, item: &Item) -> Outcome {
        let folder = Path::new(&item.path);
        let known = self.branches.take().filter(|(last, ..)| last == folder);
        let (_, shared, finished) = match known {
            Some(known) => self.branches.insert(known),
            None => {
                let project = self.git.open(folder.to_path_buf());
                let shared = project.shared()?;
                let finished = project.finished_branches(&shared)?;
                self.branches
                    .insert((folder.to_path_buf(), shared, finished))
            }
        };
        let same = finished
            .iter()
            .find(|now| now.name == item.name && now.changed == item.last_changed);
        let Some(branch) = same else {
            return Err(Keep::Changed.into());
        };
        match self.git.open(shared.clone()).delete_branch(&item.name) {
            Ok(()) => Ok(Gone {
                freed: branch.bytes,
                ..Gone::default()
            }),
            Err(Failed) => Err(Keep::Refused.into()),
        }
    }

    /// Keeps its name all the time, so that Windows can restore it as it was. Windows does not
    /// recycle what a program has open.
    fn download(&self, item: &Item) -> Outcome {
        let path = Path::new(&item.path);
        check_in_place(path)?;
        check_nothing_runs(path)?;
        self.bin.check_room(path, item.bytes)?;
        // Last, because the others can take a while.
        let now = ai_apps::download_again(self.places, path);
        check_same(item, now.as_ref())?;
        // Such as a folder in the place of an archive.
        if now.is_none_or(|now| now.project != item.project) {
            return Err(Keep::Changed.into());
        }
        self.move_to_bin(path, item)
    }

    /// Deletes for good what is in the bin already. What it was goes before the note about it, so
    /// that Windows still shows what is left if this stops half way.
    fn recycled(&self, item: &Item) -> Outcome {
        let place = Path::new(&item.path);
        check_in_place(place)?;
        let is_folder = place.is_dir();
        if is_folder {
            check_unused(place)?;
        }
        // Last, because the others can take a while.
        let now = held::again(&self.places.bins, place);
        check_same(item, now.as_ref())?;
        let known = |item: &Item| (item.project_path.clone(), item.name.clone());
        if now.as_ref().map(known) != Some(known(item)) {
            return Err(Keep::Changed.into());
        }
        let gone = if is_folder {
            delete_for_good(place)?
        } else {
            fs::remove_file(long(place))?;
            Gone {
                freed: item.bytes,
                ..Gone::default()
            }
        };
        if let Some(note) = held::note_of(place) {
            // Windows does not show a note alone, and leaves some behind itself.
            let _ = fs::remove_file(note);
        }
        Ok(gone)
    }

    fn commit(&self, place: &Place) -> Result<String, Failed> {
        self.git.open(place.own.clone()).commit()
    }

    /// Commits and locks do not change the copy's own files, so its size does not show them.
    fn check_history(&self, place: &Place, commit: &str) -> Result<(), Stays> {
        if place.is_locked() {
            Err(Keep::Locked.into())
        } else if self.commit(place)? != commit {
            Err(Keep::Changed.into())
        } else {
            Ok(())
        }
    }

    fn move_to_bin(&self, path: &Path, item: &Item) -> Outcome {
        let taken = match self.bin.take(path, item.bytes) {
            Ok(()) if !is_missing(path) => Err(NotMoved::Failed),
            taken => taken,
        };
        taken?;
        Ok(Gone {
            binned: item.bytes,
            ..Gone::default()
        })
    }
}

fn delete_for_good(folder: &Path) -> Outcome {
    let deleted = delete(folder);
    let gone = Gone {
        freed: deleted.bytes,
        ..Gone::default()
    };
    if deleted.all {
        Ok(gone)
    } else {
        Err(Stays {
            gone,
            ..Keep::Failed.into()
        })
    }
}

fn put_back(aside: SetAside, stays: Stays) -> Stays {
    Stays {
        left: aside.put_back(),
        ..stays
    }
}

/// A folder that is gone, or that is now behind a link, is not what the scan saw.
fn check_in_place(folder: &Path) -> Result<(), Stays> {
    match drives::real_path(folder) {
        Some(real) if real.as_os_str().eq_ignore_ascii_case(folder) => Ok(()),
        _ => Err(Keep::Changed.into()),
    }
}

/// `now` is the scan's new answer for the same item.
fn check_same(item: &Item, now: Option<&Item>) -> Result<(), Stays> {
    let now = now.ok_or(Keep::Changed)?;
    let seen = |item: &Item| {
        (
            item.bytes,
            item.count,
            item.new_files,
            item.extras.clone(),
            item.last_changed,
            item.newest,
        )
    };
    match now.keep {
        Some(keep) => Err(keep.into()),
        None if seen(item) != seen(now) => Err(Keep::Changed.into()),
        None => Ok(()),
    }
}

/// Measures once more, right before a folder goes.
fn check_holds(folder: &Path, item: &Item) -> Result<(), Stays> {
    let size = measure(folder, &HashSet::new());
    let same = size.bytes == item.bytes && size.newest == item.last_changed;
    if same && size.unreadable.is_empty() {
        Ok(())
    } else {
        Err(Keep::Changed.into())
    }
}
