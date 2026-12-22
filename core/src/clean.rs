//! Removes what a person chose, one item after another. Checks each item again right before.
//!
//! A cleanup can be stopped at any moment, also by a power cut. So every step leaves the disk in
//! a state that the next scan understands.

mod delete;
pub(crate) mod set_aside;
#[cfg(test)]
mod tests;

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
use crate::recycle::{Bin, NotMoved, RecycleBin};
use crate::scan;
use crate::walk::{drives, measure};
use delete::delete;
use set_aside::{SetAside, check_unused, is_missing};

type Report<'a> = &'a (dyn Fn(CleanEvent) + Sync);

/// `items` come from the last scan, never from the window. Ends after the current item once
/// `stop` is set.
pub fn run(items: Vec<Item>, stop: &AtomicBool, report: Report) {
    run_in(items, &Places::of_this_user(), &RecycleBin, stop, report);
}

/// Cleans with these AI app folders and this bin.
pub fn run_in(items: Vec<Item>, places: &Places, bin: &dyn Bin, stop: &AtomicBool, report: Report) {
    let mut cleaner = Cleaner::new(places, bin);
    for item in in_order(items) {
        if stop.load(Relaxed) {
            break;
        }
        let result = cleaner.clean(&item);
        report(CleanEvent::Cleaned { result });
    }
    report(CleanEvent::Done {
        drives: drives::free_space(),
    });
}

/// Packages first, because they free the most and the copies around them get smaller. Items of
/// one project come one after another, so that Git is asked about it only once.
fn in_order(mut items: Vec<Item>) -> Vec<Item> {
    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.id));
    let kind = |item: &Item| match item.kind {
        Kind::Packages => 0,
        Kind::Temp => 1,
        Kind::Copies => 2,
        Kind::Branches => 3,
        Kind::Chats => 4,
    };
    items.sort_by(|a, b| (kind(a), &a.path).cmp(&(kind(b), &b.path)));
    items
}

struct Cleaner<'a> {
    git: Git,
    places: &'a Places,
    bin: &'a dyn Bin,
    /// The checkout of the last packages, judged again when its first ones came up.
    checkout: Option<(PathBuf, Vec<Item>)>,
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
            NotMoved::InUse => Keep::InUse,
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
            branches: None,
        }
    }

    fn clean(&mut self, item: &Item) -> Cleaned {
        let outcome = match (item.keep, item.kind) {
            (Some(keep), _) => Err(keep.into()),
            (None, Kind::Packages) => self.packages(item),
            (None, Kind::Temp) => self.temp(item),
            (None, Kind::Copies) => self.copy(item),
            (None, Kind::Branches) => self.branch(item),
            (None, Kind::Chats) => Err(Keep::OnlyInApp.into()),
        };
        let (gone, keep, left) = match outcome {
            Ok(gone) => (gone, None, None),
            Err(stays) => (stays.gone, Some(stays.keep), stays.left),
        };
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
        if self
            .checkout
            .as_ref()
            .is_none_or(|(last, _)| last != checkout)
        {
            let items = scan::again(checkout, &self.git, self.places);
            self.checkout = Some((checkout.to_path_buf(), items));
        }
        let mut now = self.checkout.iter().flat_map(|(_, items)| items);
        check_same(
            item,
            now.find(|now| now.kind == Kind::Packages && now.path == item.path),
        )?;
        check_unused(folder)?;
        // Deleting the other packages of this checkout can have taken minutes.
        check_holds(folder, &HashSet::new(), item)?;
        delete_for_good([folder.to_path_buf()])
    }

    fn temp(&self, item: &Item) -> Outcome {
        let folder = Path::new(&item.path);
        check_in_place(folder)?;
        check_same(item, ai_apps::temp_again(self.places, folder).as_ref())?;
        let aside = SetAside::new(folder)?;
        let moved = check_holds(&aside.folder, &HashSet::new(), item)
            .and_then(|()| self.check_room(&aside.folder, item))
            .and_then(|()| self.move_to_bin(&aside.folder, item, Gone::default()));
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
        check_in_place(folder)?;
        let place = self.git.open(folder.to_path_buf()).place()?;
        // Read before the check, so that a commit made during it is noticed.
        let commit = self.commit(&place)?;
        let items = scan::again(folder, &self.git, self.places);
        check_same(item, items.iter().find(|now| now.kind == Kind::Copies))?;
        let packages = || items.iter().filter(|now| now.kind == Kind::Packages);
        if let Some(keep) = packages().find_map(|packages| packages.keep) {
            return Err(keep.into());
        }

        let aside = SetAside::new(folder)?;
        let packages: HashSet<PathBuf> = packages()
            .filter_map(|packages| Path::new(&packages.path).strip_prefix(folder).ok())
            .map(|packages| aside.folder.join(packages))
            .collect();
        let moved = self
            .check_history(&place, &commit)
            .and_then(|()| check_holds(&aside.folder, &packages, item))
            .and_then(|()| self.check_room(&aside.folder, item))
            .and_then(|()| delete_for_good(packages))
            .and_then(|gone| self.move_to_bin(&aside.folder, item, gone));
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
        let is_same = finished
            .iter()
            .any(|now| now.name == item.name && now.changed == item.last_changed);
        if !is_same {
            return Err(Keep::Changed.into());
        }
        match self.git.open(shared.clone()).delete_branch(&item.name) {
            Ok(()) => Ok(Gone::default()),
            Err(Failed) => Err(Keep::Refused.into()),
        }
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

    fn check_room(&self, folder: &Path, item: &Item) -> Result<(), Stays> {
        if self.bin.has_room(folder, item.bytes) {
            Ok(())
        } else {
            Err(Keep::BinFull.into())
        }
    }

    /// `gone` is what this item already lost.
    fn move_to_bin(&self, folder: &Path, item: &Item, gone: Gone) -> Outcome {
        let taken = match self.bin.take(folder, item.bytes) {
            Ok(()) if !is_missing(folder) => Err(NotMoved::Failed),
            taken => taken,
        };
        match taken {
            Ok(()) => Ok(Gone {
                binned: item.bytes,
                ..gone
            }),
            Err(reason) => Err(Stays {
                gone,
                ..reason.into()
            }),
        }
    }
}

/// Stops at the first folder that cannot go completely.
fn delete_for_good(folders: impl IntoIterator<Item = PathBuf>) -> Outcome {
    let mut gone = Gone::default();
    for folder in folders {
        let deleted = delete(&folder);
        gone.freed += deleted.bytes;
        if !deleted.all {
            return Err(Stays {
                gone,
                ..Keep::Failed.into()
            });
        }
    }
    Ok(gone)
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
        )
    };
    match now.keep {
        Some(keep) => Err(keep.into()),
        None if seen(item) != seen(now) => Err(Keep::Changed.into()),
        None => Ok(()),
    }
}

/// Measures once more, right before a folder goes.
fn check_holds(folder: &Path, skip: &HashSet<PathBuf>, item: &Item) -> Result<(), Stays> {
    let size = measure(folder, skip);
    let same = size.bytes == item.bytes && size.newest == item.last_changed;
    if same && size.unreadable.is_empty() {
        Ok(())
    } else {
        Err(Keep::Changed.into())
    }
}
