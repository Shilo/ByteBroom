//! Cleans real throwaway repositories, with a bin that is just another throwaway folder.

use std::fs::{self, File};
use std::os::windows::fs::OpenOptionsExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;
use crate::model::Event;
use crate::recycle::held::Bins;
use crate::recycle::held::tests::Pretend;
use crate::recycle::tests::junction;
use crate::scan::tests::{Lab, of, set_time};
use set_aside::{long, patiently};

struct FakeBin {
    folder: Pretend,
    room: Result<(), NotMoved>,
    /// Runs when somebody asks for the room.
    asked: Box<dyn Fn(&Path) + Sync + Send>,
    refuse: Option<NotMoved>,
    /// Runs when the bin gets the folder, before it takes or refuses it.
    meanwhile: Box<dyn Fn(&Path) + Sync + Send>,
    taken: Mutex<Vec<u64>>,
}

impl Bin for FakeBin {
    fn check_room(&self, path: &Path, _bytes: u64) -> Result<(), NotMoved> {
        assert!(path.exists());
        (self.asked)(path);
        self.room
    }

    fn take(&self, folder: &Path, bytes: u64) -> Result<(), NotMoved> {
        (self.meanwhile)(folder);
        if let Some(reason) = self.refuse {
            return Err(reason);
        }
        let mut taken = self.taken.lock().unwrap();
        let key = taken.len().to_string();
        let place = self.folder.path(&format!("$R{key}"));
        patiently(|| fs::rename(folder, &place)).unwrap();
        self.folder.note(&key, folder.to_str().unwrap());
        taken.push(bytes);
        Ok(())
    }
}

impl FakeBin {
    fn new() -> FakeBin {
        FakeBin {
            folder: Pretend::new(),
            room: Ok(()),
            asked: Box::new(|_| {}),
            refuse: None,
            meanwhile: Box::new(|_| {}),
            taken: Mutex::default(),
        }
    }

    fn refusing(reason: NotMoved) -> FakeBin {
        FakeBin {
            refuse: Some(reason),
            ..FakeBin::new()
        }
    }

    fn busy(job: impl Fn(&Path) + Sync + Send + 'static) -> FakeBin {
        FakeBin {
            asked: Box::new(job),
            ..FakeBin::new()
        }
    }

    fn meanwhile(job: impl Fn(&Path) + Sync + Send + 'static) -> FakeBin {
        FakeBin {
            meanwhile: Box::new(job),
            ..FakeBin::new()
        }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.folder.path(path)
    }

    fn bins_folder(&self) -> &Path {
        &self.folder.bins.folders[0]
    }

    fn is_empty(&self) -> bool {
        self.taken.lock().unwrap().is_empty()
    }
}

/// Long ago, so that nothing is busy. Always the same, so that it changes nothing twice.
fn old() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_700_000_000)
}

/// Makes all files old, except those in repositories.
fn age(folder: &Path) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        let is_repository = entry.file_name().to_string_lossy().ends_with(".git");
        if kind.is_dir() && !is_repository {
            age(&entry.path());
        } else if kind.is_file() {
            set_time(&entry.path(), old());
        }
    }
}

impl Lab {
    fn places(&self) -> Places {
        Places {
            home: self.path("home"),
            temp: self.path("temp"),
            downloads: Some(self.path("downloads")),
            bins: Bins::default(),
            ..Places::default()
        }
    }

    /// What the window would show now, with these files as they are.
    fn look(&self) -> Vec<Item> {
        let items = Mutex::new(Vec::new());
        let roots = std::slice::from_ref(&self.root);
        scan::run_in(roots, &self.places(), &|event| {
            if let Event::Items { items: found } = event {
                items.lock().unwrap().extend(found);
            }
        });
        items.into_inner().unwrap()
    }

    fn aged(&self) -> Vec<Item> {
        age(&long(&self.root));
        self.look()
    }

    fn clean(&self, items: &[Item], bin: &FakeBin) -> Vec<Cleaned> {
        self.clean_until(items, bin, &AtomicBool::new(false))
    }

    fn clean_until(&self, items: &[Item], bin: &FakeBin, stop: &AtomicBool) -> Vec<Cleaned> {
        let places = Places {
            bins: bin.folder.bins.clone(),
            ..self.places()
        };
        clean_with(items, &places, bin, stop).0
    }

    fn clean_one(&self, item: &Item, bin: &FakeBin) -> Cleaned {
        let mut results = self.clean(std::slice::from_ref(item), bin);
        assert_eq!(results.len(), 1);
        results.remove(0)
    }

    fn ask(&self, folder: &str, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.path(folder))
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    /// Whether Git lists a copy of `app` at this path, even a missing one.
    fn knows(&self, copy: &str) -> bool {
        let path = self.path(copy).to_str().unwrap().replace('\\', "/");
        self.ask("app", &["worktree", "list", "--porcelain"])
            .lines()
            .any(|line| line == format!("worktree {path}"))
    }

    fn has_branch(&self, name: &str) -> bool {
        !self.ask("app", &["branch", "--list", name]).is_empty()
    }

    /// Names in the lab's folder that a cleanup left behind.
    fn set_aside(&self) -> usize {
        let entries = fs::read_dir(&self.root).unwrap();
        entries
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().contains("ByteBroom")
            })
            .count()
    }
}

/// Also returns what is in the bin afterwards, as the window gets it.
fn clean_with(
    items: &[Item],
    places: &Places,
    bin: &FakeBin,
    stop: &AtomicBool,
) -> (Vec<Cleaned>, Vec<Item>) {
    let events = Mutex::new(Vec::new());
    run_in(items.to_vec(), places, bin, stop, &|event| {
        events.lock().unwrap().push(event);
    });
    let mut events = events.into_inner().unwrap();
    let Some(CleanEvent::Done { recycled, .. }) = events.pop() else {
        panic!("not done");
    };
    let results = events.into_iter().map(|event| match event {
        CleanEvent::Cleaned { result } => result,
        other => panic!("{other:?}"),
    });
    (results.collect(), recycled.expect("the bin can be read"))
}

/// Runs all cases at once, because each one waits for Git most of the time.
fn each<T: Send>(cases: impl IntoIterator<Item = T>, check: impl Fn(T) + Sync) {
    std::thread::scope(|scope| {
        for case in cases {
            let check = &check;
            scope.spawn(move || check(case));
        }
    });
}

fn find(items: &[Item], kind: Kind, name: &str) -> Item {
    let found = items
        .iter()
        .find(|item| item.kind == kind && item.name == name);
    found.unwrap_or_else(|| panic!("no {name}")).clone()
}

fn kept(result: &Cleaned) -> (Option<Keep>, u64, u64, Option<&str>) {
    (
        result.keep,
        result.freed,
        result.binned,
        result.left.as_deref(),
    )
}

fn stays(keep: Keep) -> (Option<Keep>, u64, u64, Option<&'static str>) {
    (Some(keep), 0, 0, None)
}

// Checking again

#[test]
fn a_copy_that_changed_after_the_scan_stays() {
    type Change = fn(&Lab);
    let changes: [(&str, Keep, Change); 10] = [
        ("new file", Keep::Changed, |lab| {
            lab.write("copy/new", "x");
            set_time(&lab.path("copy/new"), old());
        }),
        ("empty new file", Keep::Changed, |lab| {
            lab.write("copy/new", "");
            set_time(&lab.path("copy/new"), old());
        }),
        ("edited new file", Keep::Changed, |lab| {
            lab.write("copy/notes", "y");
            set_time(&lab.path("copy/notes"), old() + Duration::from_secs(1));
        }),
        ("renamed new file", Keep::Changed, |lab| {
            fs::rename(lab.path("copy/notes"), lab.path("copy/other")).unwrap();
        }),
        ("edited file", Keep::Edits, |lab| {
            lab.write("copy/package.json", "[]");
            set_time(&lab.path("copy/package.json"), old());
        }),
        ("new commit", Keep::LooseCommits, |lab| {
            lab.git("copy", &["commit", "-q", "--allow-empty", "-m", "new"]);
        }),
        ("lock", Keep::Locked, |lab| {
            lab.git("app", &["worktree", "lock", "../copy"]);
        }),
        ("busy", Keep::Busy, |lab| lab.write("copy/notes", "x")),
        ("busy packages", Keep::Busy, |lab| {
            lab.write("copy/node_modules/x", "x");
        }),
        ("project inside", Keep::InnerProject, |lab| {
            lab.git("copy", &["init", "-q", "scratch/inner"]);
        }),
    ];
    each(changes, |(name, keep, change)| {
        let lab = Lab::new();
        lab.git("app", &["worktree", "add", "-q", "--detach", "../copy"]);
        lab.write("copy/notes", "x");
        lab.write("copy/scratch/a", "x");
        lab.write("copy/node_modules/x", "x");
        let copy = find(&lab.aged(), Kind::Copies, "copy");
        assert_eq!(copy.keep, None);
        change(&lab);
        let bin = FakeBin::new();
        assert_eq!(kept(&lab.clean_one(&copy, &bin)), stays(keep), "{name}");
        assert!(bin.is_empty() && lab.knows("copy"), "{name}");
        assert!(lab.path("copy/node_modules/x").exists(), "{name}");
    });
}

#[test]
fn notices_a_commit_or_lock_that_came_during_the_check() {
    let lab = Lab::new();
    lab.copy("copy");
    let bin = FakeBin::new();
    let places = lab.places();
    let cleaner = Cleaner::new(&places, &bin);
    let place = cleaner.git.open(lab.path("copy")).place().unwrap();
    let commit = cleaner.commit(&place).unwrap();
    // It has to answer while the copy has another name.
    fs::rename(lab.path("copy"), lab.path("aside")).unwrap();
    let check = |commit| {
        let result = cleaner.check_history(&place, commit);
        result.err().map(|stays| stays.keep)
    };
    assert_eq!(check(&commit), None);
    assert_eq!(check("another"), Some(Keep::Changed));
    lab.git("app", &["worktree", "lock", "../copy"]);
    assert_eq!(check(&commit), Some(Keep::Locked));
}

#[test]
fn packages_that_changed_after_the_scan_stay() {
    type Change = fn(&Lab);
    let changes: [(&str, Keep, Change); 5] = [
        ("new file", Keep::Changed, |lab| {
            lab.write("app/node_modules/y", "x");
            set_time(&lab.path("app/node_modules/y"), old());
        }),
        ("tracked", Keep::Changed, |lab| {
            lab.git("app", &["add", "-f", "node_modules/x"]);
        }),
        ("not ignored", Keep::Changed, |lab| {
            lab.write("app/.gitignore", "")
        }),
        ("project inside", Keep::Changed, |lab| {
            lab.git("app", &["init", "-q", "node_modules/dep"]);
        }),
        ("busy", Keep::Busy, |lab| {
            lab.write("app/node_modules/x", "x")
        }),
    ];
    each(changes, |(name, keep, change)| {
        let lab = Lab::new();
        lab.write("app/node_modules/x", "x");
        let packages = find(&lab.aged(), Kind::Packages, "node_modules");
        change(&lab);
        let result = lab.clean_one(&packages, &FakeBin::new());
        assert_eq!(kept(&result), stays(keep), "{name}");
        assert!(lab.path("app/node_modules/x").exists(), "{name}");
    });
}

#[test]
fn packages_that_changed_while_others_were_deleted_stay() {
    type Change = fn(&Lab);
    let changes: [(&str, Change); 4] = [
        ("new", |lab| lab.write("app/b/node_modules/new", "x")),
        ("tracked", |lab| {
            lab.git("app", &["add", "-f", "b/node_modules/x"]);
        }),
        // The same folder to Windows, but Git writes the name down like this.
        ("tracked in capitals", |lab| {
            lab.git("app", &["add", "-f", "B/node_modules/x"]);
        }),
        // Now it counts as the person's own, and nothing in its size or dates shows that.
        ("x", |lab| lab.write("app/.gitignore", "")),
    ];
    each(changes, |(name, change)| {
        let lab = Lab::new();
        for part in ["a", "b"] {
            lab.write(&format!("app/{part}/package.json"), "{}");
            lab.write(&format!("app/{part}/node_modules/x"), "x");
        }
        let items = of(&lab.aged(), Kind::Packages);
        let keeps = Mutex::new(Vec::new());
        run_in(
            items,
            &lab.places(),
            &FakeBin::new(),
            &AtomicBool::new(false),
            &|event| {
                if let CleanEvent::Cleaned { result } = event {
                    let mut keeps = keeps.lock().unwrap();
                    keeps.push(result.keep);
                    if keeps.len() == 1 {
                        change(&lab);
                    }
                }
            },
        );
        let keeps = keeps.into_inner().unwrap();
        assert_eq!(keeps, [None, Some(Keep::Changed)], "{name}");
        assert!(lab.path("app/b/node_modules/x").exists(), "{name}");
    });
}

#[test]
fn sees_a_tracked_file_under_another_spelling_of_its_folder() {
    let lab = Lab::new();
    for folder in ["longdirectory", "a", "école"] {
        lab.write(&format!("app/{folder}/package.json"), "{}");
        lab.write(&format!("app/{folder}/node_modules/x"), "x");
    }
    // Windows can be told not to make short names.
    let short = lab.path("app/LONGDI~1").exists();
    if short {
        lab.git("app", &["add", "-f", "LONGDI~1/node_modules/x"]);
    }
    let mut items = of(&lab.aged(), Kind::Packages);
    items.retain(|item| !item.path.contains("longdirectory") || short);
    assert_eq!(items.len(), 2);

    // The accent only counts as the same letter when somebody looks at more than ASCII.
    let first = Mutex::new(true);
    let keeps = Mutex::new(Vec::new());
    let (places, bin) = (lab.places(), FakeBin::new());
    run_in(items, &places, &bin, &AtomicBool::new(false), &|event| {
        if let CleanEvent::Cleaned { result } = event {
            keeps.lock().unwrap().push(result.keep);
            if std::mem::take(&mut *first.lock().unwrap()) {
                lab.git("app", &["add", "-f", "École/node_modules/x"]);
            }
        }
    });
    assert_eq!(keeps.into_inner().unwrap(), [None, Some(Keep::Changed)]);
    assert!(lab.path("app/longdirectory/node_modules/x").exists());
    assert!(lab.path("app/école/node_modules/x").exists());
}

#[test]
fn a_link_that_took_the_place_of_a_folder_is_not_followed() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("app/node_modules/x", "x");
    lab.write("temp/claude/one/a", "x");
    let items = lab.aged();
    for (folder, moved) in [
        ("app/node_modules", "moved1"),
        ("temp/claude/one", "moved2"),
        ("copy", "moved3"),
    ] {
        fs::rename(lab.path(folder), lab.path(moved)).unwrap();
        lab.junction(folder, moved);
    }
    let bin = FakeBin::new();
    let results = lab.clean(&items, &bin);
    assert_eq!(results.len(), 3);
    for result in &results {
        assert_eq!(kept(result), stays(Keep::Changed));
    }
    assert!(lab.path("moved1/x").exists() && lab.path("moved2/a").exists());
    assert!(lab.path("moved3/package.json").exists() && bin.is_empty());
}

#[test]
fn a_file_that_arrived_just_now_with_an_old_date_is_new() {
    let lab = Lab::new();
    lab.copy("copy");
    age(&lab.root);
    // Explorer and unzip keep the date of the original. Only the creation time is now.
    for file in ["copy/assets/logo.psd", "temp/claude/one/unzipped/a"] {
        lab.write(file, "x");
        let file = File::options().write(true).open(lab.path(file));
        file.unwrap().set_modified(old()).unwrap();
    }
    let items = lab.look();
    let keeps: Vec<_> = [Kind::Copies, Kind::Temp]
        .iter()
        .map(|kind| of(&items, *kind)[0].keep)
        .collect();
    assert_eq!(keeps, [Some(Keep::Busy), Some(Keep::Busy)]);
}

// Copies

#[test]
fn a_copy_goes_to_the_bin_whole_and_only_its_packages_are_deleted() {
    let lab = Lab::new();
    for name in ["copy", "second", "missing"] {
        lab.copy(name);
    }
    fs::rename(lab.path("missing"), lab.path("elsewhere")).unwrap();
    lab.write("copy/.env", "secret");
    lab.write("copy/src/new.txt", "new");
    lab.write("copy/scratch/a/b", "12345");
    fs::create_dir_all(lab.path("copy/scratch/empty")).unwrap();
    // Not one of the folders that belong to Windows.
    lab.write("copy/Windows/tool", "x");
    lab.write("copy/node_modules/dep/index.js", "1234567890");
    lab.write("copy/tool/Cargo.toml", "");
    lab.write("copy/tool/target/debug/x", "12345");
    let mut items = lab.aged();
    let copy = find(&items, Kind::Copies, "copy");
    items.retain(|item| item.path.starts_with(&copy.path));
    assert_eq!(items.len(), 3);

    let bin = FakeBin::new();
    let results = lab.clean(&items, &bin);
    assert_eq!(results.iter().map(|result| result.freed).sum::<u64>(), 15);
    assert_eq!(kept(&results[2]), (None, 0, copy.bytes, None));
    assert_eq!(*bin.taken.lock().unwrap(), [copy.bytes]);
    assert!(!lab.path("copy").exists());
    assert_eq!(lab.set_aside(), 0);
    for (file, text) in [
        (".env", "secret"),
        ("src/new.txt", "new"),
        ("scratch/a/b", "12345"),
        ("package.json", "{}"),
        ("Windows/tool", "x"),
    ] {
        assert_eq!(
            fs::read_to_string(bin.path("$R0").join(file)).unwrap(),
            text
        );
    }
    assert!(bin.path("$R0/scratch/empty").is_dir());
    assert!(!bin.path("$R0/node_modules").exists());
    assert!(!bin.path("$R0/tool/target").exists());

    assert!(!lab.knows("copy") && lab.has_branch("copy"));
    assert!(lab.knows("second") && lab.knows("missing"));
    assert!(lab.path("second/package.json").exists());
}

#[test]
fn a_copy_of_a_bare_repository_can_go() {
    let lab = Lab::new();
    lab.git("app", &["branch", "done"]);
    lab.git("app", &["clone", "-q", "--bare", ".", "../store.git"]);
    lab.git("store.git", &["worktree", "add", "-q", "-b", "x", "../x"]);
    let mut items = lab.aged();
    items.retain(|item| item.project == "store.git");
    assert_eq!(items.len(), 2);
    for result in lab.clean(&items, &FakeBin::new()) {
        assert_eq!(result.keep, None);
    }
    let list = lab.ask("store.git", &["worktree", "list"]);
    assert_eq!(list.lines().count(), 1);
    let branches = lab.ask("store.git", &["branch", "--format=%(refname:short)"]);
    assert_eq!(branches.lines().collect::<Vec<_>>(), ["main", "x"]);
}

#[test]
fn a_copy_stays_when_its_packages_have_to() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/node_modules/x", "x");
    lab.write("copy/tool/Cargo.toml", "");
    lab.write("copy/tool/target/x", "x");
    lab.write("other/link", "x");
    let copy = find(&lab.aged(), Kind::Copies, "copy");

    set_time(&lab.path("copy/tool/target/x"), SystemTime::now());
    let result = lab.clean_one(&copy, &FakeBin::new());
    assert_eq!(kept(&result), stays(Keep::Busy));
    assert!(lab.path("copy/node_modules/x").exists());

    // A link from another folder is found by the scan, for the copy too.
    lab.junction("other/node_modules", "copy/node_modules");
    let items = lab.aged();
    for item in &items {
        let result = lab.clean_one(item, &FakeBin::new());
        if item.name.contains("target") {
            assert_eq!(result.keep, None);
        } else {
            assert_eq!(kept(&result), stays(Keep::Linked));
        }
    }
    assert!(lab.path("copy/node_modules/x").exists());
}

#[test]
fn packages_that_nobody_chose_are_never_deleted_with_a_copy() {
    let lab = Lab::new();
    lab.copy("copy");
    let copy = find(&lab.aged(), Kind::Copies, "copy");
    lab.write("copy/node_modules/x", "x");
    age(&lab.path("copy/node_modules"));
    let bin = FakeBin::new();
    assert_eq!(kept(&lab.clean_one(&copy, &bin)), stays(Keep::Changed));
    assert!(lab.path("copy/node_modules/x").exists() && bin.is_empty());
}

#[test]
fn a_copy_stays_when_the_bin_has_no_room() {
    let lab = Lab::new();
    lab.copy("copy");
    let copy = find(&lab.aged(), Kind::Copies, "copy");
    for (reason, keep) in [
        (NotMoved::Full, Keep::BinFull),
        (NotMoved::NoBin, Keep::NoBin),
    ] {
        let bin = FakeBin {
            room: Err(reason),
            ..FakeBin::new()
        };
        assert_eq!(kept(&lab.clean_one(&copy, &bin)), stays(keep));
        assert_eq!(find(&lab.look(), Kind::Copies, "copy").keep, None);
    }
}

#[test]
fn a_copy_comes_back_when_the_bin_refuses() {
    let reasons = [
        (NotMoved::Full, Keep::BinFull),
        (NotMoved::InUse, Keep::InUse),
        (NotMoved::NoBin, Keep::NoBin),
        (NotMoved::Failed, Keep::Failed),
    ];
    each(reasons, |(reason, keep)| {
        let lab = Lab::new();
        lab.copy("copy");
        lab.write("copy/.env", "x");
        let copy = find(&lab.aged(), Kind::Copies, "copy");
        let result = lab.clean_one(&copy, &FakeBin::refusing(reason));
        assert_eq!(kept(&result), stays(keep));
        assert!(lab.path("copy/.env").exists() && lab.knows("copy"));
        // Nothing else changed, so it can be cleaned right away.
        assert_eq!(lab.clean_one(&copy, &FakeBin::new()).keep, None);
    });
}

#[test]
fn a_folder_that_left_although_the_bin_failed_is_not_put_back() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("temp/claude/one/a", "x");
    let items = lab.aged();
    let bin_folder = lab.path("home/bin");
    fs::create_dir_all(&bin_folder).unwrap();
    for (kind, name) in [(Kind::Copies, "copy"), (Kind::Temp, "temp")] {
        let moved = bin_folder.join(name);
        let bin = FakeBin {
            refuse: Some(NotMoved::Failed),
            ..FakeBin::meanwhile(move |folder| fs::rename(folder, &moved).unwrap())
        };
        let item = &of(&items, kind)[0];
        let result = lab.clean_one(item, &bin);
        assert_eq!(kept(&result), stays(Keep::Failed));
        assert!(!Path::new(&item.path).exists());
    }
    // Nobody knows where the copy is, so Git does not forget it either.
    assert!(lab.knows("copy") && lab.set_aside() == 0);
    assert!(bin_folder.join("copy/package.json").exists());
}

#[test]
fn never_replaces_what_took_the_old_name() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/.env", "old");
    lab.write("temp/claude/one/a", "old");
    let items = lab.aged();
    for (item, file) in [
        (find(&items, Kind::Copies, "copy"), ".env"),
        (of(&items, Kind::Temp)[0].clone(), "a"),
    ] {
        let folder = PathBuf::from(&item.path);
        let new = folder.join(file);
        let bin = FakeBin {
            refuse: Some(NotMoved::InUse),
            ..FakeBin::meanwhile(move |_| {
                fs::create_dir(&folder).unwrap();
                fs::write(folder.join("new"), "new").unwrap();
            })
        };
        let result = lab.clean_one(&item, &bin);
        assert_eq!(result.keep, Some(Keep::InUse));
        let left = PathBuf::from(result.left.unwrap());
        assert_eq!(left, PathBuf::from(format!("{} (ByteBroom)", item.path)));
        assert_eq!(fs::read_to_string(left.join(file)).unwrap(), "old");
        assert!(!new.exists() && new.with_file_name("new").exists());
    }
}

#[test]
fn says_so_when_git_does_not_forget_the_copy() {
    // Locked in the last moment, or something new in the old place.
    for lock in [true, false] {
        let lab = Lab::new();
        lab.copy("copy");
        let copy = find(&lab.aged(), Kind::Copies, "copy");
        let (app, path) = (lab.path("app"), lab.path("copy"));
        let bin = FakeBin::meanwhile(move |_| {
            if lock {
                let locked = Command::new("git")
                    .args(["worktree", "lock", "../copy"])
                    .current_dir(&app)
                    .status();
                assert!(locked.unwrap().success());
            } else {
                fs::create_dir(&path).unwrap();
            }
        });
        let result = lab.clean_one(&copy, &bin);
        let expected = (Some(Keep::Refused), 0, copy.bytes, None);
        assert_eq!(kept(&result), expected);
        assert!(bin.path("$R0/package.json").exists() && lab.knows("copy"));
        assert_eq!(lab.path("copy").exists(), !lock);
    }
}

#[test]
fn keeps_a_copy_whose_history_log_alone_remembers_a_commit() {
    let lab = Lab::new();
    lab.git("app", &["worktree", "add", "-q", "--detach", "../copy"]);
    lab.write("copy/work.txt", "work");
    lab.commit("copy");
    let commit = lab.ask("copy", &["rev-parse", "HEAD"]);
    lab.git("copy", &["checkout", "-q", "--detach", "main"]);
    // As long as the copy is there, Git keeps the commit.
    lab.git("app", &["gc", "-q", "--prune=now"]);
    assert!(lab.try_git("app", &["cat-file", "-e", commit.trim()]));

    let copy = find(&lab.aged(), Kind::Copies, "copy");
    lab.clean_one(&copy, &FakeBin::new());
    lab.git("app", &["gc", "-q", "--prune=now"]);
    assert!(lab.try_git("app", &["cat-file", "-e", commit.trim()]));
}

// In use

#[test]
fn everything_a_program_uses_stays_as_it_was() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/src/open", "x");
    lab.write("app/node_modules/dep/open", "x");
    lab.write("temp/claude/one/open", "x");
    let items = lab.aged();
    assert_eq!(items.len(), 3);
    let files = [
        "copy/src/open",
        "app/node_modules/dep/open",
        "temp/claude/one/open",
    ];

    let open = files.map(|file| File::open(lab.path(file)).unwrap());
    let bin = FakeBin::new();
    for result in lab.clean(&items, &bin) {
        assert_eq!(kept(&result), stays(Keep::InUse));
    }
    drop(open);

    let folders = files.map(|file| lab.path(file).parent().unwrap().to_path_buf());
    let mut working = folders.map(|folder| {
        let command = &mut Command::new("ping");
        let command = command.args(["-n", "60", "127.0.0.1"]).current_dir(folder);
        command.stdout(Stdio::null()).spawn().unwrap()
    });
    // Until the programs really run.
    std::thread::sleep(Duration::from_secs(1));
    let results = lab.clean(&items, &bin);
    for program in &mut working {
        program.kill().unwrap();
        program.wait().unwrap();
    }
    for result in &results {
        assert_eq!(kept(result), stays(Keep::InUse));
    }

    assert!(bin.is_empty() && lab.knows("copy"));
    assert!(files.iter().all(|file| lab.path(file).exists()));
    assert_eq!(
        items.iter().map(|item| &item.path).collect::<HashSet<_>>(),
        lab.look().iter().map(|item| &item.path).collect()
    );
    for result in lab.clean(&items, &bin) {
        assert_eq!(result.keep, None);
    }
}

#[test]
fn a_program_that_runs_from_a_folder_keeps_it() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("app/Cargo.toml", "");
    let programs = [
        "app/target/release/app.exe",
        "copy/tools/app.exe",
        "temp/claude/one/app.exe",
    ];
    for program in programs {
        lab.write(program, "");
        fs::copy(r"C:\Windows\System32\PING.EXE", lab.path(program)).unwrap();
    }
    lab.write("app/target/release/data", "x");
    lab.commit("app");
    lab.commit("copy");
    let items = lab.aged();
    assert_eq!(items.len(), 3);

    let mut running = programs.map(|program| {
        let mut command = Command::new(lab.path(program));
        let command = command.args(["-n", "60", "127.0.0.1"]).current_dir(r"C:\");
        command.stdout(Stdio::null()).spawn().unwrap()
    });
    std::thread::sleep(Duration::from_secs(1));
    let results = lab.clean(&items, &FakeBin::new());
    let mut ran = Vec::new();
    for program in &mut running {
        ran.push(program.try_wait().unwrap().is_none());
        program.kill().unwrap();
        program.wait().unwrap();
    }
    assert_eq!(ran, [true; 3]);
    for result in &results {
        assert_eq!(kept(result), stays(Keep::InUse));
    }
    assert!(lab.path("app/target/release/data").exists());
}

// Packages

#[test]
fn a_link_to_a_whole_project_keeps_its_packages() {
    let lab = Lab::new();
    lab.write("app/node_modules/x", "x");
    // What `npm link` makes, so that a tool runs from its project.
    lab.write("npm/node_modules/other/x", "x");
    lab.junction("npm/node_modules/app", "app");
    // A copy inside the project is another checkout, and nothing leads there.
    lab.copy("app/scratch/copy");
    lab.write("app/scratch/copy/node_modules/x", "x");
    let packages = of(&lab.aged(), Kind::Packages);
    let keep = |copy: bool| {
        let mut packages = packages.iter();
        packages
            .find(|item| item.copy.is_some() == copy)
            .unwrap()
            .keep
    };
    assert_eq!((keep(false), keep(true)), (Some(Keep::Linked), None));
}

/// Hours can pass between the scan and the cleanup.
#[test]
fn an_old_list_learns_about_new_links() {
    let lab = Lab::new();
    lab.write("app/node_modules/x", "x");
    lab.copy("copy");
    lab.copy("other-copy");
    lab.write("temp/claude/one/a", "x");
    let mut items = lab.aged();
    assert_eq!(items.len(), 4);
    assert!(items.iter().all(|item| item.keep.is_none()));

    // What an AI app does for a new copy, so that it needs no packages of its own.
    lab.project("new");
    lab.junction("new/node_modules", "app/node_modules");
    lab.junction("new/tool", "copy");
    let roots = std::slice::from_ref(&lab.root);
    let looked = Mutex::new(Vec::new());
    look_again(&mut items, roots, &AtomicBool::new(false), &|event| {
        looked.lock().unwrap().push(event);
    });
    let looked = looked.into_inner().unwrap();
    assert!(matches!(
        looked[..],
        [
            ..,
            CleanEvent::Looking { folders: 10.. },
            CleanEvent::Looked
        ]
    ));

    let bin = FakeBin::new();
    let stayed: Vec<_> = lab
        .clean(&items, &bin)
        .iter()
        .map(|result| result.keep)
        .collect();
    let linked = stayed.iter().filter(|keep| **keep == Some(Keep::Linked));
    assert_eq!((stayed.len(), linked.count()), (4, 2), "{stayed:?}");
    assert!(lab.path("app/node_modules/x").exists() && lab.path("copy").exists());
    assert!(!lab.path("other-copy").exists() && !lab.path("temp/claude/one").exists());
}

/// Such as a folder around it that Windows does not let anybody list any more.
#[test]
fn what_the_second_look_cannot_find_stays() {
    let lab = Lab::new();
    lab.write("app/node_modules/x", "x");
    lab.project("gone");
    lab.write("gone/node_modules/x", "x");
    let mut items = lab.aged();
    assert_eq!(items.len(), 2);
    fs::remove_dir_all(lab.path("gone/node_modules")).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let roots = [elsewhere.path().to_path_buf()];
    look_again(&mut items, &roots, &AtomicBool::new(false), &|_| {});
    let keep = |project: &str| {
        let item = items.iter().find(|item| item.project == project);
        item.unwrap().keep
    };
    // Somebody else deleted the other one, so there is nothing to protect.
    assert_eq!((keep("app"), keep("gone")), (Some(Keep::Unchecked), None));
}

#[test]
fn a_stop_during_the_second_look_cleans_nothing() {
    let lab = Lab::new();
    lab.write("app/node_modules/x", "x");
    let mut items = lab.aged();
    let roots = std::slice::from_ref(&lab.root);
    let stop = AtomicBool::new(true);
    let looked = Mutex::new(Vec::new());
    look_again(&mut items, roots, &stop, &|event| {
        looked.lock().unwrap().push(event);
    });
    // Only the root was waiting, and nobody read it.
    let looked = looked.into_inner().unwrap();
    assert_eq!(
        looked,
        [CleanEvent::Looking { folders: 1 }, CleanEvent::Looked]
    );
    assert!(lab.clean_until(&items, &FakeBin::new(), &stop).is_empty());
    assert!(lab.path("app/node_modules/x").exists());
}

#[test]
fn packages_stay_when_somebody_worked_in_the_project_after_the_scan() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "node_modules/\n.next/\n");
    lab.commit("app");
    lab.write("app/node_modules/x", "x");
    lab.write("app/.next/x", "x");
    age(&lab.root);
    // The newest file of the project. The rest gets older when it goes, and that is no change.
    let later = old() + Duration::from_secs(60);
    set_time(&lab.path("app/.next/x"), later);
    let items = lab.look();
    let [next, modules] = [".next", "node_modules"].map(|name| find(&items, Kind::Packages, name));
    let bin = FakeBin::new();
    assert_eq!(lab.clean_one(&next, &bin).keep, None);

    // Long enough ago that nothing seems busy.
    lab.write("app/main.js", "x");
    set_time(&lab.path("app/main.js"), later + Duration::from_secs(60));
    let result = lab.clean_one(&modules, &bin);
    assert_eq!(kept(&result), stays(Keep::Changed));
    fs::remove_file(lab.path("app/main.js")).unwrap();
    assert_eq!(lab.clean_one(&modules, &bin).keep, None);
}

#[test]
fn packages_are_as_new_as_the_build_beside_them() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "node_modules/\n.next/\n");
    lab.commit("app");
    lab.write("app/node_modules/x", "x");
    lab.write("app/.next/x", "x");
    age(&lab.root);
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    set_time(&lab.path("app/.next/x"), hour_ago);
    let packages = find(&lab.look(), Kind::Packages, "node_modules");
    let day_ago = hour_ago - Duration::from_secs(86_400);
    let day_ago = day_ago.duration_since(UNIX_EPOCH).unwrap().as_millis();
    let changed = packages.last_changed.max(packages.project_changed);
    assert!(u128::from(changed.unwrap()) > day_ago);
}

#[test]
fn deletes_read_only_files_and_long_paths_but_nothing_behind_a_link() {
    let lab = Lab::new();
    lab.write("app/node_modules/dep/read-only", "12345");
    lab.write("outside/file", "x");
    lab.junction("app/node_modules/link", "outside");
    lab.junction("app/node_modules/broken", "nowhere");
    let long_folder = long(&lab.path("app/node_modules"))
        .join("a".repeat(150))
        .join("b".repeat(150));
    fs::create_dir_all(&long_folder).unwrap();
    fs::write(long_folder.join("deep"), "12345").unwrap();
    // Only this form can have such a name.
    fs::write(long_folder.join("dot."), "12345").unwrap();
    let items = lab.aged();
    for path in ["dep/read-only", "dep"] {
        let path = lab.path("app/node_modules").join(path);
        let mut rights = fs::metadata(&path).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(path, rights).unwrap();
    }
    let packages = find(&items, Kind::Packages, "node_modules");
    let result = lab.clean_one(&packages, &FakeBin::new());
    assert_eq!(kept(&result), (None, 15, 0, None));
    assert!(!lab.path("app/node_modules").exists());
    assert!(lab.path("outside/file").exists());
    assert!(lab.path("app/package.json").exists());
}

#[test]
fn packages_that_went_away_are_gone() {
    let lab = Lab::new();
    lab.write("app/node_modules/x", "x");
    let packages = find(&lab.aged(), Kind::Packages, "node_modules");
    fs::remove_dir_all(lab.path("app/node_modules")).unwrap();
    let result = lab.clean_one(&packages, &FakeBin::new());
    assert_eq!(kept(&result), (None, 0, 0, None));

    // The whole project can also just be somewhere else.
    fs::rename(lab.path("app"), lab.path("moved")).unwrap();
    let result = lab.clean_one(&packages, &FakeBin::new());
    assert_eq!(kept(&result), stays(Keep::Changed));
}

pub(crate) fn rights(path: &Path, change: &[&str]) {
    let changed = Command::new("icacls").arg(path).args(change).output();
    assert!(changed.unwrap().status.success());
}

#[test]
fn a_partial_failure_reports_what_really_went() {
    let lab = Lab::new();
    lab.copy("copy");
    for project in ["app", "copy"] {
        lab.write(&format!("{project}/node_modules/dep/gone"), "12345");
        lab.write(&format!("{project}/node_modules/dep/stuck"), "123");
    }
    let items = lab.aged();
    let everyone = "*S-1-1-0:";
    let stuck = ["app", "copy"].map(|project| lab.path(project).join("node_modules/dep"));
    for folder in &stuck {
        rights(folder, &["/deny", &format!("{everyone}(DC)")]);
        let file = folder.join("stuck");
        rights(&file, &["/deny", &format!("{everyone}(DE)")]);
    }
    let bin = FakeBin::new();
    let results = lab.clean(&items, &bin);
    let after = lab.look();
    for folder in &stuck {
        rights(folder, &["/reset", "/T"]);
    }

    for result in &results[..2] {
        assert_eq!(kept(result), (Some(Keep::Failed), 5, 0, None));
    }
    // The copy stays for the same reason.
    assert_eq!(kept(&results[2]), stays(Keep::Failed));
    assert!(bin.is_empty() && lab.knows("copy"));
    for folder in &stuck {
        assert!(folder.join("stuck").exists() && !folder.join("gone").exists());
    }
    let left = of(&after, Kind::Packages);
    assert_eq!(left.iter().map(|item| item.bytes).sum::<u64>(), 6);
}

#[test]
fn what_is_left_of_packages_still_counts_as_packages() {
    let lab = Lab::new();
    lab.write("app/pyproject.toml", "");
    lab.write("app/.venv/pyvenv.cfg", "x");
    lab.write("app/.venv/.gitignore", "*");
    lab.write("app/.venv/a-file", "12345");
    lab.write("app/.venv/Lib/open", "123");
    lab.commit("app");
    let venv = lab.path("app/.venv");
    let open = File::options()
        .read(true)
        .share_mode(1)
        .open(venv.join("Lib/open"));
    let deleted = delete(&venv);
    drop(open.unwrap());
    let expected = delete::Deleted {
        bytes: 5,
        all: false,
    };
    assert_eq!(deleted, expected);
    let rest = find(&lab.aged(), Kind::Packages, ".venv");
    assert_eq!((rest.bytes, rest.keep), (5, None));
    let result = lab.clean_one(&rest, &FakeBin::new());
    assert_eq!(kept(&result), (None, 5, 0, None));
}

// Temporary files

#[test]
fn temporary_files_go_to_the_bin_and_t3_gets_empty_folders_back() {
    let lab = Lab::new();
    lab.write("temp/claude/one/deep/a", "x");
    lab.write("home/.t3/userdata/logs/a.log", "x");
    lab.write("home/.t3/userdata/browser-artifacts/a.png", "x");
    let items = lab.aged();
    assert_eq!(items.len(), 3);
    let bin = FakeBin::new();
    for result in lab.clean(&items, &bin) {
        assert_eq!(kept(&result), (None, 0, 1, None));
    }
    assert_eq!(bin.taken.lock().unwrap().len(), 3);
    assert!(!lab.path("temp/claude/one").exists());
    for name in ["logs", "browser-artifacts"] {
        let folder = lab.path("home/.t3/userdata").join(name);
        assert_eq!(fs::read_dir(folder).unwrap().count(), 0, "{name}");
    }
}

#[test]
fn a_temporary_folder_that_changed_after_the_scan_stays() {
    type Change = fn(&Lab);
    let changes: [(&str, Keep, Change); 7] = [
        ("new file", Keep::Changed, |lab| {
            lab.write("temp/claude/one/new", "");
            set_time(&lab.path("temp/claude/one/new"), old());
        }),
        ("edited file", Keep::Changed, |lab| {
            let file = lab.path("temp/claude/one/a");
            set_time(&file, old() + Duration::from_secs(1));
        }),
        ("busy", Keep::Busy, |lab| {
            lab.write("temp/claude/one/a", "x")
        }),
        ("gone", Keep::Changed, |lab| {
            fs::remove_dir_all(lab.path("temp/claude/one")).unwrap();
        }),
        ("project inside", Keep::InnerProject, |lab| {
            lab.git("temp/claude/one", &["init", "-q", "deep/inner"]);
        }),
        ("bare project inside", Keep::InnerProject, |lab| {
            lab.git("temp/claude/one", &["init", "-q", "--bare", "Windows"]);
        }),
        ("project above", Keep::InnerProject, |lab| {
            lab.git("temp", &["init", "-q"]);
        }),
    ];
    each(changes, |(name, keep, change)| {
        let lab = Lab::new();
        lab.write("temp/claude/one/a", "x");
        let item = find(&lab.aged(), Kind::Temp, "one");
        change(&lab);
        let bin = FakeBin::new();
        assert_eq!(kept(&lab.clean_one(&item, &bin)), stays(keep), "{name}");
        assert!(bin.is_empty());
        assert_eq!(lab.path("temp/claude/one/a").exists(), name != "gone");
    });
}

#[test]
fn a_temporary_folder_comes_back_when_the_bin_refuses() {
    let lab = Lab::new();
    lab.write("home/.t3/userdata/logs/a.log", "x");
    let item = find(&lab.aged(), Kind::Temp, "logs");
    let full = FakeBin {
        room: Err(NotMoved::Full),
        ..FakeBin::new()
    };
    assert_eq!(kept(&lab.clean_one(&item, &full)), stays(Keep::BinFull));
    let refusing = FakeBin::refusing(NotMoved::Failed);
    assert_eq!(kept(&lab.clean_one(&item, &refusing)), stays(Keep::Failed));
    assert!(lab.path("home/.t3/userdata/logs/a.log").exists());
}

#[test]
fn the_scratch_folder_of_a_running_chat_stays() {
    let lab = Lab::new();
    let chat = "0a1b2c3d-0000-4000-8000-000000000001";
    lab.write(&format!("temp/claude/one/{chat}/scratchpad/plan"), "x");
    let chat = format!("home/.claude/projects/C--app/{chat}");
    lab.write(&format!("{chat}.jsonl"), "{}");
    let scratch = of(&lab.aged(), Kind::Temp).remove(0);
    assert_eq!(scratch.keep, None);
    // Claude Code writes to the first one with every step, and to the other for a helper agent.
    for file in [".jsonl", "/subagents/agent-1.jsonl"] {
        let file = format!("{chat}{file}");
        lab.write(&file, "{}");
        assert_eq!(of(&lab.look(), Kind::Temp)[0].keep, Some(Keep::Busy));
        let result = lab.clean_one(&scratch, &FakeBin::new());
        assert_eq!(kept(&result), stays(Keep::Busy));
        set_time(&lab.path(&file), old());
    }
    assert_eq!(lab.clean_one(&scratch, &FakeBin::new()).keep, None);
}

#[test]
fn an_unknown_leftover_goes_to_the_bin_whole_and_only_if_nobody_touched_it() {
    let lab = Lab::new();
    let long_ago = SystemTime::now() - Duration::from_secs(3 * 24 * 60 * 60);
    let big = |name: &str| {
        lab.write(&format!("temp/{name}/letter.docx"), "only copy");
        lab.write(&format!("temp/{name}/data"), "");
        let data = lab.path(&format!("temp/{name}/data"));
        let file = fs::File::options().write(true).open(&data).unwrap();
        file.set_len(100 << 20).unwrap();
        drop(file);
        for file in ["letter.docx", "data"] {
            set_time(&lab.path(&format!("temp/{name}/{file}")), long_ago);
        }
    };
    big("untouched");
    big("touched");
    let items = of(&lab.look(), Kind::Temp);
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.new_files == 2));
    let yesterday = SystemTime::now() - Duration::from_secs(24 * 60 * 60);
    set_time(&lab.path("temp/touched/letter.docx"), yesterday);

    let bin = FakeBin::new();
    let mut results = lab.clean(&items, &bin);
    results.sort_by_key(|result| result.keep.is_some());
    assert_eq!(kept(&results[0]), (None, 0, items[0].bytes, None));
    assert_eq!(kept(&results[1]), stays(Keep::Changed));
    assert!(lab.path("temp/touched/letter.docx").exists());
    assert!(!lab.path("temp/untouched").exists());
    assert_eq!(bin.taken.lock().unwrap().len(), 1);
}

// Downloads of tools

const NUGET_ORG: &str = r#"{"source":"https://api.nuget.org/v3/index.json"}"#;

/// Three caches between what the same tools keep beside them.
fn tool_lab() -> Lab {
    let lab = Lab::new();
    for (path, text) in [
        ("AppData/Local/npm-cache/_cacache/content-v2/a", "x"),
        ("AppData/Local/npm-cache/_cacache/index-v5/a", "x"),
        (".gradle/caches/8.14/fileHashes/a", "x"),
        (".nuget/packages/some/1.0.0/.nupkg.metadata", NUGET_ORG),
        (".nuget/packages/some/1.0.0/lib/some.dll", "x"),
    ]
    .into_iter()
    .chain(TOOL_NEIGHBORS)
    {
        lab.write(&format!("home/{path}"), text);
    }
    lab
}

const TOOL_NEIGHBORS: [(&str, &str); 8] = [
    ("AppData/Local/npm-cache/_npx/1/node_modules/a.js", "runs"),
    ("AppData/Local/npm-cache/_update-notifier-last-checked", ""),
    (".gradle/gradle.properties", "signing.password=1"),
    (".gradle/init.d/company.gradle", "x"),
    (".gradle/caches/modules-2/files-2.1/old.jar", "x"),
    (".gradle/caches/8.14.broken/fileHashes/a", "x"),
    (
        ".nuget/packages/some/2.0.0/.nupkg.metadata",
        r#"{"source":"C:\\own"}"#,
    ),
    (".nuget/NuGet/NuGet.Config", "<password/>"),
];

#[test]
fn only_the_cache_goes_and_everything_beside_it_stays() {
    let lab = tool_lab();
    let items = of(&lab.aged(), Kind::Caches);
    let names: Vec<_> = items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["8.14", "_cacache", "some 1.0.0"]);
    let bin = FakeBin::new();
    // Tools use these all day, so more in it than at the scan is no reason to stay.
    let late = "home/AppData/Local/npm-cache/_cacache/content-v2/late";
    lab.write(late, "new");
    set_time(&lab.path(late), old());
    for result in lab.clean(&items, &bin) {
        let item = items.iter().find(|item| item.id == result.id).unwrap();
        assert_eq!((result.keep, result.left.clone()), (None, None));
        assert_eq!(result.binned, 0);
        assert!(result.freed >= item.bytes);
        assert!(!Path::new(&item.path).exists());
    }
    assert!(bin.is_empty());
    for (path, text) in TOOL_NEIGHBORS {
        let path = lab.path(&format!("home/{path}"));
        assert_eq!(fs::read_to_string(&path).unwrap(), text, "{path:?}");
    }
    for folder in [
        ".gradle/caches",
        ".nuget/packages/some",
        "AppData/Local/npm-cache",
    ] {
        let left = fs::read_dir(lab.path(&format!("home/{folder}"))).unwrap();
        let mut left = left.map(|entry| entry.unwrap().file_name());
        assert!(left.all(|name| !name.to_string_lossy().contains("ByteBroom")));
    }
}

/// Such as a folder on the PATH that leads to one version of Gradle.
#[test]
fn a_cache_that_a_link_leads_into_stays_also_in_an_old_list() {
    let lab = tool_lab();
    let mut items = lab.aged();
    lab.junction("gradle", "home/.gradle/caches/8.14/fileHashes");
    let keep = |items: &[Item]| find(items, Kind::Caches, "8.14").keep;
    assert_eq!(keep(&items), None);
    let roots = std::slice::from_ref(&lab.root);
    look_again(&mut items, roots, &AtomicBool::new(false), &|_| {});
    assert_eq!(keep(&items), Some(Keep::Linked));
    assert_eq!(find(&items, Kind::Caches, "_cacache").keep, None);
    assert_eq!(keep(&lab.look()), Some(Keep::Linked));
}

/// Somebody tracks their own changes there.
#[test]
fn a_cache_with_a_git_project_in_it_stays() {
    let lab = tool_lab();
    let package = "home/.nuget/packages/some/1.0.0";
    let before = find(&lab.aged(), Kind::Caches, "some 1.0.0");
    lab.git(package, &["init", "-q", "-b", "main"]);
    let result = lab.clean_one(&before, &FakeBin::new());
    assert_eq!(kept(&result), stays(Keep::InnerProject));
    let after = find(&lab.aged(), Kind::Caches, "some 1.0.0");
    assert_eq!(after.keep, Some(Keep::InnerProject));
}

/// npm clones packages from Git into its cache, and leaves the clone if it is stopped.
#[test]
fn a_clone_that_npm_left_does_not_keep_its_cache() {
    let lab = tool_lab();
    let temp = "home/AppData/Local/npm-cache/_cacache/tmp";
    let clone = |name: &str| {
        lab.write(&format!("{temp}/{name}/package.json"), "{}");
        lab.git(&format!("{temp}/{name}"), &["init", "-q", "-b", "main"]);
        age(&lab.path(&format!("{temp}/{name}/.git")));
    };
    clone("git-clone1TMGDC");
    clone("git-clone1TMGDC/inner");
    let free = find(&lab.aged(), Kind::Caches, "_cacache");
    assert_eq!(free.keep, None);
    clone("own");
    let kept = find(&lab.aged(), Kind::Caches, "_cacache");
    assert_eq!(kept.keep, Some(Keep::InnerProject));
    assert_eq!(
        lab.clean_one(&free, &FakeBin::new()).keep,
        Some(Keep::InnerProject)
    );

    fs::remove_dir_all(lab.path(&format!("{temp}/own"))).unwrap();
    assert_eq!(lab.clean_one(&free, &FakeBin::new()).keep, None);
}

#[test]
fn a_cache_stays_when_a_tool_uses_it_or_it_is_something_else_now() {
    type Change = fn(&Lab) -> Option<fs::File>;
    let cache = "home/.gradle/caches/8.14";
    let changes: [(&str, Keep, Change); 5] = [
        ("busy", Keep::Busy, |lab| {
            lab.write("home/.gradle/caches/8.14/fileHashes/lock", "");
            None
        }),
        ("open", Keep::InUse, |lab| {
            let file = lab.path("home/.gradle/caches/8.14/fileHashes/a");
            Some(fs::File::open(file).unwrap())
        }),
        ("no cache", Keep::Changed, |lab| {
            let hashes = lab.path("home/.gradle/caches/8.14/fileHashes");
            fs::rename(&hashes, hashes.with_file_name("own")).unwrap();
            None
        }),
        ("gone", Keep::Changed, |lab| {
            fs::remove_dir_all(lab.path("home/.gradle/caches/8.14")).unwrap();
            None
        }),
        ("link", Keep::Changed, |lab| {
            let cache = lab.path("home/.gradle/caches/8.14");
            fs::rename(&cache, lab.path("elsewhere")).unwrap();
            lab.junction("home/.gradle/caches/8.14", "elsewhere");
            None
        }),
    ];
    each(changes, |(name, keep, change)| {
        let lab = tool_lab();
        let item = find(&lab.aged(), Kind::Caches, "8.14");
        let held = change(&lab);
        let result = lab.clean_one(&item, &FakeBin::new());
        assert_eq!(kept(&result), stays(keep), "{name}");
        drop(held);
        let count = |path: &str| walk_files(&lab.path(path));
        match name {
            "gone" => {}
            "link" => assert_eq!(count("elsewhere"), 1),
            "busy" => assert_eq!(count(cache), 2),
            _ => assert_eq!(count(cache), 1, "{name}"),
        }
    });
}

fn walk_files(folder: &Path) -> u32 {
    crate::walk::measure(folder, &Default::default()).files
}

// Branches

#[test]
fn only_a_branch_that_is_still_finished_goes() {
    let lab = Lab::new();
    for name in ["done", "grown", "used"] {
        lab.git("app", &["branch", name]);
    }
    let items = of(&lab.aged(), Kind::Branches);
    assert_eq!(items.len(), 3);
    lab.git("app", &["worktree", "add", "-q", "../copy", "used"]);
    lab.git("app", &["checkout", "-q", "grown"]);
    lab.commit("app");
    lab.git("app", &["checkout", "-q", "main"]);

    let results = lab.clean(&items, &FakeBin::new());
    let keeps: Vec<_> = results.iter().map(|result| result.keep).collect();
    assert_eq!(keeps, [None, Some(Keep::Changed), Some(Keep::Changed)]);
    let freed: Vec<_> = results.iter().map(|result| result.freed).collect();
    assert!(items[0].bytes > 0);
    assert_eq!(freed, [items[0].bytes, 0, 0]);
    assert!(!lab.has_branch("done"));
    assert!(lab.has_branch("grown") && lab.has_branch("used"));
}

#[test]
fn a_branch_stays_when_git_refuses() {
    let lab = Lab::new();
    lab.commit("app");
    lab.git("app", &["branch", "done"]);
    // Finished, but `git branch -d` compares with what is checked out.
    lab.git("app", &["checkout", "-q", "--detach", "HEAD~"]);
    let done = find(&lab.aged(), Kind::Branches, "done");
    let result = lab.clean_one(&done, &FakeBin::new());
    assert_eq!(kept(&result), stays(Keep::Refused));
    assert!(lab.has_branch("done"));
}

#[test]
fn a_main_branch_is_never_a_finished_one() {
    let lab = Lab::new();
    lab.git("app", &["checkout", "-q", "-b", "develop"]);
    lab.commit("app");
    lab.git("app", &["clone", "-q", ".", "../clone"]);
    lab.git("clone", &["branch", "main", "origin/main"]);
    for name in ["master", "trunk", "done"] {
        lab.git("clone", &["branch", name]);
    }
    let mut branches = of(&lab.aged(), Kind::Branches);
    branches.retain(|branch| branch.project == "clone");
    let names: Vec<_> = branches.iter().map(|branch| &branch.name).collect();
    assert_eq!(names, ["done"]);
}

// Several items

#[test]
fn cleans_a_whole_project_in_one_run() {
    let lab = Lab::new();
    for name in ["one", "two"] {
        lab.copy(name);
        lab.write(&format!("{name}/node_modules/x"), "12345");
        lab.write(&format!("{name}/scratch/try/package.json"), "{}");
        lab.write(&format!("{name}/scratch/try/node_modules/x"), "12345");
    }
    lab.git("app", &["branch", "done"]);
    let mut items = lab.aged();
    items.sort_by_key(|item| std::cmp::Reverse(item.id));
    assert_eq!(items.len(), 7);
    let all: Vec<_> = items.iter().chain(&items).cloned().collect();

    let bin = FakeBin::new();
    let results = lab.clean(&all, &bin);
    // The same number twice is one item.
    assert_eq!(results.len(), 7);
    assert!(results.iter().all(|result| result.keep.is_none()));
    let branch = find(&items, Kind::Branches, "done").bytes;
    let freed: u64 = results.iter().map(|result| result.freed).sum();
    assert_eq!(freed, 20 + branch);
    assert_eq!(bin.taken.lock().unwrap().len(), 2);
    // The copies' branches stay, and now nothing uses them.
    let after = lab.look();
    assert_eq!(after.len(), 2);
    assert_eq!(of(&after, Kind::Branches).len(), 2);

    // Asked again with the same old answer, nothing else happens.
    for (item, result) in in_order(items).iter().zip(lab.clean(&all, &bin)) {
        let gone = item.kind == Kind::Packages && item.copy.is_none();
        assert_eq!(result.keep.is_none(), gone);
        assert_eq!((result.freed, result.binned), (0, 0));
    }
}

#[test]
fn stops_after_the_current_item() {
    let lab = Lab::new();
    lab.write("temp/claude/one/a", "x");
    lab.write("temp/claude/two/a", "x");
    let items = lab.aged();
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let bin = FakeBin::meanwhile({
        let stop = stop.clone();
        move |_| stop.store(true, Relaxed)
    });
    let results = lab.clean_until(&items, &bin, &stop);
    assert_eq!(results.len(), 1);
    assert_eq!(kept(&results[0]), (None, 0, 1, None));
    assert_eq!(lab.look().len(), 1);
}

#[test]
fn never_touches_chats_or_what_has_to_stay() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("app/node_modules/x", "x");
    lab.write("temp/claude/one/a", "x");
    let items = lab.aged();
    assert_eq!(items.len(), 3);
    let bin = FakeBin::new();
    for item in &items {
        let kept_item = Item {
            keep: Some(Keep::Linked),
            ..item.clone()
        };
        let result = lab.clean_one(&kept_item, &bin);
        assert_eq!(kept(&result), stays(Keep::Linked));
        let chat = Item {
            kind: Kind::Chats,
            ..item.clone()
        };
        let result = lab.clean_one(&chat, &bin);
        assert_eq!(kept(&result), stays(Keep::OnlyInApp));
    }
    assert!(bin.is_empty());
    // A scan reports its items in any order.
    for kind in [Kind::Copies, Kind::Packages, Kind::Temp] {
        let seen = |items: &[Item]| of(items, kind).pop().map(|item| Item { id: 0, ..item });
        assert_eq!(seen(&lab.look()), seen(&items));
    }
}

#[test]
fn never_runs_a_hook_or_a_configured_program() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.git("app", &["branch", "done"]);
    lab.git("app", &["branch", "proof"]);
    let marker = lab.path("marker");
    lab.trap("copy", &marker);
    let run = format!(
        "echo ran >> '{}'",
        marker.to_str().unwrap().replace('\\', "/")
    );
    for event in [
        "reference-transaction",
        "post-checkout",
        "post-index-change",
    ] {
        let hook = format!("#!/bin/sh\n{run}\n");
        lab.write(&format!("app/.git/hooks/{event}"), &hook);
        lab.git("app", &["config", &format!("hook.a.{event}.event"), event]);
        lab.git("app", &["config", &format!("hook.a.{event}.command"), &run]);
    }
    // Setting the traps already sprang some.
    let _ = fs::remove_file(&marker);
    let mut items = lab.aged();
    items.retain(|item| item.name != "proof");
    assert_eq!(items.len(), 2);
    for result in lab.clean(&items, &FakeBin::new()) {
        assert_eq!(result.keep, None);
    }
    assert!(!marker.exists());
    // Each of the two traps works by itself.
    lab.try_git("app", &["-c", "core.hooksPath=/dev/null", "branch", "a"]);
    assert!(marker.exists());
    fs::remove_file(&marker).unwrap();
    lab.git(
        "app",
        &["config", "--remove-section", "hook.a.reference-transaction"],
    );
    lab.try_git("app", &["branch", "b"]);
    assert!(marker.exists());
}

// Downloads

#[test]
fn downloads_go_to_the_bin_under_their_own_names() {
    let lab = Lab::new();
    lab.write("downloads/setup.exe", "x");
    lab.write("downloads/page.html", "x");
    lab.write("downloads/page_files/a", "xx");
    lab.write("downloads/page_files/sub/b", "xx");
    lab.write("downloads/other", "x");
    let mut items = lab.aged();
    assert_eq!(items.len(), 4);
    items.retain(|item| item.name != "other" && item.name != "page_files");

    let bin = FakeBin::new();
    for result in lab.clean(&items, &bin) {
        assert_eq!(kept(&result), (None, 0, 1, None));
    }
    // What belongs to a page is a thing of its own, and nobody chose it.
    assert!(lab.path("downloads/page_files/sub/b").exists());
    assert!(lab.path("downloads/other").exists());
    let folder = find(&lab.look(), Kind::Downloads, "page_files");
    assert_eq!(kept(&lab.clean_one(&folder, &bin)), (None, 0, 4, None));

    let mut seen: Vec<_> = bin
        .folder
        .items()
        .iter()
        .map(|item| Path::new(&item.project_path).join(&item.name))
        .collect();
    seen.sort();
    let wanted = ["page.html", "page_files", "setup.exe"];
    let wanted = wanted.map(|name| lab.path("downloads").join(name));
    assert_eq!(seen, wanted);
}

#[test]
fn a_download_that_changed_after_the_scan_stays() {
    type Change = fn(&Lab);
    let changes: [(&str, &str, Keep, Change); 9] = [
        ("all of it is a link now", "a.zip", Keep::Changed, |lab| {
            patiently(|| fs::rename(lab.path("downloads"), lab.path("moved"))).unwrap();
            lab.junction("downloads", "moved");
        }),
        ("gone", "a.zip", Keep::Changed, |lab| {
            patiently(|| fs::remove_file(lab.path("downloads/a.zip"))).unwrap();
        }),
        ("another size", "a.zip", Keep::Changed, |lab| {
            lab.write("downloads/a.zip", "xy");
            set_time(&lab.path("downloads/a.zip"), old());
        }),
        ("another date", "a.zip", Keep::Changed, |lab| {
            let later = old() + Duration::from_secs(1);
            set_time(&lab.path("downloads/a.zip"), later);
        }),
        ("written just now", "a.zip", Keep::Busy, |lab| {
            lab.write("downloads/a.zip", "y");
        }),
        ("a folder now", "a.zip", Keep::Changed, |lab| {
            patiently(|| fs::remove_file(lab.path("downloads/a.zip"))).unwrap();
            lab.write("downloads/a.zip/a", "x");
            set_time(&lab.path("downloads/a.zip/a"), old());
        }),
        ("a link now", "folder", Keep::Changed, |lab| {
            patiently(|| fs::rename(lab.path("downloads/folder"), lab.path("moved"))).unwrap();
            lab.junction("downloads/folder", "moved");
        }),
        ("new empty file", "folder", Keep::Changed, |lab| {
            lab.write("downloads/folder/new", "");
            set_time(&lab.path("downloads/folder/new"), old());
        }),
        ("a Git project now", "folder", Keep::InnerProject, |lab| {
            lab.git("downloads/folder", &["init", "-q", "inner"]);
        }),
    ];
    each(changes, |(case, name, keep, change)| {
        let lab = Lab::new();
        lab.write("downloads/a.zip", "x");
        lab.write("downloads/folder/a", "x");
        let item = find(&lab.aged(), Kind::Downloads, name);
        assert_eq!(item.keep, None);
        change(&lab);
        let bin = FakeBin::new();
        assert_eq!(kept(&lab.clean_one(&item, &bin)), stays(keep), "{case}");
        assert!(bin.is_empty(), "{case}");
    });
}

#[test]
fn a_download_stays_when_the_bin_cannot_take_it() {
    for (reason, keep) in [
        (NotMoved::Full, Keep::BinFull),
        (NotMoved::NoBin, Keep::NoBin),
        (NotMoved::InUse, Keep::InUse),
        (NotMoved::Failed, Keep::Failed),
    ] {
        let lab = Lab::new();
        lab.write("downloads/a.zip", "x");
        let item = find(&lab.aged(), Kind::Downloads, "a.zip");
        let no_room = FakeBin {
            room: Err(reason),
            ..FakeBin::new()
        };
        for bin in [no_room, FakeBin::refusing(reason)] {
            assert_eq!(kept(&lab.clean_one(&item, &bin)), stays(keep));
            assert!(lab.path("downloads/a.zip").exists());
        }
    }
}

/// Looking for running programs in a big folder takes a while.
#[test]
fn a_download_that_changes_during_the_other_checks_stays() {
    let lab = Lab::new();
    lab.write("downloads/a.zip", "x");
    let item = find(&lab.aged(), Kind::Downloads, "a.zip");
    let bin = FakeBin::busy(|path| fs::write(path, "y").unwrap());
    assert_eq!(kept(&lab.clean_one(&item, &bin)), stays(Keep::Busy));
    assert!(bin.is_empty());
}

#[test]
fn a_program_that_runs_from_downloads_stays() {
    let lab = Lab::new();
    let programs = ["downloads/tool.exe", "downloads/unpacked/bin/tool.exe"];
    for program in programs {
        lab.write(program, "");
        fs::copy(r"C:\Windows\System32\PING.EXE", lab.path(program)).unwrap();
    }
    let items = lab.aged();
    assert_eq!(items.len(), 2);
    let mut running = programs.map(|program| {
        let mut command = Command::new(lab.path(program));
        let command = command.args(["-n", "60", "127.0.0.1"]).current_dir(r"C:\");
        command.stdout(Stdio::null()).spawn().unwrap()
    });
    std::thread::sleep(Duration::from_secs(1));
    let bin = FakeBin::new();
    let results = lab.clean(&items, &bin);
    for program in &mut running {
        assert!(program.try_wait().unwrap().is_none());
        program.kill().unwrap();
        program.wait().unwrap();
    }
    for result in &results {
        assert_eq!(kept(result), stays(Keep::InUse));
    }
    assert!(bin.is_empty());
}

#[test]
fn a_copy_in_downloads_is_one_item() {
    let lab = Lab::new();
    lab.write("downloads/app-copy/a", "x");
    fs::remove_dir_all(lab.path("downloads/app-copy")).unwrap();
    lab.copy("downloads/app-copy");
    lab.project("downloads/clone");
    lab.write("downloads/clone/node_modules/x", "x");
    let items = lab.aged();
    let seen: Vec<_> = items
        .iter()
        .map(|item| (item.kind, item.name.as_str(), item.keep))
        .collect();
    assert_eq!(seen.len(), 3, "{seen:?}");
    for wanted in [
        (Kind::Copies, "downloads-app-copy", None),
        (Kind::Packages, "node_modules", None),
        (Kind::Downloads, "clone", Some(Keep::InnerProject)),
    ] {
        assert!(seen.contains(&wanted), "{seen:?}");
    }
}

// The Recycle Bin

/// Deletes things that are in the bin already. Nothing else is there to clean.
fn empty(bin: &FakeBin, items: &[Item]) -> (Vec<Cleaned>, Vec<Item>) {
    let places = Places {
        home: bin.path("no-home"),
        temp: bin.path("no-temp"),
        downloads: None,
        bins: bin.folder.bins.clone(),
        ..Places::default()
    };
    clean_with(items, &places, bin, &AtomicBool::new(false))
}

fn names(bin: &FakeBin) -> Vec<String> {
    let entries = fs::read_dir(bin.path("")).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A film, a folder with two files, and something that nobody chooses.
fn filled() -> FakeBin {
    let bin = FakeBin::new();
    bin.folder.note("AAAAAA.mp4", r"C:\videos\film.mp4");
    bin.folder.file("$RAAAAAA.mp4", &[7; 1000]);
    bin.folder.note("BBBBBB", r"C:\work\folder");
    bin.folder.file("$RBBBBBB/a", &[7; 100]);
    bin.folder.file("$RBBBBBB/sub/b", &[7; 10]);
    bin.folder.note("ZZZZZZ", r"C:\work\other");
    bin.folder.file("$RZZZZZZ", b"x");
    bin
}

#[test]
fn deletes_from_the_bin_only_what_was_chosen() {
    let bin = filled();
    let items = bin.folder.items();
    let (results, left) = empty(&bin, &items[..2]);
    let results: Vec<_> = results.iter().map(kept).collect();
    assert_eq!(results, [(None, 1000, 0, None), (None, 110, 0, None)]);
    assert_eq!(names(&bin), ["$IZZZZZZ", "$RZZZZZZ"]);
    // The rest gets a new number, so an old one never means something else.
    let [other] = &left[..] else {
        panic!("{left:?}");
    };
    assert_eq!((&other.name, &other.path), (&items[2].name, &items[2].path));
    assert_ne!(other.id, items[2].id);
}

/// Whoever writes to a file makes it the newest one. Files of a test can be from the same moment.
fn later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(60)
}

#[test]
fn what_changed_in_the_bin_since_the_scan_stays() {
    type Change = fn(&FakeBin);
    let changes: [(&str, Change); 13] = [
        ("a file with other content", |bin| {
            set_time(&bin.path("$RAAAAAA.mp4"), later());
        }),
        ("other content in it", |bin| {
            set_time(&bin.path("$RBBBBBB/sub/b"), later());
        }),
        ("a file with another size", |bin| {
            bin.folder.file("$RAAAAAA.mp4", &[7; 999]);
        }),
        ("a file with another old name", |bin| {
            bin.folder.note("AAAAAA.mp4", r"C:\videos\film2.mp4");
        }),
        ("a file with another old folder", |bin| {
            bin.folder.note("AAAAAA.mp4", r"D:\videos\film.mp4");
        }),
        ("a file without a note", |bin| {
            patiently(|| fs::remove_file(bin.path("$IAAAAAA.mp4"))).unwrap();
        }),
        ("restored", |bin| {
            patiently(|| fs::rename(bin.path("$RBBBBBB"), bin.path("../restored"))).unwrap();
            patiently(|| fs::rename(bin.path("../restored"), bin.path("elsewhere"))).unwrap();
        }),
        ("another old path", |bin| {
            bin.folder.note("BBBBBB", r"C:\work\folder2");
        }),
        ("another old folder", |bin| {
            bin.folder.note("BBBBBB", r"D:\work\folder");
        }),
        ("another time", |bin| {
            let mut note = fs::read(bin.path("$IBBBBBB")).unwrap();
            note[18] ^= 1;
            bin.folder.file("$IBBBBBB", &note);
        }),
        ("no note", |bin| {
            patiently(|| fs::remove_file(bin.path("$IBBBBBB"))).unwrap();
        }),
        ("more in it", |bin| bin.folder.file("$RBBBBBB/c", b"")),
        ("a Git project in it", |bin| {
            patiently(|| fs::remove_file(bin.path("$RBBBBBB/a"))).unwrap();
            bin.folder.file("$RBBBBBB/.git/HEAD", &[7; 100]);
        }),
    ];
    each(changes, |(name, change)| {
        let bin = filled();
        let is_file = name.starts_with("a file");
        let chosen = bin.folder.items().remove(usize::from(!is_file));
        assert_eq!(chosen.name, if is_file { "film.mp4" } else { "folder" });
        change(&bin);
        let before = names(&bin);
        let (results, _) = empty(&bin, &[chosen]);
        assert_eq!(kept(&results[0]), stays(Keep::Changed), "{name}");
        assert_eq!(names(&bin), before, "{name}");
    });
}

#[test]
fn nothing_behind_a_link_in_the_bin_is_deleted() {
    let bin = filled();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("photo"), "x").unwrap();
    junction(&bin.path("$RBBBBBB/sub/link"), outside.path());
    let folder = bin.folder.items().remove(1);
    // After the scan, somebody puts a link in the place of another entry.
    let film = bin.folder.items().remove(0);
    patiently(|| fs::remove_file(bin.path("$RAAAAAA.mp4"))).unwrap();
    junction(&bin.path("$RAAAAAA.mp4"), outside.path());

    let (results, _) = empty(&bin, &[folder, film]);
    assert_eq!(kept(&results[0]), stays(Keep::Changed));
    assert_eq!(kept(&results[1]), (None, 110, 0, None));
    assert!(outside.path().join("photo").exists());
    assert!(!bin.path("$RBBBBBB").exists());
}

#[test]
fn what_is_in_use_stays_in_the_bin() {
    let bin = filled();
    let items = bin.folder.items();
    // Others may only read, as with a running program.
    let hold = |path| {
        let file = File::options()
            .read(true)
            .share_mode(1)
            .open(bin.path(path));
        file.unwrap()
    };
    let _held = (hold("$RAAAAAA.mp4"), hold("$RBBBBBB/sub/b"));
    let before = names(&bin);
    let (results, left) = empty(&bin, &items[..2]);
    for result in &results {
        assert_eq!(kept(result), stays(Keep::InUse));
    }
    assert_eq!((names(&bin), left.len()), (before, 3));
    assert!(bin.path("$RBBBBBB/a").exists());
}

#[test]
fn a_part_that_cannot_go_stays_in_the_list() {
    let bin = filled();
    let folder = bin.folder.items().remove(1);
    let sub = bin.path("$RBBBBBB/sub");
    let everyone = "*S-1-1-0";
    rights(&sub, &["/deny", &format!("{everyone}:(DE,DC)")]);
    rights(&sub.join("b"), &["/deny", &format!("{everyone}:(DE)")]);
    let (results, left) = empty(&bin, &[folder]);
    rights(&sub, &["/remove:d", everyone]);
    rights(&sub.join("b"), &["/remove:d", everyone]);
    assert_eq!(kept(&results[0]), (Some(Keep::Failed), 100, 0, None));
    // Its note is still there, so Windows and the next cleanup know what it is.
    let folder = left.iter().find(|item| item.name == "folder").unwrap();
    assert_eq!(folder.bytes, 10);
}

#[test]
fn deletes_awkward_things_from_the_bin() {
    let bin = FakeBin::new();
    bin.folder.note("AAAAAA", r"C:\work\deep");
    let deep = long(&bin.path("$RAAAAAA")).join([&*"d".repeat(100); 4].join(r"\"));
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("file. "), "x").unwrap();
    bin.folder.note("BBBBBB.txt", r"C:\work\guarded.txt");
    bin.folder.file("$RBBBBBB.txt", b"x");
    bin.folder.note("CCCCCC", r"C:\work\guarded");
    bin.folder.file("$RCCCCCC/sub/a", b"x");
    for path in ["$RBBBBBB.txt", "$RCCCCCC/sub/a", "$RCCCCCC/sub", "$RCCCCCC"] {
        let set = Command::new("attrib")
            .args(["+R", "+H", "+S"])
            .arg(bin.path(path))
            .status();
        assert!(set.unwrap().success());
    }
    let (results, left) = empty(&bin, &bin.folder.items());
    for result in &results {
        assert_eq!(kept(result), (None, 1, 0, None));
    }
    assert_eq!((results.len(), left.len()), (3, 0));
    assert_eq!(names(&bin), Vec::<String>::new());
}

#[test]
fn what_a_cleanup_puts_into_the_bin_can_go_for_good_without_a_new_scan() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/.env", "x");
    lab.write("temp/claude/one/a", "x");
    lab.write("downloads/a.zip", "x");
    let bin = filled();
    let mut items = lab.aged();
    assert_eq!(items.len(), 3);
    items.push(bin.folder.items().remove(0));
    let places = Places {
        bins: bin.folder.bins.clone(),
        ..lab.places()
    };
    let clean = |items: &[Item]| clean_with(items, &places, &bin, &AtomicBool::new(false));
    let (results, recycled) = clean(&items);
    assert!(results.iter().all(|result| result.keep.is_none()));
    // The film was the only thing in the bin that anybody chose.
    let name = |item: &Item| item.name.clone();
    let mut seen: Vec<_> = recycled.iter().map(name).collect();
    seen.sort();
    let moved = ["a.zip", "copy (ByteBroom)", "one (ByteBroom)"];
    assert_eq!(
        seen,
        [&moved[..2], &["folder"], &moved[2..], &["other"]].concat()
    );
    let copy = recycled.iter().find(|item| item.name.starts_with("copy"));
    let copy = copy.unwrap();
    assert_eq!((copy.new_files, copy.keep), (1, None));

    let (results, recycled) = clean(std::slice::from_ref(copy));
    assert_eq!(kept(&results[0]), (None, copy.bytes, 0, None));
    assert_eq!(recycled.len(), 4);
}

#[test]
fn a_bin_that_cannot_be_read_is_not_an_empty_one() {
    let bin = filled();
    let folder = bin.bins_folder().to_path_buf();
    let moved = folder.with_extension("moved");
    fs::rename(&folder, &moved).unwrap();
    junction(&folder, &moved);
    let places = Places {
        home: folder.join("no-home"),
        temp: folder.join("no-temp"),
        downloads: None,
        bins: bin.folder.bins.clone(),
        ..Places::default()
    };
    let events = Mutex::new(Vec::new());
    run_in(vec![], &places, &bin, &AtomicBool::new(false), &|event| {
        events.lock().unwrap().push(event);
    });
    fs::remove_dir(&folder).unwrap();
    fs::rename(&moved, &folder).unwrap();
    let events = events.into_inner().unwrap();
    assert!(matches!(
        events[..],
        [CleanEvent::Done { recycled: None, .. }]
    ));
}

#[test]
fn the_bin_goes_first_because_that_makes_room() {
    let lab = Lab::new();
    lab.write("app/node_modules/x", "x");
    let packages = lab.aged();
    let film = filled().folder.items().remove(0);
    let kinds: Vec<_> = in_order([packages, vec![film]].concat())
        .iter()
        .map(|item| item.kind)
        .collect();
    assert_eq!(kinds, [Kind::Recycled, Kind::Packages]);
}

// Stopped half way, as by a power cut

#[test]
fn the_next_scan_shows_what_a_stopped_cleanup_left() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/.env", "x");
    lab.write("temp/claude/one/a", "x");
    lab.write("home/.t3/userdata/logs/a.log", "x");
    let items = lab.aged();
    assert_eq!(items.len(), 3);
    for item in &items {
        let bin = FakeBin::meanwhile(|_| panic!("power cut"));
        assert!(catch_unwind(AssertUnwindSafe(|| lab.clean_one(item, &bin))).is_err());
    }

    let after = lab.look();
    assert_eq!(after.len(), 3);
    for item in &after {
        assert!(item.path.ends_with(" (ByteBroom)"), "{}", item.path);
    }
    // Git still means the old folder, so the copy stays until a person looks.
    let copy = find(&after, Kind::Copies, "copy");
    assert_eq!(copy.keep, Some(Keep::Unknown));
    assert!(Path::new(&copy.path).join(".env").exists());
    fs::rename(&copy.path, lab.path("copy")).unwrap();
    assert_eq!(find(&lab.look(), Kind::Copies, "copy").keep, None);

    let temp = of(&after, Kind::Temp);
    let bin = FakeBin::new();
    for result in lab.clean(&temp, &bin) {
        assert_eq!(kept(&result), (None, 0, 1, None));
    }
}

#[test]
fn packages_in_a_copy_that_was_left_can_still_go() {
    let lab = Lab::new();
    lab.copy("copy");
    lab.write("copy/node_modules/x", "x");
    fs::rename(lab.path("copy"), lab.path("copy (ByteBroom)")).unwrap();
    let packages = find(&lab.aged(), Kind::Packages, "node_modules");
    let result = lab.clean_one(&packages, &FakeBin::new());
    assert_eq!(kept(&result), (None, 1, 0, None));
}

// What only looks like something a tool can make again

#[test]
fn a_database_in_a_dotnet_bin_folder_stays() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "bin/\nobj/\n");
    lab.write("app/Shop/Shop.csproj", "");
    lab.commit("app");
    // Where a program keeps its data when it only gives a file name.
    let data = "app/Shop/bin/Debug/net8.0/shop.db";
    lab.write(data, "orders");
    lab.clean(&lab.aged(), &FakeBin::new());
    assert!(lab.path(data).exists());
}

#[test]
fn finished_releases_in_build_folders_wait_for_a_look() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "build/\ntarget/\n");
    lab.write("app/android/build.gradle", "");
    lab.write("app/Cargo.toml", "");
    lab.commit("app");
    let releases = [
        // Without this exact file, nobody can read crash reports of the published app.
        "app/android/build/outputs/mapping/release/mapping.txt",
        "app/target/release/bundle/nsis/setup.exe",
    ];
    for file in releases {
        lab.write(file, "x");
    }
    lab.write("app/target/release/app.exe", "x");
    let items = lab.aged();
    let look = |name| {
        let item = find(&items, Kind::Packages, name);
        (item.keep, item.new_files, item.extras)
    };
    let expected = |file: &str| (None, 1, vec![file.to_owned()]);
    // Some tools put an installer right beside the program.
    lab.write("app/tools/Cargo.toml", "");
    lab.write("app/tools/target/release/installer.msi", "x");
    let tools = find(&lab.aged(), Kind::Packages, "tools/target");
    assert_eq!(
        (tools.new_files, tools.extras),
        (1, vec!["release/installer.msi".to_owned()])
    );

    let mapping = "outputs/mapping/release/mapping.txt";
    assert_eq!(look("android/build"), expected(mapping));
    let setup = "release/bundle/nsis/setup.exe";
    assert_eq!(look("target"), expected(setup));

    // Another one that nobody has seen, and nothing in the size or the dates shows it.
    lab.write("app/target/release/bundle/msi/setup.msi", "");
    set_time(&lab.path("app/target/release/bundle/msi/setup.msi"), old());
    let target = find(&items, Kind::Packages, "target");
    let result = lab.clean_one(&target, &FakeBin::new());
    assert_eq!(kept(&result), stays(Keep::Changed));
    // Chosen by a person who saw it.
    let build = find(&items, Kind::Packages, "android/build");
    assert_eq!(lab.clean_one(&build, &FakeBin::new()).keep, None);
}

#[test]
fn a_unity_library_goes_unless_it_holds_what_a_published_app_needs() {
    let lab = Lab::new();
    let mapping =
        "Bee/Android/Prj/IL2CPP/Gradle/launcher/build/outputs/mapping/release/mapping.txt";
    for project in ["game", "published"] {
        lab.project(project);
        lab.write(&format!("{project}/.gitignore"), "Library/\n");
        lab.write(&format!("{project}/Assets/player.cs"), "code");
        lab.write(&format!("{project}/ProjectSettings/a.asset"), "x");
        lab.commit(project);
        lab.write(&format!("{project}/Library/ArtifactDB"), "x");
        lab.write(&format!("{project}/Library/Artifacts/00/a"), "x");
        let gradle = mapping.split("build/").next().unwrap();
        lab.write(&format!("{project}/Library/{gradle}build.gradle"), "");
    }
    lab.write(&format!("published/Library/{mapping}"), "x");
    let items = of(&lab.aged(), Kind::Packages);
    let of_project = |name: &str| items.iter().find(|item| item.project == name).unwrap();
    assert_eq!(items.len(), 2);
    let published = of_project("published");
    assert_eq!(
        (published.new_files, &published.extras),
        (1, &vec![mapping.to_owned()])
    );
    let game = of_project("game");
    assert_eq!((&*game.name, game.new_files), ("Library", 0));

    assert_eq!(lab.clean_one(game, &FakeBin::new()).keep, None);
    assert!(!lab.path("game/Library").exists());
    assert!(lab.path("game/Assets/player.cs").exists());
}

#[test]
fn a_release_that_appears_while_others_are_deleted_stays() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "build/\nnode_modules/\n");
    lab.write("app/build.gradle", "");
    lab.write("app/a/package.json", "");
    lab.commit("app");
    lab.write("app/a/node_modules/x", "x");
    // More than anybody would read, because all of them have to be the same.
    for number in 0..250 {
        lab.write(&format!("app/build/{number}.msi"), "x");
    }
    lab.write("app/build/new.tmp", "x");
    let items = of(&lab.aged(), Kind::Packages);
    let build = lab.path("app/build");
    let keeps = Mutex::new(Vec::new());
    run_in(
        items,
        &lab.places(),
        &FakeBin::new(),
        &AtomicBool::new(false),
        &|event| {
            if let CleanEvent::Cleaned { result } = event {
                // Nothing in the size, the dates, or the number of releases shows this.
                let _ = fs::rename(build.join("99.msi"), build.join("old.bak"));
                let _ = fs::rename(build.join("new.tmp"), build.join("new.msi"));
                keeps.lock().unwrap().push(result.keep);
            }
        },
    );
    assert_eq!(keeps.into_inner().unwrap(), [None, Some(Keep::Changed)]);
    assert!(build.join("new.msi").exists());
}

#[test]
fn a_persons_own_script_in_a_python_environment_waits_for_a_look() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "venv/\n");
    lab.write("app/requirements.txt", "");
    lab.commit("app");
    lab.write("app/venv/pyvenv.cfg", "");
    for made in [
        "Lib/site-packages/x",
        "Scripts/python.exe",
        ".gitignore",
        "CACHEDIR.TAG",
    ] {
        lab.write(&format!("app/venv/{made}"), "x");
    }
    let look = || {
        let venv = find(&lab.aged(), Kind::Packages, "venv");
        (venv.keep, venv.new_files, venv.extras)
    };
    assert_eq!(look(), (None, 0, vec![]));
    for mine in ["my_script.py", "notes/a", "notes/b"] {
        lab.write(&format!("app/venv/{mine}"), "mine");
    }
    lab.write("app/venv/requirements.txt", "mine");
    let names = ["my_script.py", "notes/a", "notes/b", "requirements.txt"];
    assert_eq!(look(), (None, 4, names.map(String::from).to_vec()));
}

/// The window makes the copy wait for a look too. Here it is enough that both are checked.
#[test]
fn a_copy_stays_when_its_packages_have_a_release_that_nobody_saw() {
    let lab = Lab::new();
    lab.write("app/Cargo.toml", "");
    lab.commit("app");
    lab.copy("copy");
    lab.write("copy/.env", "x");
    lab.write("copy/notes", "x");
    lab.write("copy/target/release/bundle/setup.exe", "x");
    let items = lab.aged();
    let copy = find(&items, Kind::Copies, "copy");
    assert_eq!((copy.keep, copy.new_files, copy.count), (None, 1, 2));
    assert_eq!(copy.extras, ["notes", ".env"]);
    let setup = "target/release/bundle/setup.exe";

    // Not without the packages, and not when another release came since the scan.
    let bin = FakeBin::new();
    assert_eq!(kept(&lab.clean_one(&copy, &bin)), stays(Keep::Changed));
    let new = lab.path("copy/target/release/bundle/new.exe");
    File::create(&new).unwrap();
    set_time(&new, old());
    for result in lab.clean(&items, &bin) {
        assert_eq!(kept(&result), stays(Keep::Changed));
    }
    fs::remove_file(new).unwrap();
    assert!(bin.is_empty() && lab.path("copy").join(setup).exists());

    let results = lab.clean(&items, &bin);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|result| result.keep.is_none()));
    assert!(bin.path("$R0/notes").exists() && !lab.path("copy").exists());
}

#[test]
fn flutter_builds_can_go_and_their_releases_wait_for_a_look() {
    let lab = Lab::new();
    lab.write("app/.gitignore", "build/\n.dart_tool/\n");
    lab.write("app/pubspec.yaml", "");
    lab.commit("app");
    lab.write("app/.dart_tool/package_config.json", "{}");
    lab.write("app/build/app/outputs/flutter-apk/app-debug.apk", "x");
    let items = lab.aged();
    let look = |name| find(&items, Kind::Packages, name);
    assert_eq!((look("build").keep, look("build").new_files), (None, 0));
    let tool = look(".dart_tool");
    assert_eq!((tool.keep, tool.new_files), (None, 0));

    let release = "app/outputs/flutter-apk/app-release.apk";
    lab.write(&format!("app/build/{release}"), "x");
    let build = find(&lab.aged(), Kind::Packages, "build");
    assert_eq!((build.keep, build.new_files), (None, 1));
    assert_eq!(build.extras, [release]);
}
