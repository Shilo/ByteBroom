use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tempfile::TempDir;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem2, SIGDN_FILESYSPATH};
use windows::core::Interface;

use super::held::Bins;
use super::room::{Settings, decide};
use super::*;
use crate::ai_apps::Places;
use crate::clean;
use crate::model::CleanEvent;
use crate::walk::{self, Size};

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

fn settings() -> Settings {
    Settings {
        max_megabytes: Some(1000),
        drive_bytes: 100 * GB,
        ..Settings::default()
    }
}

#[test]
fn takes_only_what_fits_with_a_margin() {
    assert_eq!(decide(settings(), 0, 950 * MB), Ok(()));
    assert_eq!(decide(settings(), 1, 950 * MB), Err(NotMoved::Full));
    assert_eq!(decide(settings(), 900 * MB, 50 * MB), Ok(()));
    assert_eq!(decide(settings(), 900 * MB, 51 * MB), Err(NotMoved::Full));
    assert_eq!(decide(settings(), u64::MAX, 1), Err(NotMoved::Full));
    // Making room in the bin would not help, so nobody may be told to do that.
    for held in [0, 900 * MB] {
        assert_eq!(
            decide(settings(), held, 950 * MB + 1),
            Err(NotMoved::TooBig)
        );
        assert_eq!(decide(settings(), held, u64::MAX), Err(NotMoved::TooBig));
    }
}

#[test]
fn never_uses_a_bin_that_is_off() {
    let off = Settings {
        off: true,
        ..settings()
    };
    // Not "full", or a person would empty it for nothing.
    assert_eq!(decide(off, 0, 0), Err(NotMoved::NoBin));
}

#[test]
fn a_missing_limit_is_a_twentieth_of_the_drive() {
    let missing = Settings {
        max_megabytes: None,
        ..settings()
    };
    assert_eq!(decide(missing, 0, 4 * GB), Ok(()));
    assert_eq!(decide(missing, 0, 5 * GB), Err(NotMoved::TooBig));
}

#[test]
fn a_policy_can_only_lower_the_limit() {
    let policy = |percent| Settings {
        max_megabytes: Some(5000),
        max_percent: Some(percent),
        ..settings()
    };
    assert_eq!(decide(policy(1), 0, 2 * GB), Err(NotMoved::TooBig));
    assert_eq!(decide(policy(100), 0, 2 * GB), Ok(()));
    assert_eq!(decide(policy(100), 0, 5 * GB), Err(NotMoved::TooBig));
}

#[test]
fn the_room_follows_the_size() {
    let dir = tempfile::tempdir().unwrap();
    let room = |folder: &Path, bytes| RecycleBin.check_room(folder, bytes);
    assert_eq!(room(dir.path(), u64::MAX), Err(NotMoved::TooBig));
    assert_eq!(room(&dir.path().join("missing"), 0), Err(NotMoved::Failed));
}

#[test]
fn refuses_what_windows_could_take_for_another_folder() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("work");
    fs::create_dir(&real).unwrap();
    junction(&dir.path().join("link"), &real);
    let dotted = PathBuf::from(format!(r"\\?\{}.", real.display()));
    fs::create_dir(&dotted).unwrap();
    fs::write(dir.path().join("file"), "").unwrap();

    for name in ["link", "missing"] {
        assert_eq!(ordinary_path(&dir.path().join(name)), None, "{name}");
    }
    let file = dir.path().join("file");
    assert_eq!(ordinary_path(&file), drives::real_path(&file));
    assert_eq!(ordinary_path(&dotted), None);
    assert_eq!(ordinary_path(&real), drives::real_path(&real));
}

/// One entry of the real bin.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    from: PathBuf,
    /// The `$R...` folder or file.
    place: PathBuf,
}

fn entries() -> Vec<Entry> {
    let mut found = shell::in_apartment(|| {
        let mut found = Vec::new();
        // SAFETY: plain calls on live objects, and `text` takes over each answer.
        unsafe {
            let all: IEnumShellItems =
                shell::bin()?.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)?;
            loop {
                let mut next = [None];
                all.Next(&mut next, None)?;
                let [Some(item)] = next else { break };
                let place = shell::text(item.GetDisplayName(SIGDN_FILESYSPATH)?);
                found.push(Entry {
                    from: shell::original_path(&item.cast::<IShellItem2>()?)?,
                    place: place.into(),
                });
            }
        }
        Ok(found)
    })
    .unwrap();
    found.sort();
    found
}

/// A temporary folder for tests with the real bin. Leaves nothing of its own in there.
struct Yard {
    /// One test at a time, because all of them watch the same bin.
    _turn: MutexGuard<'static, ()>,
    others: Vec<Entry>,
    _dir: TempDir,
    root: PathBuf,
}

const PREFIX: &str = "bytebroom-bin-test-";

impl Yard {
    fn new() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
        let root = drives::real_path(dir.path()).unwrap();
        Self {
            _turn: turn,
            others: others(),
            _dir: dir,
            root,
        }
    }

    /// A folder with a few files at two levels.
    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.root.join(name);
        fs::create_dir_all(long(&folder).join("sub")).unwrap();
        for file in ["a", "m", "z", "sub/a", "sub/m", "sub/z"] {
            fs::write(long(&folder).join(file.replace('/', r"\")), [7; 1000]).unwrap();
        }
        folder
    }

    /// Names only what differs, not everything the owner has in the bin.
    fn same_others(&self) {
        let (before, after) = (&self.others, others());
        let lost: Vec<_> = before
            .iter()
            .filter(|entry| !after.contains(entry))
            .collect();
        let new: Vec<_> = after
            .iter()
            .filter(|entry| !before.contains(entry))
            .collect();
        assert!(
            lost.is_empty() && new.is_empty(),
            "lost {lost:?}, new {new:?}"
        );
    }

    fn mine(&self) -> Vec<Entry> {
        let mut entries = entries();
        entries.retain(|entry| entry.from.starts_with(&self.root));
        entries
    }
}

impl Drop for Yard {
    /// Only after a failed test: a good one has put everything back.
    fn drop(&mut self) {
        for Entry { place, .. } in self.mine() {
            println!("removing {}", place.display());
            if place.is_dir() {
                fs::remove_dir_all(&place).unwrap();
            } else {
                fs::remove_file(&place).unwrap();
            }
            fs::remove_file(info_file(&place)).unwrap();
        }
    }
}

/// Where Windows notes the origin of an entry.
fn info_file(place: &Path) -> PathBuf {
    let name = place.file_name().unwrap().to_str().unwrap();
    place.with_file_name(name.replacen("$R", "$I", 1))
}

/// Everything in the bin that is not from these tests.
fn others() -> Vec<Entry> {
    let mut entries = entries();
    entries.retain(|entry| !entry.from.to_string_lossy().contains(PREFIX));
    entries
}

fn long(path: &Path) -> PathBuf {
    format!(r"\\?\{}", path.display()).into()
}

pub(crate) fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success());
}

/// Uses Explorer's own "Restore" on one entry, and says whether it came back.
fn restore(entry: &Entry) -> bool {
    let script = "(New-Object -ComObject Shell.Application).NameSpace(10).Items() | \
        Where-Object Path -eq $env:ENTRY | ForEach-Object { $_.InvokeVerb('undelete') }";
    let ran = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ENTRY", &entry.place)
        .status()
        .unwrap();
    assert!(ran.success());
    let start = Instant::now();
    while entry.place.exists() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!entry.place.exists());
    // Windows leaves it behind after a restore.
    let _ = fs::remove_file(info_file(&entry.place));
    long(&entry.from).exists()
}

/// Also of a single file.
fn measure(path: &Path, skip: &HashSet<PathBuf>) -> Size {
    let meta = fs::symlink_metadata(path).unwrap();
    let mut size = Size::default();
    if meta.is_dir() {
        size = walk::measure(path, skip);
    } else {
        size.add_file(&meta);
    }
    size
}

/// Moves something to the real bin and back, and checks that nothing in it changed.
fn there_and_back(yard: &Yard, folder: &Path) {
    let before = measure(&long(folder), &HashSet::new());
    assert!(before.files > 0 && before.unreadable.is_empty());
    let start = Instant::now();
    assert_eq!(RecycleBin.take(&long(folder), before.bytes), Ok(()));
    println!("{} files took {:?}", before.files, start.elapsed());

    assert!(!long(folder).exists());
    let mine = yard.mine();
    let [entry] = &mine[..] else {
        panic!("not one entry: {mine:?}");
    };
    assert_eq!(entry.from, folder);
    assert_eq!(measure(&entry.place, &HashSet::new()), before);

    assert!(restore(entry));
    assert_eq!(measure(&long(folder), &HashSet::new()), before);
    assert_eq!(yard.mine(), []);
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn moves_awkward_folders_that_explorer_can_restore() {
    let yard = Yard::new();

    there_and_back(&yard, &yard.folder("ünï & 100% [x] 'q' 日本 $R"));

    let guarded = yard.folder("guarded");
    for path in [
        guarded.join("a"),
        guarded.join(r"sub\m"),
        guarded.join("sub"),
    ] {
        let set = Command::new("attrib")
            .args(["+R", "+H", "+S"])
            .arg(path)
            .status();
        assert!(set.unwrap().success());
    }
    there_and_back(&yard, &guarded);

    let deep = yard.folder("deep");
    let below = long(&deep).join([&*"d".repeat(100); 4].join(r"\"));
    fs::create_dir_all(&below).unwrap();
    fs::write(below.join("file"), "deep").unwrap();
    there_and_back(&yard, &deep);
    assert_eq!(fs::read(below.join("file")).unwrap(), b"deep");

    there_and_back(
        &yard,
        &yard.folder(&["e".repeat(100), "f".repeat(150)].join(r"\")),
    );

    let target = yard.folder("target");
    let linked = yard.folder("linked");
    junction(&linked.join("link"), &target);
    let target_before = measure(&target, &HashSet::new());
    there_and_back(&yard, &linked);
    assert_eq!(measure(&target, &HashSet::new()), target_before);
    assert_eq!(fs::read_link(linked.join("link")).unwrap(), target);

    yard.same_others();
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn moves_awkward_files_that_explorer_can_restore() {
    let yard = Yard::new();
    let deep = [&*"d".repeat(100); 3].join(r"\");
    fs::create_dir_all(long(&yard.root.join(&deep))).unwrap();
    // Windows itself moves these folders along when a person deletes the page in Explorer.
    let others = ["page_files", "page.files"].map(|name| yard.folder(name));
    for name in [
        "letter.pdf",
        "no-end",
        ".env",
        "setup.exe",
        "photos.zip",
        "page.html",
        "ünï & 100% [x] 'q' 日本 $R.tar.gz",
        &format!(r"{deep}\file.zip"),
    ] {
        let file = yard.root.join(name);
        fs::write(long(&file), [7; 1000]).unwrap();
        there_and_back(&yard, &file);
        assert_eq!(fs::read(long(&file)).unwrap(), [7; 1000], "{name}");
    }

    // A shortcut goes itself, not what it leads to.
    let target = yard.root.join("letter.pdf");
    let shortcut = yard.root.join("letter.lnk");
    let script = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:LINK); \
        $s.TargetPath = $env:TARGET; $s.Save()";
    let made = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .envs([("LINK", &shortcut), ("TARGET", &target)])
        .status();
    assert!(made.unwrap().success());
    there_and_back(&yard, &shortcut);
    assert!(target.exists());

    let guarded = yard.root.join("read-only.zip");
    fs::write(&guarded, "x").unwrap();
    let set = Command::new("attrib").arg("+R").arg(&guarded).status();
    assert!(set.unwrap().success());
    there_and_back(&yard, &guarded);
    let set = Command::new("attrib").arg("-R").arg(&guarded).status();
    assert!(set.unwrap().success());

    assert!(others.iter().all(|folder| folder.join("sub/z").exists()));
    yard.same_others();
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn leaves_a_file_in_use_in_place() {
    let yard = Yard::new();
    for share in [0, 1, 7] {
        let file = yard.root.join(format!("used-{share}.zip"));
        fs::write(&file, "x").unwrap();
        let handle = OpenOptions::new().read(true).share_mode(share).open(&file);
        let answer = RecycleBin.take(&file, 1);
        drop(handle.unwrap());
        // Another program that lets everyone delete the file expects that this happens.
        if answer.is_ok() {
            assert_eq!(share, 7);
            assert!(restore(&yard.mine()[0]));
        } else {
            assert_eq!(answer, Err(NotMoved::InUse), "{share}");
        }
        assert!(file.exists());
    }
    assert_eq!(yard.mine(), []);
    yard.same_others();
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn leaves_a_folder_in_use_complete_and_in_place() {
    const FOLDERS_TOO: u32 = 0x0200_0000;
    let yard = Yard::new();
    // What the other program lets everyone else do: nothing, read, or everything.
    for (open, share) in [
        ("sub/m", 0),
        ("sub/m", 1),
        ("sub/m", 7),
        ("", 3),
        ("sub", 3),
    ] {
        let folder = yard.folder(&format!("used-{share}-{}", open.len()));
        let before = measure(&folder, &HashSet::new());
        let handle = OpenOptions::new()
            .read(true)
            .share_mode(share)
            .custom_flags(FOLDERS_TOO)
            .open(folder.join(open))
            .unwrap();

        let answer = RecycleBin.take(&folder, before.bytes);
        assert_eq!(answer, Err(NotMoved::InUse), "{open} {share}");
        drop(handle);
        assert_eq!(measure(&folder, &HashSet::new()), before);
    }
    assert_eq!(yard.mine(), []);
    yard.same_others();
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn windows_deletes_nothing_where_there_is_no_bin() {
    let yard = Yard::new();
    let folder = yard.folder("network");
    let before = measure(&folder, &HashSet::new());
    // Network paths have no bin. This one leads back to the same folder.
    let path = folder.to_str().unwrap().replacen(':', "$", 1);
    let network = PathBuf::from(format!(r"\\localhost\{path}"));
    assert!(network.is_dir(), "this PC does not share its drives");

    assert_eq!(shell::recycle(&network), Err(NotMoved::Failed));
    assert_eq!(RecycleBin.take(&network, 0), Err(NotMoved::NoBin));
    assert_eq!(RecycleBin.check_room(&network, 0), Err(NotMoved::NoBin));
    assert_eq!(measure(&folder, &HashSet::new()), before);
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn lists_what_windows_lists_and_makes_room_by_deleting_it() {
    let yard = Yard::new();
    let folder = yard.folder("gone");
    let bytes = measure(&folder, &HashSet::new()).bytes;
    assert_eq!(RecycleBin.take(&folder, bytes), Ok(()));

    let all = Bins::of_this_user();
    let found = held::found(&all).items;
    let kept = found.iter().filter(|item| item.keep.is_some()).count();
    let mut ours: Vec<_> = found
        .iter()
        .map(|item| Entry {
            from: Path::new(&item.project_path).join(&item.name),
            place: PathBuf::from(&item.path),
        })
        .collect();
    ours.sort();
    let theirs = entries();
    // No names, because those of the owner are private.
    let (own, shown) = (ours.len(), theirs.len());
    println!("{own} entries, {kept} of them have to stay, Windows shows {shown}");
    assert!(ours == theirs);

    let places = Places {
        home: yard.root.join("no-home"),
        temp: yard.root.join("no-temp"),
        downloads: None,
        bins: Bins {
            only: Some(yard.root.clone()),
            ..all
        },
        ..Places::default()
    };
    let mine = held::found(&places.bins).items;
    let [item] = &mine[..] else {
        panic!("not one entry: {mine:?}");
    };
    assert_eq!((item.name.as_str(), item.bytes), ("gone", bytes));
    let drive = folder.ancestors().last().unwrap();
    let held = room::held_bytes(drive).unwrap();
    let results = Mutex::new(Vec::new());
    clean::run_in(
        mine.clone(),
        &places,
        &RecycleBin,
        &AtomicBool::new(false),
        &|event| results.lock().unwrap().push(event),
    );
    let results = results.into_inner().unwrap();
    let CleanEvent::Cleaned { result } = &results[0] else {
        panic!("{results:?}");
    };
    assert_eq!((result.keep, result.freed), (None, bytes));
    // Windows counts what is there, so there is room at once.
    assert_eq!(room::held_bytes(drive).unwrap(), held - bytes);
    assert_eq!(yard.mine(), []);
    yard.same_others();
}

#[test]
#[ignore = "uses the real Recycle Bin"]
fn moves_15000_files() {
    let yard = Yard::new();
    let folder = yard.root.join("many");
    for part in 0..150 {
        let part = folder.join(part.to_string());
        fs::create_dir_all(&part).unwrap();
        for file in 0..100 {
            fs::write(part.join(file.to_string()), [7; 100]).unwrap();
        }
    }
    there_and_back(&yard, &folder);
    yard.same_others();
}
