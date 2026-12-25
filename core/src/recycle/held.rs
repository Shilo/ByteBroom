//! What is in the Recycle Bin. Only reads.
//!
//! Each person has a folder for it on each drive. An entry is two things in there: `$RAB12CD.txt`
//! is what was deleted, and `$IAB12CD.txt` is a note of 1 kB or less that says where it was and
//! when that happened. Windows shows only what has both, and so does this.

use std::collections::HashSet;
use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

use crate::ai_apps::{Found, inside, item, name, real, text};
use crate::model::{App, Item, Keep, Kind};
use crate::programs::own_id;
use crate::walk::tree::Tree;
use crate::walk::{Size, drives};

/// Where to look.
#[derive(Clone, Debug, Default)]
pub struct Bins {
    /// One folder for each drive. Those of other people are none of ByteBroom's business.
    pub folders: Vec<PathBuf>,
    /// Leaves out what was not in this folder before. A development build sees only its own.
    pub only: Option<PathBuf>,
}

impl Bins {
    pub fn of_this_user() -> Bins {
        let person = own_id().expect("Windows gives every user a number");
        let bins = drives::fixed().into_iter();
        Bins {
            folders: bins
                .map(|drive| drive.join("$Recycle.Bin").join(&person))
                .collect(),
            only: None,
        }
    }

    /// `None` if `note` is no note, or if what it is about is not there any more.
    fn read(&self, note: &Path) -> Result<Option<Entry>> {
        let entry = entry(note)?;
        let only = self.only.as_deref().map(real);
        Ok(entry.filter(|entry| only.is_none_or(|only| inside(&entry.from, &only))))
    }
}

/// One thing in the bin.
#[derive(Clone, Debug)]
struct Entry {
    /// Where it is now.
    place: PathBuf,
    meta: Metadata,
    /// Where it was, and where Windows would put it back.
    from: PathBuf,
    /// When it was deleted, in milliseconds since 1970.
    deleted: u64,
}

/// Everything in the bin that Windows shows too.
pub fn found(bins: &Bins) -> Found {
    let mut found = Found::default();
    let mut entries = Vec::new();
    for folder in &bins.folders {
        for file in found.list(folder) {
            match bins.read(&file.path()) {
                Ok(entry) => entries.extend(entry),
                Err(_) => found.unreadable.push(file.path()),
            }
        }
    }
    found.items = items(entries);
    found
}

/// Reads one entry again, right before it is deleted for good.
pub fn again(bins: &Bins, place: &Path) -> Option<Item> {
    let is_known = bins.folders.iter().any(|bin| place.parent() == Some(bin));
    let entry = is_known.then(|| bins.read(&note_of(place)?).ok()?)??;
    items(vec![entry]).pop()
}

/// Where something in the bin was before, by its note.
pub(super) fn came_from(place: &Path) -> Option<PathBuf> {
    Some(entry(&note_of(place)?).ok()??.from)
}

fn entry(note: &Path) -> Result<Option<Entry>> {
    let Some(place) = place_of(note) else {
        return Ok(None);
    };
    let gone = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => Ok(None),
        _ => Err(error),
    };
    let meta = match fs::symlink_metadata(&place) {
        // A deleted link takes no space, and what it leads to was never deleted.
        Ok(meta) if meta.is_symlink() => return Ok(None),
        Ok(meta) => meta,
        Err(error) => return gone(error),
    };
    let mut bytes = Vec::new();
    match fs::symlink_metadata(note) {
        Ok(own) if own.is_file() => {}
        // Not even opened, because a link can lead to another computer.
        Ok(_) => return Ok(None),
        Err(error) => return gone(error),
    }
    match File::open(note) {
        Ok(file) => file.take(LONGEST).read_to_end(&mut bytes)?,
        Err(error) => return gone(error),
    };
    Ok(parse(&bytes).map(|(from, deleted)| Entry {
        place,
        meta,
        from,
        deleted,
    }))
}

fn items(entries: Vec<Entry>) -> Vec<Item> {
    let (folders, files): (Vec<_>, Vec<_>) =
        entries.into_iter().partition(|entry| entry.meta.is_dir());
    let roots: Vec<_> = folders.iter().map(|entry| entry.place.clone()).collect();
    let tree = Tree::walk(&roots, &AtomicUsize::new(0));
    let projects = tree.repositories();
    // The roots are the first folders of the walk.
    let folders = folders.iter().enumerate().map(|(id, entry)| {
        let own = projects.iter().filter_map(|project| {
            let below = project.strip_prefix(&entry.place).ok()?;
            Some(entry.name_of(below))
        });
        entry.item(&tree.size(id, &HashSet::new()), own.collect())
    });
    let files = files.iter().map(|entry| {
        let mut size = Size::default();
        size.add_file(&entry.meta);
        entry.item(&size, Vec::new())
    });
    folders.chain(files).collect()
}

impl Entry {
    /// What a Git project in it is called. An empty path is the entry itself.
    fn name_of(&self, below: &Path) -> String {
        if below.as_os_str().is_empty() {
            name(&self.from)
        } else {
            text(below).replace('\\', "/")
        }
    }

    /// The size in the note is only what Windows thought at that time.
    fn item(&self, size: &Size, projects: Vec<String>) -> Item {
        let around = self.from.parent().unwrap_or(&self.from);
        let is_read = size.unreadable.is_empty();
        Item {
            name: name(&self.from),
            project: name(around),
            project_path: text(around),
            new_files: projects.len() as u32,
            extras: projects,
            last_changed: Some(self.deleted),
            newest: size.newest,
            app: None,
            keep: (!is_read).then_some(Keep::Unchecked),
            ..item(Kind::Recycled, App::Claude, &self.place, size)
        }
    }
}

/// The header, and the longest path that Windows allows.
const LONGEST: u64 = 28 + 2 * 32_768;

fn place_of(note: &Path) -> Option<PathBuf> {
    let name = note.file_name()?.to_str()?;
    let rest = name.strip_prefix("$I").or(name.strip_prefix("$i"))?;
    Some(note.with_file_name(format!("$R{rest}")))
}

/// The note that belongs to an entry.
pub fn note_of(place: &Path) -> Option<PathBuf> {
    let name = place.file_name()?.to_str()?;
    let rest = name.strip_prefix("$R").or(name.strip_prefix("$r"))?;
    Some(place.with_file_name(format!("$I{rest}")))
}

/// Not documented, but the same since Windows 10: the number of the format, the size, the time,
/// the length of the path, and the path. Before that the path had no length and a fixed room.
/// Half of a note could name another place, so it has to be complete.
fn parse(note: &[u8]) -> Option<(PathBuf, u64)> {
    let number = |at: usize| Some(u64::from_le_bytes(note.get(at..at + 8)?.try_into().ok()?));
    let (start, length) = match number(0)? {
        1 => (24, 260),
        2 => (28, u32::from_le_bytes(note.get(24..28)?.try_into().ok()?)),
        _ => return None,
    };
    let (units, half) = note.get(start..)?.as_chunks();
    let units: Vec<_> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
    let (path, rest) = units.split_at(units.iter().position(|unit| *unit == 0)?);
    if !half.is_empty() || units.len() != length as usize || rest.iter().any(|unit| *unit != 0) {
        return None;
    }
    let path = String::from_utf16(path).ok()?;
    let from = PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path));
    from.file_name()?;
    let deleted = since_1970(number(16)?)?;
    from.is_absolute().then_some((from, deleted))
}

/// Windows counts steps of 100 nanoseconds since 1601.
fn since_1970(time: u64) -> Option<u64> {
    const FROM_1601_TO_1970: u64 = 11_644_473_600_000;
    (time / 10_000).checked_sub(FROM_1601_TO_1970)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::recycle::tests::junction;
    use crate::scan::numbered;
    use crate::scan::tests::set_time;

    const DELETED: u64 = 1_782_000_000_000;

    /// A note as Windows writes it.
    pub(crate) fn note(from: &Path, deleted: u64) -> Vec<u8> {
        let path: Vec<u16> = from.to_str().unwrap().encode_utf16().chain([0]).collect();
        let time = (deleted + 11_644_473_600_000) * 10_000;
        let mut note = Vec::new();
        for number in [2, 0, time] {
            note.extend(number.to_le_bytes());
        }
        note.extend((path.len() as u32).to_le_bytes());
        note.extend(path.iter().flat_map(|unit| unit.to_le_bytes()));
        note
    }

    #[test]
    fn reads_both_kinds_of_notes() {
        let from = Path::new(r"C:\Users\ada\Bücher\日本 & 100%.txt");
        let new = note(from, DELETED);
        assert_eq!(parse(&new), Some((from.into(), DELETED)));

        // The old kind has room for 260 letters and no length.
        let mut old = [&1u64.to_le_bytes()[..], &new[8..24], &new[28..]].concat();
        old.resize(544, 0);
        assert_eq!(parse(&old), Some((from.into(), DELETED)));

        let long = PathBuf::from(format!(r"\\?\C:\{}\a", "d".repeat(300)));
        let short = PathBuf::from(format!(r"C:\{}\a", "d".repeat(300)));
        assert_eq!(parse(&note(&long, 0)), Some((short, 0)));
    }

    #[test]
    fn guesses_nothing_from_a_broken_note() {
        let good = note(Path::new(r"C:\a"), DELETED);
        for length in 0..good.len() {
            assert_eq!(parse(&good[..length]), None, "{length}");
        }
        assert_eq!(parse(&[&good[..], &[0, 0]].concat()), None);
        // Says that the path is shorter than it is, or longer.
        for length in [0, 4, 6, u32::MAX] {
            let mut note = good.clone();
            note[24..28].copy_from_slice(&length.to_le_bytes());
            assert_eq!(parse(&note), None, "{length}");
        }
        let mut split = good.clone();
        split[30..32].fill(0);
        assert_eq!(parse(&split), None);
        let old = [&1u64.to_le_bytes()[..], &good[8..24], &good[28..]].concat();
        assert_eq!(parse(&old), None);
        let endless = [&old[..24], &[b'a', 0].repeat(260)].concat();
        assert_eq!(parse(&endless), None);
        let other = |at: usize, byte| {
            let mut note = good.clone();
            note[at] = byte;
            parse(&note)
        };
        assert_eq!(other(0, 3), None);
        assert_eq!(parse(&note(Path::new(r"C:\"), DELETED)), None);
        for path in ["", "a", r"\a", "C:a"] {
            assert_eq!(parse(&note(Path::new(path), DELETED)), None, "{path}");
        }
        // Before 1970.
        let mut early = good.clone();
        early[16..24].fill(0);
        assert_eq!(parse(&early), None);
        // Half of a letter that needs two units.
        let mut broken = good;
        broken[28..30].copy_from_slice(&0xD800u16.to_le_bytes());
        assert_eq!(parse(&broken), None);
    }

    /// A bin that is just a throwaway folder.
    pub(crate) struct Pretend {
        _folder: tempfile::TempDir,
        pub(crate) bins: Bins,
    }

    impl Pretend {
        pub(crate) fn new() -> Pretend {
            let folder = tempfile::tempdir().unwrap();
            let bins = Bins {
                folders: vec![real(folder.path())],
                only: None,
            };
            Pretend {
                _folder: folder,
                bins,
            }
        }

        pub(crate) fn path(&self, path: &str) -> PathBuf {
            self.bins.folders[0].join(path).components().collect()
        }

        /// A file in the bin, or in a folder there. Without a note, Windows does not show it.
        pub(crate) fn file(&self, path: &str, bytes: &[u8]) {
            let path = self.path(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        /// Says that `$R` and this key was at `from` before.
        pub(crate) fn note(&self, key: &str, from: &str) {
            let note = note(Path::new(from), DELETED);
            self.file(&format!("$I{key}"), &note);
        }

        pub(crate) fn items(&self) -> Vec<Item> {
            let found = found(&self.bins);
            assert_eq!(found.unreadable, Vec::<PathBuf>::new());
            let mut items = found.items;
            items.sort_by(|a, b| a.path.cmp(&b.path));
            numbered(items)
        }
    }

    #[test]
    fn lists_only_what_has_both_parts() {
        let bin = Pretend::new();
        bin.note("AAAAAA.txt", r"C:\old\notes.txt");
        bin.file("$RAAAAAA.txt", b"hello");
        bin.note("BBBBBB", r"C:\restored");
        bin.file("$RCCCCCC", b"no note");
        bin.file("$IDDDDDD", b"broken");
        bin.file("$RDDDDDD", b"x");
        bin.file("desktop.ini", b"x");
        bin.note("EEEEEE", r"C:\film");
        bin.file("$REEEEEE/a/b", &[7; 1000]);
        let items = bin.items();
        let seen: Vec<_> = items
            .iter()
            .map(|item| {
                assert_eq!((item.kind, item.keep), (Kind::Recycled, None));
                assert_eq!((item.last_changed, item.app), (Some(DELETED), None));
                let text = [&item.name, &item.project, &item.project_path];
                (text.map(String::as_str), item.bytes, item.count)
            })
            .collect();
        let wanted = [
            (["notes.txt", "old", r"C:\old"], 5, 1),
            (["film", r"C:\", r"C:\"], 1000, 1),
        ];
        assert_eq!(seen, wanted);
        for item in &items {
            let now = again(&bin.bins, Path::new(&item.path)).unwrap();
            assert_eq!(&Item { id: item.id, ..now }, item);
        }
        // Something in an entry is no entry, and other folders are no bin.
        assert_eq!(again(&bin.bins, &bin.path("$REEEEEE/a")), None);
        assert_eq!(again(&Bins::default(), Path::new(&items[0].path)), None);
    }

    /// What an archive from another time zone unpacks can have a date in the future.
    #[test]
    fn a_date_after_the_deletion_keeps_nothing() {
        let bin = Pretend::new();
        bin.note("AAAAAA", r"C:\work\log");
        bin.file("$RAAAAAA", b"x");
        let later = UNIX_EPOCH + Duration::from_millis(DELETED + 1000);
        set_time(&bin.path("$RAAAAAA"), later);
        assert_eq!(bin.items()[0].keep, None);
    }

    /// A link could lead to another computer.
    #[test]
    fn a_link_is_no_note() {
        let bin = Pretend::new();
        let outside = tempfile::tempdir().unwrap();
        junction(&bin.path("$IAAAAAA"), outside.path());
        bin.file("$RAAAAAA", b"x");
        assert_eq!(bin.items(), []);
    }

    #[test]
    fn a_missing_bin_is_an_empty_one() {
        let bins = Bins {
            folders: vec![std::env::temp_dir().join("bytebroom-no-such-bin")],
            only: None,
        };
        let found = found(&bins);
        assert!(found.items.is_empty() && found.unreadable.is_empty());
    }

    #[test]
    fn never_counts_or_shows_what_is_behind_a_link() {
        let bin = Pretend::new();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("photo"), [7; 1000]).unwrap();
        bin.note("AAAAAA", r"C:\link");
        junction(&bin.path("$RAAAAAA"), outside.path());
        bin.note("BBBBBB", r"C:\folder");
        bin.file("$RBBBBBB/own", b"x");
        junction(&bin.path("$RBBBBBB/link"), outside.path());
        let items = bin.items();
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].name.as_str(), items[0].bytes), ("folder", 1));

        // The bin itself must not lead anywhere else either.
        let link = outside.path().join("bin");
        junction(&link, &bin.bins.folders[0]);
        let linked = Bins {
            folders: vec![link.clone()],
            only: None,
        };
        let found = found(&linked);
        assert!(found.items.is_empty());
        assert_eq!(found.unreadable, [link]);
    }

    #[test]
    fn git_projects_need_a_look_first() {
        let bin = Pretend::new();
        // A copy that ByteBroom moved here, a whole project, and one further down.
        for (key, from) in [
            ("AAAAAA", "copy (ByteBroom)"),
            ("BBBBBB", "project"),
            ("CCCCCC", "folder"),
            ("DDDDDD", "plain"),
        ] {
            bin.note(key, &format!(r"C:\work\{from}"));
            bin.file(&format!("$R{key}/file"), b"x");
        }
        bin.file("$RAAAAAA/.git", b"gitdir: C:/gone");
        bin.file("$RBBBBBB/.git/HEAD", b"ref: refs/heads/main");
        bin.file("$RCCCCCC/a/b/.git/HEAD", b"ref: refs/heads/main");
        let items = bin.items();
        let names = |index: usize| (items[index].new_files, items[index].extras.join(" "));
        assert_eq!(names(0), (1, "copy (ByteBroom)".into()));
        assert_eq!(names(1), (1, "project".into()));
        assert_eq!(names(2), (1, "a/b".into()));
        assert_eq!(names(3), (0, String::new()));
    }

    #[test]
    fn a_development_build_sees_only_its_own_folder() {
        let bin = Pretend::new();
        let own = tempfile::tempdir().unwrap();
        let own = real(own.path());
        bin.note("AAAAAA", own.join("a").to_str().unwrap());
        bin.file("$RAAAAAA", b"x");
        bin.note("BBBBBB", r"C:\private");
        bin.file("$RBBBBBB", b"x");
        assert_eq!(bin.items().len(), 2);
        let only = Bins {
            only: Some(own),
            ..bin.bins.clone()
        };
        let seen: Vec<_> = found(&only)
            .items
            .into_iter()
            .map(|item| item.name)
            .collect();
        assert_eq!(seen, ["a"]);
        assert_eq!(again(&only, &bin.path("$RBBBBBB")), None);
    }
}
